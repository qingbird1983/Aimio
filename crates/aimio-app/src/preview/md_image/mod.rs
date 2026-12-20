//! 块级图片（Phase-3 W3 / Q-154）：本地/data/远程来源解析、按显示尺寸解码缓存
//! （含 SVG 子集 / GIF 帧缩小）与绘制。

mod cache;
pub(crate) mod decode;
pub(crate) mod gif;
pub(crate) mod item_static;
pub(crate) mod remote;
pub(crate) mod svg;

pub(crate) use cache::{CacheLookup, ImageCache};

use aimio_i18n::t;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use cpui::{Bitmap, CursorIcon, IconName, Ui};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::lightbox::Lightbox;
use crate::preview::md_image::decode::{DecodedImage, ScaleTo};
use crate::preview::md_inline::resolve_image;

/// 解码错误（占位提示用本地化文案）。
#[derive(Debug, Clone)]
pub(crate) enum ImageError {
    /// SVG 子集外元素/特性。
    SvgUnsupported(String),
    /// 其他解码/读取失败原因。
    Decode(String),
}

impl ImageError {
    pub(crate) fn from_svg(error: svg::SvgError) -> Self {
        match error {
            svg::SvgError::Unsupported(feature) => Self::SvgUnsupported(feature),
            svg::SvgError::Invalid(reason) => Self::Decode(reason),
        }
    }

    pub(crate) fn message(&self) -> String {
        match self {
            Self::SvgUnsupported(feature) => {
                t!("preview-svg-unsupported", feature = feature).to_string()
            }
            Self::Decode(reason) => t!("preview-image-load-failed", reason = reason).to_string(),
        }
    }
}

/// 位图内容：`size` 恒为原图像素尺寸（排版 / lightbox 适配口径），`bitmap` 可已在解码时
/// 按显示尺寸缩小；常驻内存只按缩小后的像素计。
#[derive(Clone)]
pub(crate) struct Raster {
    bitmap: Bitmap,
    size: (u32, u32),
}

impl Raster {
    pub(crate) fn new(bitmap: Bitmap) -> Self {
        let (width, height) = bitmap.size();
        Self {
            bitmap,
            size: (width, height),
        }
    }

    /// 以原始尺寸 `size` 搭配缩小后的像素构造（解码缩放路径）。
    pub(crate) fn from_parts(bitmap: Bitmap, size: (u32, u32)) -> Self {
        Self { bitmap, size }
    }

    pub(crate) fn bitmap(&self) -> &Bitmap {
        &self.bitmap
    }

    /// 原图宽高（像素，布局/lightbox 适配用）。
    pub(crate) fn size(&self) -> (f32, f32) {
        (self.size.0 as f32, self.size.1 as f32)
    }

    /// 存储像素是否已比原图小（lightbox 据此决定是否补解码高清）。
    pub(crate) fn is_downscaled(&self) -> bool {
        let (w, h) = self.bitmap.size();
        w < self.size.0 || h < self.size.1
    }

    fn byte_len(&self) -> usize {
        let (width, height) = self.bitmap.size();
        width as usize * height as usize * 4
    }
}

/// 已解码图片内容（`Clone` 廉价；`Bitmap` 共享像素，GIF/SVG 走 `Rc`）。
#[derive(Clone)]
pub(crate) enum ImageContent {
    Bitmap(Raster),
    Gif(Rc<gif::GifAnimation>),
    Svg(Rc<svg::SvgDoc>),
}

impl ImageContent {
    pub(crate) fn size(&self) -> (f32, f32) {
        match self {
            Self::Bitmap(raster) => raster.size(),
            Self::Gif(animation) => (animation.width as f32, animation.height as f32),
            Self::Svg(doc) => (doc.width, doc.height),
        }
    }

    pub(crate) fn bytes(&self) -> usize {
        match self {
            Self::Bitmap(raster) => raster.byte_len(),
            Self::Gif(animation) => animation.total_bytes,
            Self::Svg(_) => 4096,
        }
    }
}

/// 图片绘制选项：Markdown 图片默认不指定宽度并显示 alt 题注；HTML `<img>` 可指定宽度、
/// 不显示题注（alt 只在失败占位里出现）。
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ImageOptions {
    pub(crate) max_width: Option<f32>,
    pub(crate) caption: bool,
    /// 紧凑模式：不撑满可用宽度（供 HTML 连续图片的 `ui.flow()` 流式排布）。
    pub(crate) compact: bool,
    /// 容器内宽（表格单元格等已知宽度）：给出时优先于 `ui.available_width()`，
    /// 避免 cpui 粗测 pass 的大值让同一图片按两套宽度解码/缓存而反复重载。
    pub(crate) available: Option<f32>,
}

/// 布局可用的稳定宽度上限：cpui 粗测 pass 的 `available_width` 可能是整窗宽，
/// 若拿它当解码上限会让同一张图按测量宽度与最终宽度各解码一次（挤爆缓存并触发淘汰瀑布）。
/// 正文列宽已知时以它封顶，使两遍得到同一宽度。
pub(crate) fn stable_available_width(ui: &mut Ui<'_>, colors: &ReadingStyle) -> f32 {
    stable_content_width(ui.available_width(), colors.content_width)
}

pub(crate) fn stable_content_width(available: f32, content_width: f32) -> f32 {
    let available = available.max(1.0);
    if content_width > 0.0 {
        available.min(content_width).max(1.0)
    } else {
        available
    }
}

/// 图片圆角半径：8z 为基准，小图（徽章）按短边 20% 封顶，避免被裁成胶囊。
pub(crate) fn image_corner_radius(z: f32, width: f32, height: f32) -> f32 {
    (8. * z).min(width.min(height) * 0.2).max(0.0)
}

/// 当前显示上下文需要的位图像素宽度上限：解码按它缩小（只多不少，布局不因缩放改变）。
pub(crate) fn display_max_px(ui: &mut Ui<'_>, colors: &ReadingStyle, options: ImageOptions) -> u32 {
    let available = match options.available {
        Some(width) => width.max(1.0),
        None => stable_available_width(ui, colors),
    };
    decode_px(
        options.max_width,
        colors.typo.image_max_width,
        available,
        ui.scale_factor(),
    )
}

fn decode_px(max_width: Option<f32>, image_max_width: f32, available: f32, scale: f32) -> u32 {
    let max = max_width
        .unwrap_or(image_max_width)
        .min(available.max(1.0))
        .max(1.0);
    (max * scale).ceil().clamp(1.0, f32::from(u16::MAX)) as u32
}

/// 块级图片：相对路径 / data URL / 远程 http(s)；SVG 子集与 GIF 首帧同样走这里。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_image(
    ui: &mut Ui<'_>,
    base: &Path,
    url: &str,
    alt: &str,
    colors: &ReadingStyle,
    cache: &mut ImageCache,
    remote: &mut remote::RemoteImages,
    lightbox: &mut Lightbox,
    player: &mut gif::GifPlayer,
) {
    render_image_with(
        ui,
        base,
        url,
        alt,
        colors,
        cache,
        remote,
        ImageOptions {
            max_width: None,
            caption: true,
            compact: false,
            available: None,
        },
        lightbox,
        player,
    );
}

/// HTML `<img>` 入口：指定宽度上限（px）与容器内宽（`available`），不显示 alt 题注。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_html_image(
    ui: &mut Ui<'_>,
    base: &Path,
    url: &str,
    alt: &str,
    width: Option<f32>,
    available: Option<f32>,
    colors: &ReadingStyle,
    cache: &mut ImageCache,
    remote: &mut remote::RemoteImages,
    lightbox: &mut Lightbox,
    player: &mut gif::GifPlayer,
) {
    render_image_with(
        ui,
        base,
        url,
        alt,
        colors,
        cache,
        remote,
        ImageOptions {
            max_width: width,
            caption: false,
            compact: true,
            available,
        },
        lightbox,
        player,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_image_with(
    ui: &mut Ui<'_>,
    base: &Path,
    url: &str,
    alt: &str,
    colors: &ReadingStyle,
    cache: &mut ImageCache,
    remote: &mut remote::RemoteImages,
    options: ImageOptions,
    lightbox: &mut Lightbox,
    player: &mut gif::GifPlayer,
) {
    let url = url.trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        remote::render(ui, url, alt, colors, remote, options, lightbox, player);
        return;
    }
    cache.clear_for(base);
    let max_px = display_max_px(ui, colors, options);
    let mut source_path: Option<PathBuf> = None;
    let result = if url.starts_with("data:") {
        cache.sync_load(url, max_px, || {
            decode::decode_data_url_scaled(url, Some(ScaleTo::Width(max_px)))
        })
    } else {
        let Some(path) = resolve_image(base, url) else {
            ui.text(format!("🔗 {url}")).muted();
            return;
        };
        let key = path.display().to_string();
        source_path = Some(path.clone());
        let svg_file = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
        if svg_file {
            cache.sync_load(&key, max_px, || {
                decode::load_file_scaled_raw(&path, None).map(DecodedImage::into_content)
            })
        } else {
            let load_path = path.clone();
            match cache.spawn_load(&key, max_px, ui.waker(), move || {
                decode::load_file_scaled_raw(&load_path, Some(ScaleTo::Width(max_px)))
            }) {
                CacheLookup::Ready(result) => result,
                CacheLookup::Pending | CacheLookup::Miss => {
                    let message = t!("preview-image-loading").to_string();
                    render_placeholder(ui, colors, alt, url, Some(message), options.compact);
                    return;
                }
            }
        }
    };
    match result {
        Ok(content) => draw_content(
            ui,
            content,
            alt,
            options,
            colors,
            lightbox,
            player,
            source_path.as_deref(),
        ),
        Err(error) => {
            render_placeholder(ui, colors, alt, url, Some(error.message()), options.compact);
        }
    }
}

/// 按内容类型绘制：位图走 `ui.image`；GIF 多帧按播放状态选帧；SVG 走 canvas。
/// 点击图片（response.clicked）打开 lightbox（W5）；`source` 为本地路径时供 lightbox 补高清。
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_content(
    ui: &mut Ui<'_>,
    content: ImageContent,
    alt: &str,
    options: ImageOptions,
    colors: &ReadingStyle,
    lightbox: &mut Lightbox,
    player: &mut gif::GifPlayer,
    source: Option<&Path>,
) {
    let available = match options.available {
        Some(width) => width.max(1.0),
        None => stable_available_width(ui, colors),
    };
    // 缩略静态模式：图片自然尺寸与 HTML 宽度规格同乘 z（与字/间距同比例）；
    // 普通模式 z = 1 时与原逻辑完全一致。
    let z = if colors.still {
        colors.typo.body.size / 16.
    } else {
        1.0
    };
    let max = options
        .max_width
        .unwrap_or(colors.typo.image_max_width)
        .min(available)
        .max(1.0);
    let (width, height) = content.size();
    let natural = (width * z, height * z);
    let scale = if natural.0 > 0.0 {
        if options.max_width.is_some() {
            max / natural.0
        } else {
            (max / natural.0).min(1.0)
        }
    } else {
        z
    };
    let display = (natural.0 * scale, natural.1 * scale);
    match content {
        ImageContent::Bitmap(raster) => {
            let open_content = ImageContent::Bitmap(raster.clone());
            draw_bitmap(
                ui,
                raster.bitmap(),
                alt,
                options,
                colors,
                display,
                open_content,
                lightbox,
                source,
            );
        }
        ImageContent::Gif(animation) => {
            let (index, wait) = if colors.still {
                (0, None)
            } else {
                let key = Rc::as_ptr(&animation) as *const () as usize;
                let now = ui.elapsed().as_secs_f64();
                let reduce = ui.theme().motion <= 0.0;
                player.advance(&animation, key, now, reduce)
            };
            let bitmap = animation
                .frames
                .get(index)
                .map_or(&animation.frames[0].bitmap, |frame| &frame.bitmap);
            let open_content = ImageContent::Bitmap(Raster::from_parts(
                bitmap.clone(),
                (animation.width, animation.height),
            ));
            draw_bitmap(
                ui,
                bitmap,
                alt,
                options,
                colors,
                display,
                open_content,
                lightbox,
                None,
            );
            if let Some(wait) = wait {
                ui.request_repaint_after(wait);
            }
        }
        ImageContent::Svg(doc) => {
            let draw_scale = scale * z;
            let canvas_w = (doc.width * draw_scale).max(1.0);
            let canvas_h = (doc.height * draw_scale).max(1.0);
            let system = ui.font_system().clone();
            let label = if alt.is_empty() {
                "SVG".to_owned()
            } else {
                alt.to_owned()
            };
            let open = ImageContent::Svg(doc.clone());
            let z = colors.typo.body.size / 16.;
            let radius = image_corner_radius(z, canvas_w, canvas_h);
            let frame = |ui: &mut Ui<'_>| {
                // cpui 的圆角裁剪只作用于带子节点的容器：包一层把 SVG 画布裁到圆角。
                ui.column()
                    .w(canvas_w)
                    .h(canvas_h)
                    .rounded(radius)
                    .overflow_hidden()
                    .children(|ui| {
                        let canvas = ui.canvas(canvas_w, canvas_h);
                        let canvas = if colors.still {
                            canvas.pointer_events_none()
                        } else {
                            canvas
                        };
                        let response = canvas.aria_label(label.clone()).paint(move |p| {
                            svg::paint(p, &doc, (0.0, 0.0), draw_scale, &system);
                        });
                        if !colors.still && response.clicked() {
                            lightbox.open(open.clone(), alt.to_owned(), None);
                        }
                        if !colors.still && response.hovered() {
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                    });
            };
            let caption = |ui: &mut Ui<'_>| {
                if options.caption && !alt.is_empty() {
                    ui.text(alt.to_owned())
                        .text_color(colors.caption)
                        .text_size(colors.typo.body.size)
                        .line_height(colors.typo.body.line_height);
                }
            };
            if options.compact {
                ui.column().gap(2. * z).children(|ui| {
                    frame(ui);
                    caption(ui);
                });
            } else {
                ui.column()
                    .w_fill()
                    .items_center()
                    .gap(8. * z)
                    .children(|ui| {
                        frame(ui);
                        caption(ui);
                    });
            }
        }
    }
}

/// 画一帧位图（Markdown 块图居中带题注；HTML compact 流式排布）。
#[allow(clippy::too_many_arguments)]
fn draw_bitmap(
    ui: &mut Ui<'_>,
    bitmap: &Bitmap,
    alt: &str,
    options: ImageOptions,
    colors: &ReadingStyle,
    display: (f32, f32),
    open_content: ImageContent,
    lightbox: &mut Lightbox,
    source: Option<&Path>,
) {
    let body_spec = colors.typo.body;
    let caption = |ui: &mut Ui<'_>| {
        if options.caption && !alt.is_empty() {
            ui.text(alt.to_owned())
                .text_color(colors.caption)
                .text_size(body_spec.size)
                .line_height(body_spec.line_height);
        }
    };
    let z = colors.typo.body.size / 16.;
    let mut frame = |ui: &mut Ui<'_>| {
        // overflow_hidden 的容器需要显式宽高，否则裁切矩形为空把位图整张裁掉。
        ui.column()
            .w(display.0)
            .h(display.1)
            .rounded(8. * z)
            .overflow_hidden()
            .shadow(10. * z, 2. * z, colors.image_shadow)
            .children(|ui| {
                let response = ui
                    .image(bitmap)
                    .size(display.0, display.1)
                    .alt(alt.to_owned())
                    .response();
                if !colors.still && response.clicked() {
                    lightbox.open(
                        open_content.clone(),
                        alt.to_owned(),
                        source.map(Path::to_path_buf),
                    );
                }
                if !colors.still && response.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
            });
    };
    if options.compact {
        ui.column().gap(2. * z).children(|ui| {
            frame(ui);
            caption(ui);
        });
    } else {
        ui.column()
            .w_fill()
            .items_center()
            .gap(8. * z)
            .children(|ui| {
                frame(ui);
                caption(ui);
            });
    }
}

/// 图片占位（加载中/失败/子集外）：图标 + alt(url) + 可选说明行。
pub(crate) fn render_placeholder(
    ui: &mut Ui<'_>,
    colors: &ReadingStyle,
    alt: &str,
    url: &str,
    message: Option<String>,
    compact: bool,
) {
    let z = colors.typo.body.size / 16.;
    let default_icon = ui.theme().font_size + 2.0;
    let default_ink = ui.theme().foreground;
    if compact {
        ui.column().gap(2. * z).children(|ui| {
            // 缩略静态：占位图标按同一比例缩放；普通模式保持默认图标尺寸。
            if colors.still {
                crate::ui::icons::icon(ui, IconName::FileImage, 16. * z, default_ink);
            } else {
                crate::ui::icons::icon(ui, IconName::FileImage, default_icon, default_ink);
            }
            if let Some(message) = message {
                ui.text(message)
                    .text_color(colors.caption)
                    .text_size(colors.typo.caption_size);
            }
        });
        return;
    }
    ui.column()
        .w_fill()
        .items_center()
        .gap(4. * z)
        .py(8. * z)
        .rounded(8. * z)
        .border(1., colors.border)
        .border_dashed()
        .children(|ui| {
            ui.row().gap(6. * z).children(|ui| {
                if colors.still {
                    crate::ui::icons::icon(ui, IconName::FileImage, 16. * z, default_ink);
                } else {
                    crate::ui::icons::icon(ui, IconName::FileImage, default_icon, default_ink);
                }
                ui.text(format!(
                    "{}({url})",
                    if alt.is_empty() { "图片" } else { alt }
                ))
                .text_color(colors.caption);
            });
            if let Some(message) = message {
                ui.text(message)
                    .text_color(colors.caption)
                    .text_size(colors.typo.caption_size);
            }
        });
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
