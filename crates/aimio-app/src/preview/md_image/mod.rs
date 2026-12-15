//! 块级图片（Phase-3 W3）：本地/data/远程来源解析、解码缓存（含 SVG 子集 / GIF 首帧）与绘制。

pub(crate) mod decode;
pub(crate) mod remote;
pub(crate) mod svg;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use aimio_i18n::{Locale, Text, fill, tr};
use cpui::{Bitmap, CursorIcon, IconName, Ui};

use crate::preview::document_theme::{DocumentColors, TYPOGRAPHY};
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

    pub(crate) fn message(&self, locale: Locale) -> String {
        match self {
            Self::SvgUnsupported(feature) => {
                fill(tr(locale, Text::SvgUnsupported), &[("feature", feature)])
            }
            Self::Decode(reason) => fill(tr(locale, Text::ImageLoadFailed), &[("reason", reason)]),
        }
    }
}

/// 已解码图片内容（位图或可绘制 SVG 文档；`Clone` 廉价）。
#[derive(Clone)]
pub(crate) enum ImageContent {
    Bitmap(Bitmap),
    Svg(Rc<svg::SvgDoc>),
}

impl ImageContent {
    pub(crate) fn size(&self) -> (f32, f32) {
        match self {
            Self::Bitmap(bitmap) => {
                let (width, height) = bitmap.size();
                (width as f32, height as f32)
            }
            Self::Svg(doc) => (doc.width, doc.height),
        }
    }

    fn bytes(&self) -> usize {
        match self {
            Self::Bitmap(bitmap) => bitmap_bytes(bitmap),
            Self::Svg(_) => SVG_CACHE_BYTES,
        }
    }
}

struct ImageCache {
    base: PathBuf,
    entries: HashMap<String, Result<ImageContent, ImageError>>,
    bytes: usize,
}

impl ImageCache {
    fn new() -> Self {
        Self {
            base: PathBuf::new(),
            entries: HashMap::new(),
            bytes: 0,
        }
    }

    /// 文档目录变化时整体清空，旧文档的位图不留在内存里。
    fn clear_for(&mut self, base: &Path) {
        if self.base.as_path() != base {
            self.entries.clear();
            self.bytes = 0;
            self.base = base.to_path_buf();
        }
    }

    /// 命中就复用；未命中先解码，超预算时随机淘汰旧条目（错误结果也缓存，避免逐帧重试）。
    fn load(
        &mut self,
        key: &str,
        load: impl FnOnce() -> Result<ImageContent, ImageError>,
    ) -> Result<ImageContent, ImageError> {
        if let Some(cached) = self.entries.get(key) {
            return cached.clone();
        }
        let result = load();
        let size = result.as_ref().map_or(0, ImageContent::bytes);
        // 单张就超预算：只用不缓存，避免一进来就清空全部。
        if size > IMAGE_CACHE_MAX_BYTES {
            return result;
        }
        while self.bytes + size > IMAGE_CACHE_MAX_BYTES
            || self.entries.len() >= IMAGE_CACHE_MAX_ENTRIES
        {
            let Some(oldest) = self.entries.keys().next().cloned() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest)
                && let Ok(content) = removed
            {
                self.bytes = self.bytes.saturating_sub(content.bytes());
            }
        }
        self.bytes += size;
        self.entries.insert(key.to_owned(), result.clone());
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
    colors: &DocumentColors,
    remote: &mut remote::RemoteImages,
    locale: Locale,
    lightbox: &mut Lightbox,
) {
    render_image_with(
        ui,
        base,
        url,
        alt,
        colors,
        remote,
        locale,
        ImageOptions {
            max_width: None,
            caption: true,
            compact: false,
        },
        lightbox,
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
    colors: &DocumentColors,
    remote: &mut remote::RemoteImages,
    locale: Locale,
    lightbox: &mut Lightbox,
) {
    render_image_with(
        ui,
        base,
        url,
        alt,
        colors,
        remote,
        locale,
        ImageOptions {
            max_width: width,
            caption: false,
            compact: true,
        },
        lightbox,
    );
}

#[allow(clippy::too_many_arguments)]
fn render_image_with(
    ui: &mut Ui<'_>,
    base: &Path,
    url: &str,
    alt: &str,
    colors: &DocumentColors,
    remote: &mut remote::RemoteImages,
    locale: Locale,
    options: ImageOptions,
    lightbox: &mut Lightbox,
) {
    let url = url.trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        remote::render(ui, url, alt, colors, remote, locale, options, lightbox);
        return;
    }
    let loaded = if url.starts_with("data:") {
        Some(
            ui.local_mut("aimio-md-image-cache", ImageCache::new, |cache| {
                cache.clear_for(base);
                cache.load(url, || decode::decode_data_url(url))
            }),
        )
    } else {
        resolve_image(base, url).map(|path| {
            let key = path.display().to_string();
            ui.local_mut("aimio-md-image-cache", ImageCache::new, |cache| {
                cache.clear_for(base);
                cache.load(&key, || decode::load_file(&path))
            })
        })
    };
    match loaded {
        None => {
            ui.text(format!("🔗 {url}")).muted();
        }
        Some(Ok(content)) => draw_content(ui, content, alt, options, lightbox),
        Some(Err(error)) => {
            render_placeholder(
                ui,
                colors,
                alt,
                url,
                Some(error.message(locale)),
                options.compact,
            );
        }
    }
}

/// 按内容类型绘制：位图走 `ui.image`；SVG 走 canvas（等比缩到最大宽/可用宽）。
/// 点击图片（response.clicked）打开 lightbox（W5）。
pub(crate) fn draw_content(
    ui: &mut Ui<'_>,
    content: ImageContent,
    alt: &str,
    options: ImageOptions,
    lightbox: &mut Lightbox,
) {
    let available = ui.available_width();
    let max = options
        .max_width
        .unwrap_or(TYPOGRAPHY.image_max_width)
        .min(available)
        .max(1.0);
    let caption_size = TYPOGRAPHY.caption_size;
    let (width, height) = content.size();
    let scale = if width > 0.0 {
        if options.max_width.is_some() {
            max / width
        } else {
            (max / width).min(1.0)
        }
    } else {
        1.0
    };
    let compact = options.compact;
    let open_content = content.clone();
    match content {
        ImageContent::Bitmap(bitmap) => {
            let body = |ui: &mut Ui<'_>| {
                let response = ui
                    .image(&bitmap)
                    .size(width * scale, height * scale)
                    .alt(alt.to_owned())
                    .response();
                if response.clicked() {
                    lightbox.open(open_content.clone(), alt.to_owned());
                }
                if response.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if options.caption && !alt.is_empty() {
                    ui.text(alt.to_owned()).muted().text_size(caption_size);
                }
            };
            if compact {
                ui.column().gap(2).children(body);
            } else {
                ui.column().w_fill().items_center().gap(6).children(body);
            }
        }
        ImageContent::Svg(doc) => {
            let canvas_w = (doc.width * scale).max(1.0);
            let canvas_h = (doc.height * scale).max(1.0);
            let system = ui.font_system().clone();
            let label = if alt.is_empty() {
                "SVG".to_owned()
            } else {
                alt.to_owned()
            };
            let caption = alt.to_owned();
            let show_caption = options.caption;
            let body = |ui: &mut Ui<'_>| {
                let response = ui
                    .canvas(canvas_w, canvas_h)
                    .aria_label(label)
                    .paint(move |p| {
                        svg::paint(p, &doc, (0.0, 0.0), scale, &system);
                    });
                if response.clicked() {
                    lightbox.open(open_content.clone(), alt.to_owned());
                }
                if response.hovered() {
                    ui.set_cursor(CursorIcon::Pointer);
                }
                if show_caption && !caption.is_empty() {
                    ui.text(caption).muted().text_size(caption_size);
                }
            };
            if compact {
                ui.column().gap(2).children(body);
            } else {
                ui.column().w_fill().items_center().gap(6).children(body);
            }
        }
    }
}

/// 图片占位（加载中/失败/子集外）：图标 + alt(url) + 可选说明行。
pub(crate) fn render_placeholder(
    ui: &mut Ui<'_>,
    colors: &DocumentColors,
    alt: &str,
    url: &str,
    message: Option<String>,
    compact: bool,
) {
    if compact {
        ui.column().gap(2).children(|ui| {
            ui.icon(IconName::FileImage);
            if let Some(message) = message {
                ui.text(message)
                    .text_color(colors.caption)
                    .text_size(TYPOGRAPHY.caption_size);
            }
        });
        return;
    }
    ui.column().w_fill().items_center().gap(4).children(|ui| {
        ui.row().gap(6).children(|ui| {
            ui.icon(IconName::FileImage);
            ui.text(format!(
                "{}({url})",
                if alt.is_empty() { "图片" } else { alt }
            ))
            .text_color(colors.caption);
        });
        if let Some(message) = message {
            ui.text(message)
                .text_color(colors.caption)
                .text_size(TYPOGRAPHY.caption_size);
        }
    });
}
