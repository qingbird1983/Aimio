//! 编辑页独占段落图片：解码状态（复用 `preview/md_image` 缓存与解码）、布局几何、
//! 画布内占位/矢量/题注绘制，以及位图叠加层（`custom_area` + `App::paint` 直通像素）。

use std::path::Path;

use aimio_i18n::t;
use cpui::{Bitmap, Color, Font, FontSystem, Painter, Rect, Ui, Waker};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::md_image::decode::{DecodedImage, ScaleTo};
use crate::preview::md_image::{CacheLookup, ImageCache, ImageContent, decode};

use super::RichEditorState;
use super::display::DisplayBlock;
use super::layout::{BlockLayout, Line};

/// 位图叠加层 `custom_area` tag 前缀（低 16 位 = `image_paints` 下标）。
pub(crate) const IMAGE_PAINT_TAG_PREFIX: u32 = 0x494D_0000;

/// 图片块的加载/解码状态（从 `ImageCache` 每帧刷新）。
pub(crate) enum ImageVisual {
    Pending,
    /// 远程图片不在编辑页加载（锁住阅读页走既有 `remote.rs`）。
    Remote,
    Error,
    Ready {
        content: ImageContent,
    },
}

impl ImageVisual {
    /// 布局缓存失效戳：加载态或原图尺寸/类型变化才触发重排。
    pub(crate) fn stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        match self {
            Self::Pending => 1,
            Self::Remote => 2,
            Self::Error => 3,
            Self::Ready { content } => {
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                let (w, h) = content.size();
                let kind = match content {
                    ImageContent::Bitmap(_) => 1u8,
                    ImageContent::Gif(_) => 2,
                    ImageContent::Svg(_) => 3,
                };
                (kind, w.to_bits(), h.to_bits()).hash(&mut hash);
                hash.finish()
            }
        }
    }

    /// 可交给 `App::paint` 的位图（GIF 取首帧；矢量/占位为 None）。
    pub(crate) fn bitmap(&self) -> Option<Bitmap> {
        match self {
            Self::Ready {
                content: ImageContent::Bitmap(raster),
            } => Some(raster.bitmap().clone()),
            Self::Ready {
                content: ImageContent::Gif(animation),
            } => animation.frames.first().map(|frame| frame.bitmap.clone()),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageLayoutKind {
    Bitmap,
    Vector,
    Placeholder,
}

#[derive(Clone)]
pub(crate) struct ImageCaption {
    pub(crate) y: f32,
    /// 每行题注：(alt 字节范围起点, 终点, 行左缘相对列左)。
    pub(crate) lines: Vec<(usize, usize, f32)>,
}

/// 图片显示几何（`x`/`y` 相对列左/块顶；题注在图片下方居中折行）。
#[derive(Clone)]
pub(crate) struct LayoutImage {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) kind: ImageLayoutKind,
    pub(crate) caption: Option<ImageCaption>,
}

pub(crate) struct ImageGeometry {
    pub(crate) total_h: f32,
    pub(crate) image: LayoutImage,
}

pub(crate) fn image_radius(style: &ReadingStyle) -> f32 {
    8.0 * (style.typo.body.size / 16.0)
}

/// 按可用列宽（图片只缩小不放大）计算显示尺寸、占位与题注位置。
pub(crate) fn image_geometry(
    visual: Option<&ImageVisual>,
    base_x: f32,
    width: f32,
    alt: &str,
    fonts: &FontSystem,
    style: &ReadingStyle,
) -> ImageGeometry {
    let body = style.typo.body;
    let z = body.size / 16.0;
    let max_w = (width - base_x).max(40.0);
    let (w, h, kind) = match visual {
        Some(ImageVisual::Ready { content }) => {
            let (nw, nh) = content.size();
            let scale = if nw > 0.0 { (max_w / nw).min(1.0) } else { 1.0 };
            let kind = match content {
                ImageContent::Svg(_) => ImageLayoutKind::Vector,
                _ => ImageLayoutKind::Bitmap,
            };
            ((nw * scale).max(1.0), (nh * scale).max(1.0), kind)
        }
        _ => (max_w.min(240.0), 120.0, ImageLayoutKind::Placeholder),
    };
    let x = base_x + ((max_w - w) * 0.5).max(0.0);
    let (caption, caption_h) = if alt.is_empty() {
        (None, 0.0)
    } else {
        let font = Font::ui(body.size);
        let (own_baseline, x_height) = super::layout_inline::font_box(fonts, font);
        let span = super::layout_inline::StyleSpan {
            range: 0..alt.len(),
            font,
            color: style.colors.caption,
            bg: None,
            bg_radius: 0.0,
            pad_x: 0.0,
            strike: false,
            object: None,
            object_text: None,
            shift: 0.0,
            border: None,
            hidden: false,
            own_baseline,
            x_height,
        };
        let wrapped = super::layout_inline::wrap_text(fonts, alt, &[span], max_w, body.line_height);
        let lines: Vec<(usize, usize, f32)> = wrapped
            .iter()
            .map(|line| {
                let slice = alt.get(line.range.clone()).unwrap_or_default();
                let text_w = fonts.measure(font, slice);
                let x = base_x + ((max_w - text_w) * 0.5).max(0.0);
                (line.range.start, line.range.end, x)
            })
            .collect();
        let caption_h = 8.0 * z + wrapped.len().max(1) as f32 * body.line_height;
        (
            Some(ImageCaption {
                y: h + 8.0 * z,
                lines,
            }),
            caption_h,
        )
    };
    ImageGeometry {
        total_h: h + caption_h,
        image: LayoutImage {
            x,
            y: 0.0,
            w,
            h,
            kind,
            caption,
        },
    }
}

/// 独占图片块布局（`layout.rs` 委托）：图片几何 + 题注；块外间距 16z/18z 由块间距算。
pub(crate) fn layout_image_block(
    block: &DisplayBlock,
    image_visual: Option<&ImageVisual>,
    base_x: f32,
    avail: f32,
    style: &ReadingStyle,
    fonts: &FontSystem,
) -> BlockLayout {
    let typo = style.typo;
    let colors = style.colors;
    let body = typo.body;
    let alt = block.image.as_ref().map_or("", |meta| meta.alt.as_str());
    let geo = image_geometry(image_visual, base_x, base_x + avail, alt, fonts, style);
    let base_color = if block.task_done {
        colors.task_done
    } else if block.quote_depth > 0 {
        colors.caption
    } else {
        colors.text
    };
    let spans = super::layout_inline::text_spans(
        block,
        Font::ui(body.size),
        body.size,
        base_color,
        &typo,
        &colors,
        fonts,
        block.task_done,
    );
    let lines = vec![Line {
        range: 0..block.text.len(),
        top: 0.0,
        x: 0.0,
        source_line: 0,
    }];
    let mut layout = super::layout::base_layout(style, fonts, body.size, body.line_height);
    layout.height = geo.total_h;
    layout.content_h = geo.total_h;
    layout.text_x = base_x;
    layout.inner_w = avail;
    layout.spans = spans;
    layout.lines = lines;
    layout.image = Some(geo.image);
    layout
}

/// 为视口附近（含上下各一屏 overscan）的独占图片块刷新解码/加载状态；离屏清状态，
/// 避免长文档一次解码全篇图片（复用 `App.image_cache` 缓存命中）。返回视觉状态是否变化
/// （变化时调用方需重跑布局以纳入图片真实尺寸）。
pub(crate) fn prepare_images(
    state: &mut RichEditorState,
    cache: &mut ImageCache,
    base: &Path,
    max_px: u32,
    waker: Waker,
    view_top: f32,
    view_h: f32,
) -> bool {
    cache.clear_for(base);
    let old_stamps: Vec<(u64, u64)> = state
        .blocks
        .iter()
        .filter(|block| block.image.is_some())
        .map(|block| {
            (
                block.key,
                state.images.get(&block.key).map_or(0, ImageVisual::stamp),
            )
        })
        .collect();
    let overscan = view_h.max(300.0);
    let visible_top = view_top - overscan;
    let visible_bottom = view_top + view_h + overscan;
    let items: Vec<(u64, String)> = state
        .blocks
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let meta = block.image.as_ref()?;
            let origin_y = *state.ys.get(index)?;
            let height = state
                .cache
                .get(&block.key)
                .map_or(0.0, |cached| cached.layout.height);
            let near = origin_y + height >= visible_top && origin_y <= visible_bottom;
            near.then(|| (block.key, meta.url.clone()))
        })
        .collect();
    if items.is_empty() {
        state.images.clear();
    } else {
        let mut next = std::collections::HashMap::with_capacity(items.len());
        for (key, url) in items {
            let visual = load_visual(cache, base, &url, max_px, &waker);
            next.insert(key, visual);
        }
        state.images = next;
    }
    old_stamps.into_iter().any(|(key, old)| {
        let new = state.images.get(&key).map_or(0, ImageVisual::stamp);
        new != old
    })
}

fn load_visual(
    cache: &mut ImageCache,
    base: &Path,
    url: &str,
    max_px: u32,
    waker: &Waker,
) -> ImageVisual {
    let url = url.trim();
    if url.is_empty() {
        return ImageVisual::Error;
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        return ImageVisual::Remote;
    }
    if url.starts_with("data:") {
        return match cache.sync_load(url, max_px, || {
            decode::decode_data_url_scaled(url, Some(ScaleTo::Width(max_px)))
        }) {
            Ok(content) => ImageVisual::Ready { content },
            Err(_) => ImageVisual::Error,
        };
    }
    let Some(path) = crate::preview::md_inline::resolve_image(base, url) else {
        return ImageVisual::Error;
    };
    let key = path.display().to_string();
    let svg_file = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    if svg_file {
        return match cache.sync_load(&key, max_px, || {
            decode::load_file_scaled_raw(&path, None).map(DecodedImage::into_content)
        }) {
            Ok(content) => ImageVisual::Ready { content },
            Err(_) => ImageVisual::Error,
        };
    }
    let load_path = path.clone();
    match cache.spawn_load(&key, max_px, waker.clone(), move || {
        decode::load_file_scaled_raw(&load_path, Some(ScaleTo::Width(max_px)))
    }) {
        CacheLookup::Ready(Ok(content)) => ImageVisual::Ready { content },
        CacheLookup::Ready(Err(_)) => ImageVisual::Error,
        CacheLookup::Pending | CacheLookup::Miss => ImageVisual::Pending,
    }
}

/// 在滚动内容层叠加位图区域（canvas 之后声明；指针穿透，命中仍由 canvas 处理）。
pub(crate) fn overlay(ui: &mut Ui<'_>, state: &mut RichEditorState, style: &ReadingStyle) {
    state.image_paints.clear();
    if state.images.is_empty() {
        return;
    }
    let view_h = state.view_h.max(ui.window_size().1).max(1.0);
    let visible_top = state.view_offset - view_h;
    let visible_bottom = state.view_offset + view_h * 2.0;
    let radius = image_radius(style);
    let col_x = state.col_x;
    for (index, block) in state.blocks.iter().enumerate() {
        let Some(cached) = state.cache.get(&block.key) else {
            continue;
        };
        let Some(img) = cached.layout.image.as_ref() else {
            continue;
        };
        if !matches!(img.kind, ImageLayoutKind::Bitmap | ImageLayoutKind::Vector) {
            continue;
        }
        let Some(&origin_y) = state.ys.get(index) else {
            continue;
        };
        if origin_y + cached.layout.height < visible_top || origin_y > visible_bottom {
            continue;
        }
        let visual = state.images.get(&block.key);
        if img.kind == ImageLayoutKind::Vector {
            let Some(ImageVisual::Ready {
                content: ImageContent::Svg(doc),
            }) = visual
            else {
                continue;
            };
            let doc = doc.clone();
            let scale = img.w / doc.width.max(1.0);
            let vector_radius = crate::preview::md_image::image_corner_radius(
                style.typo.body.size / 16.0,
                img.w,
                img.h,
            );
            let label = block
                .image
                .as_ref()
                .map(|meta| meta.alt.clone())
                .filter(|alt| !alt.is_empty())
                .unwrap_or_else(|| "SVG".to_owned());
            let system = ui.font_system().clone();
            ui.column()
                .absolute()
                .left(col_x + img.x)
                .top(origin_y + img.y)
                .w(img.w)
                .h(img.h)
                .overflow_hidden()
                .rounded(vector_radius)
                .children(|ui| {
                    let _ = ui.canvas(img.w, img.h).aria_label(label).paint(move |p| {
                        crate::preview::md_image::svg::paint(p, &doc, (0.0, 0.0), scale, &system);
                    });
                });
            continue;
        }
        let Some(bitmap) = visual.and_then(ImageVisual::bitmap) else {
            continue;
        };
        let slot = state.image_paints.len();
        state.image_paints.push(Some(bitmap));
        ui.column()
            .absolute()
            .left(col_x + img.x)
            .top(origin_y + img.y)
            .w(img.w)
            .h(img.h)
            .overflow_hidden()
            .rounded(radius)
            .children(|ui| {
                ui.custom_area(IMAGE_PAINT_TAG_PREFIX | slot as u32, img.w, img.h)
                    .pointer_events_none();
            });
    }
}

/// 画布内绘制图片块：矢量图直接画；位图本体由叠加层绘制（此处留空）；占位与题注在此画。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_image(
    p: &mut Painter<'_>,
    state: &RichEditorState,
    block: &DisplayBlock,
    img: &LayoutImage,
    origin_y: f32,
    col_x: f32,
    style: &ReadingStyle,
) {
    let colors = style.colors;
    let body = style.typo.body;
    let x = col_x + img.x;
    let y = origin_y + img.y;
    match img.kind {
        // 位图与矢量图均走叠加层（带圆角裁剪容器），画布内只留占位与题注。
        ImageLayoutKind::Bitmap | ImageLayoutKind::Vector => {}
        ImageLayoutKind::Placeholder => {
            let radius = image_radius(style);
            p.rounded(Rect::new(x, y, img.w, img.h), radius, colors.border);
            let inner = Rect::new(
                x + 1.0,
                y + 1.0,
                (img.w - 2.0).max(0.0),
                (img.h - 2.0).max(0.0),
            );
            p.rounded(inner, (radius - 1.0).max(0.0), colors.code_fill);
            let message = match state.images.get(&block.key) {
                Some(ImageVisual::Remote) => t!("richtext-image-remote").to_string(),
                Some(ImageVisual::Error) => t!("richtext-image-failed").to_string(),
                _ => t!("preview-image-loading").to_string(),
            };
            let font = Font::ui(body.size);
            let fitted = fit_text(p, font, &message, img.w - 24.0);
            p.text(
                font,
                (
                    x + (img.w - p.measure(font, &fitted)) * 0.5,
                    y + (img.h - body.line_height) * 0.5,
                ),
                &fitted,
                colors.caption,
            );
        }
    }
    if let Some(meta) = &block.image
        && let Some(caption) = &img.caption
    {
        let color: Color = colors.caption;
        let font = Font::ui(body.size);
        for (index, (start, end, x)) in caption.lines.iter().enumerate() {
            let Some(slice) = meta.alt.get(*start..*end) else {
                continue;
            };
            if slice.is_empty() {
                continue;
            }
            p.text(
                font,
                (
                    col_x + x,
                    origin_y + caption.y + index as f32 * body.line_height,
                ),
                slice,
                color,
            );
        }
    }
}

/// 占位文字超出宽度时截断并加省略号（不溢出占位框）。
fn fit_text(p: &Painter<'_>, font: Font, text: &str, max_w: f32) -> String {
    if p.measure(font, text) <= max_w {
        return text.to_owned();
    }
    let mut out = String::new();
    let ellipsis = "…";
    for ch in text.chars() {
        let mut probe = out.clone();
        probe.push(ch);
        probe.push_str(ellipsis);
        if p.measure(font, &probe) > max_w {
            break;
        }
        out.push(ch);
    }
    out.push_str(ellipsis);
    out
}
