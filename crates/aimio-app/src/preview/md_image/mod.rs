//! 块级图片（Phase-3 W3）：本地/data/远程来源解析、解码缓存（含 SVG 子集 / GIF 首帧）与绘制。

pub(crate) mod decode;
pub(crate) mod gif;
pub(crate) mod remote;
pub(crate) mod svg;

use aimio_i18n::t;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use cpui::{Bitmap, CursorIcon, IconName, Ui};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::lightbox::Lightbox;
use crate::preview::md_inline::resolve_image;

/// 解码缓存上限：按条目与字节双封顶。
const IMAGE_CACHE_MAX_ENTRIES: usize = 32;
const IMAGE_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;
/// SVG 文档按固定估算体积计入缓存预算。
const SVG_CACHE_BYTES: usize = 4096;

/// 图片解码错误（占位提示用本地化文案）。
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

/// 已解码图片内容（位图或可绘制 SVG 文档；`Clone` 廉价）。
#[derive(Clone)]
pub(crate) enum ImageContent {
    Bitmap(Bitmap),
    Gif(Rc<gif::GifAnimation>),
    Svg(Rc<svg::SvgDoc>),
}

impl ImageContent {
    pub(crate) fn size(&self) -> (f32, f32) {
        match self {
            Self::Bitmap(bitmap) => {
                let (width, height) = bitmap.size();
                (width as f32, height as f32)
            }
            Self::Gif(animation) => (animation.width as f32, animation.height as f32),
            Self::Svg(doc) => (doc.width, doc.height),
        }
    }

    pub(crate) fn bytes(&self) -> usize {
        match self {
            Self::Bitmap(bitmap) => bitmap_bytes(bitmap),
            Self::Gif(animation) => animation.total_bytes,
            Self::Svg(_) => SVG_CACHE_BYTES,
        }
    }
}

struct CachedImage {
    content: Result<ImageContent, ImageError>,
    bytes: usize,
    tick: u64,
}

#[derive(Default)]
pub(crate) struct ImageCache {
    base: PathBuf,
    entries: HashMap<String, CachedImage>,
    bytes: usize,
    tick: u64,
    /// 单张超过常规预算的大图单独占一个槽位，不参与常规 LRU，也不每帧重解码。
    oversized: Option<(String, Result<ImageContent, ImageError>)>,
}

impl ImageCache {
    pub(crate) fn new() -> Self {
        Self {
            base: PathBuf::new(),
            entries: HashMap::new(),
            bytes: 0,
            tick: 0,
            oversized: None,
        }
    }

    /// 文档目录变化时整体清空，旧文档的位图不留在内存里。
    pub(crate) fn clear_for(&mut self, base: &Path) {
        if self.base.as_path() != base {
            self.entries.clear();
            self.bytes = 0;
            self.tick = 0;
            self.oversized = None;
            self.base = base.to_path_buf();
        }
    }

    /// 命中就复用；未命中先解码，超预算时按最近使用顺序淘汰旧条目（错误结果也缓存，避免逐帧重试）。
    pub(crate) fn load(
        &mut self,
        key: &str,
        load: impl FnOnce() -> Result<ImageContent, ImageError>,
    ) -> Result<ImageContent, ImageError> {
        if let Some((cached_key, cached)) = &self.oversized
            && cached_key == key
        {
            return cached.clone();
        }
        if let Some(entry) = self.entries.get_mut(key) {
            self.tick += 1;
            entry.tick = self.tick;
            return entry.content.clone();
        }
        let result = load();
        let size = result.as_ref().map_or(0, ImageContent::bytes);
        // 单张超过常规预算：单独放在 oversized 槽位，避免每帧重新解码。
        if size > IMAGE_CACHE_MAX_BYTES {
            self.oversized = Some((key.to_owned(), result.clone()));
            return result;
        }
        while self.bytes + size > IMAGE_CACHE_MAX_BYTES
            || self.entries.len() >= IMAGE_CACHE_MAX_ENTRIES
        {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.tick)
                .map(|(key, _)| key.clone())
            else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(removed.bytes);
            }
        }
        self.tick += 1;
        self.bytes += size;
        self.entries.insert(
            key.to_owned(),
            CachedImage {
                content: result.clone(),
                bytes: size,
                tick: self.tick,
            },
        );
        result
    }
}

fn bitmap_bytes(bitmap: &Bitmap) -> usize {
    let (width, height) = bitmap.size();
    width as usize * height as usize * 4
}

/// 图片绘制选项：Markdown 图片默认不指定宽度并显示 alt 题注；HTML `<img>` 可指定宽度、
/// 不显示题注（alt 只在失败占位里出现）。
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ImageOptions {
    pub(crate) max_width: Option<f32>,
    pub(crate) caption: bool,
    /// 紧凑模式：不撑满可用宽度（供 HTML 连续图片的 `ui.flow()` 流式排布）。
    pub(crate) compact: bool,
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
        },
        lightbox,
        player,
    );
}

/// HTML `<img>` 入口：指定宽度上限（px），不显示 alt 题注。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_html_image(
    ui: &mut Ui<'_>,
    base: &Path,
    url: &str,
    alt: &str,
    width: Option<f32>,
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
    // 缓存挂在 CodeCtx（App / ThumbStore 持有，审计 16·11）：不再依附 ui locals
    // 的声明位置——转场离屏捕获（全新 Context）与宫格列数变化（槽位重排）都
    // 不再把缓存打空、不再全量重读重解码。
    let loaded = if url.starts_with("data:") {
        Some({
            cache.clear_for(base);
            cache.load(url, || decode::decode_data_url(url))
        })
    } else {
        resolve_image(base, url).map(|path| {
            let key = path.display().to_string();
            cache.clear_for(base);
            cache.load(&key, || decode::load_file(&path))
        })
    };
    match loaded {
        None => {
            ui.text(format!("🔗 {url}")).muted();
        }
        Some(Ok(content)) => draw_content(ui, content, alt, options, colors, lightbox, player),
        Some(Err(error)) => {
            render_placeholder(ui, colors, alt, url, Some(error.message()), options.compact);
        }
    }
}

/// 按内容类型绘制：位图走 `ui.image`；GIF 多帧按播放状态选帧；SVG 走 canvas。
/// 点击图片（response.clicked）打开 lightbox（W5）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_content(
    ui: &mut Ui<'_>,
    content: ImageContent,
    alt: &str,
    options: ImageOptions,
    colors: &ReadingStyle,
    lightbox: &mut Lightbox,
    player: &mut gif::GifPlayer,
) {
    let available = ui.available_width();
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
        ImageContent::Bitmap(bitmap) => {
            let open_content = ImageContent::Bitmap(bitmap.clone());
            draw_bitmap(
                ui,
                &bitmap,
                alt,
                options,
                colors,
                display,
                open_content,
                lightbox,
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
            let open_content = ImageContent::Bitmap(bitmap.clone());
            draw_bitmap(
                ui,
                bitmap,
                alt,
                options,
                colors,
                display,
                open_content,
                lightbox,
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
            let frame = |ui: &mut Ui<'_>| {
                let canvas = ui.canvas(canvas_w, canvas_h).rounded(8. * z);
                let canvas = if colors.still {
                    canvas.pointer_events_none()
                } else {
                    canvas
                };
                let response = canvas.aria_label(label.clone()).paint(move |p| {
                    svg::paint(p, &doc, (0.0, 0.0), draw_scale, &system);
                });
                if !colors.still && response.clicked() {
                    lightbox.open(open.clone(), alt.to_owned());
                }
                if !colors.still && response.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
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
                    lightbox.open(open_content.clone(), alt.to_owned());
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
    if compact {
        ui.column().gap(2. * z).children(|ui| {
            // 缩略静态：占位图标按同一比例缩放；普通模式保持默认图标尺寸。
            if colors.still {
                let _ = ui.icon(IconName::FileImage).size(16. * z);
            } else {
                let _ = ui.icon(IconName::FileImage);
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
                    let _ = ui.icon(IconName::FileImage).size(16. * z);
                } else {
                    let _ = ui.icon(IconName::FileImage);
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
mod tests {
    use super::*;

    fn tiny_bitmap() -> ImageContent {
        ImageContent::Bitmap(Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("bitmap"))
    }

    #[test]
    fn cache_evicts_least_recently_used_entry() {
        let mut cache = ImageCache::new();
        for index in 0..IMAGE_CACHE_MAX_ENTRIES {
            let key = index.to_string();
            cache.load(&key, || Ok(tiny_bitmap())).expect("load tiny");
        }
        cache.load("0", || panic!("must hit cache")).expect("hit");
        cache.load("new", || Ok(tiny_bitmap())).expect("load new");
        assert!(cache.entries.contains_key("0"), "recently used stays");
        assert!(!cache.entries.contains_key("1"), "oldest evicted");
        assert!(cache.entries.contains_key("new"));
    }

    #[test]
    fn oversized_image_is_cached_in_its_own_slot() {
        let mut cache = ImageCache::new();
        let big = || {
            Ok(ImageContent::Gif(std::rc::Rc::new(gif::GifAnimation {
                width: 1,
                height: 1,
                frames: Vec::new(),
                total_bytes: IMAGE_CACHE_MAX_BYTES + 1,
            })))
        };
        cache.load("big", big).expect("first decode");
        cache
            .load("big", || panic!("must reuse oversized"))
            .expect("hit");
        assert!(cache.oversized.is_some());
        cache.clear_for(Path::new("other"));
        assert!(cache.oversized.is_none());
    }
}
