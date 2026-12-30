//! cpui 端口适配层（审计 27·20 从 `cache.rs` 拆出；Phase-18 收窄为
//! `CpuiText`/`CpuiCodec`/`Strings`/场景门面）：文本测量、位图字节解码、文案键与场景门面。
//! 排版几何全部来自 `aimio_markdown::typeset`；公式/图表/图片引擎与缓存均已在后端。

use std::sync::Arc;

use aimio_i18n::t;

use aimio_markdown::media::image::{RasterFormat, RasterImage};
use aimio_markdown::ports::{Localizer, RasterCodec, TextEngine};
use aimio_markdown::scene::{Color as CoreColor, FontMetrics, FontRole, FontSpec};
use aimio_markdown::typeset::{LaidDoc, RenderStyle, UiState};

use crate::preview::document_theme::ReadingStyle;

/// 核心 `Color` → cpui `Color`。
pub(crate) fn to_core_color(color: cpui::Color) -> CoreColor {
    CoreColor {
        r: color.r,
        g: color.g,
        b: color.b,
        a: color.a,
    }
}

/// 核心 `FontSpec` → cpui `Font`：
/// 公式 → KaTeX 栈；代码/行内代码 → 代码字体栈；源码框/界面 chrome → 系统等宽/UI；
/// 其余文档文本 → 文档字体栈（栈为空时 cpui 自动继续回退 UI 字体）。
pub(crate) fn cpui_font(font: &FontSpec) -> cpui::Font {
    use crate::preview::fonts;
    let kind = match font.role {
        FontRole::MathMain => fonts::MATH_MAIN,
        FontRole::MathItalic => fonts::MATH_ITALIC,
        FontRole::MathBold => fonts::MATH_BOLD,
        FontRole::MathBoldItalic => fonts::MATH_BOLD_ITALIC,
        FontRole::MathDoubleStruck => fonts::MATH_DOUBLE_STRUCK,
        FontRole::MathScript => fonts::MATH_SCRIPT,
        FontRole::MathFraktur => fonts::MATH_FRAKTUR,
        FontRole::MathTypewriter => fonts::MATH_TYPEWRITER,
        FontRole::Code | FontRole::InlineCode => fonts::CODE_FONT_STACK,
        FontRole::Source | FontRole::Ui => {
            if font.monospace {
                cpui::FontKind::Mono
            } else {
                cpui::FontKind::Ui
            }
        }
        _ => fonts::DOC_FONT_STACK,
    };
    let mut out = cpui::Font::new(kind, font.size);
    out = out.weight(cpui::FontWeight(font.weight));
    if font.italic {
        out = out.italic();
    }
    if font.tabular_nums {
        out = out.tabular_nums();
    }
    out
}

/// app `ReadingStyle` → 核心 `RenderStyle`（调色板取核心真源，界面前景色由 app 主题映射）。
pub(crate) fn render_style(style: &ReadingStyle) -> RenderStyle {
    let is_dark = style.colors.is_dark;
    RenderStyle {
        colors: aimio_markdown::render::colors::colors(is_dark),
        typo: style.typo,
        strike: style.strike,
        still: style.still,
        ui_foreground: to_core_color(crate::ui::tokens::app_theme(is_dark, false).foreground),
        ui_accent: to_core_color(crate::ui::tokens::app_theme(is_dark, false).accent),
    }
}

/// cpui `FontSystem` 的 `TextEngine` 适配器。
pub(crate) struct CpuiText<'a>(pub(crate) &'a cpui::FontSystem);

impl TextEngine for CpuiText<'_> {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        self.0.measure(cpui_font(font), text)
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        let metrics = self.0.metrics(cpui_font(font));
        FontMetrics {
            ascent: metrics.ascent,
            descent: metrics.descent,
            line_gap: 0.0,
            x_height: metrics.x_height,
            cap_height: metrics.cap_height,
            cell: metrics.cell,
        }
    }
}

/// cpui 位图解码的 `RasterCodec` 适配器：PNG/JPEG/WebP 字节 → 核心 RGBA `RasterImage`。
pub(crate) struct CpuiCodec;

impl RasterCodec for CpuiCodec {
    fn decode(&self, bytes: &[u8], format: RasterFormat) -> Result<RasterImage, String> {
        let bitmap = match format {
            RasterFormat::Png => cpui::Bitmap::from_png(bytes),
            RasterFormat::Jpeg => cpui::Bitmap::from_jpeg(bytes),
            RasterFormat::Webp => cpui::Bitmap::from_webp(bytes),
        }
        .map_err(|error| error.to_string())?;
        let (width, height) = bitmap.size();
        let rgba: Arc<[u8]> = Arc::from(bitmap.rgba());
        RasterImage::from_rgba(width, height, rgba)
            .ok_or_else(|| "decoded image does not match its size".to_owned())
    }
}

/// 核心 `RasterImage` → cpui `Bitmap`（共享 RGBA 像素）。
///
/// `cpui::Bitmap` 每次构造会分配新 key；cpui 的缩小副本缓存按 `(bitmap.key(), size)`
/// 索引（`context/images.rs`），每帧重建会让缩放缓存永不命中（审计 45·19）。这里按
/// 像素 `Arc` 的稳定分配地址缓存 Bitmap 并做小 LRU（同时持有像素 Arc，避免地址复用
/// 错配），同一张图跨帧/跨帧显示复用同一个 key。
/// `cpui_bitmap` 缓存项：持有像素 Arc 保证分配地址在缓存期内不被复用（避免 key 冲撞）。
struct BitmapCacheEntry {
    _bytes: Arc<[u8]>,
    bitmap: cpui::Bitmap,
    tick: u64,
    bytes: usize,
}

#[derive(Default)]
struct BitmapCache {
    map: std::collections::HashMap<(usize, usize, u32, u32), BitmapCacheEntry>,
    clock: u64,
    total_bytes: usize,
}

thread_local! {
    static CPUI_BITMAP_CACHE: std::cell::RefCell<BitmapCache> =
        std::cell::RefCell::new(BitmapCache::default());
}

const BITMAP_CACHE_MAX_ENTRIES: usize = 24;
const BITMAP_CACHE_MAX_BYTES: usize = 96 * 1024 * 1024;

pub(crate) fn cpui_bitmap(raster: &RasterImage) -> Option<cpui::Bitmap> {
    let (width, height) = raster.pixel_size();
    let bytes = raster.pixel_arc();
    let key: (usize, usize, u32, u32) = (bytes.as_ptr() as usize, bytes.len(), width, height);
    CPUI_BITMAP_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        cache.clock += 1;
        let tick = cache.clock;
        if let Some(entry) = cache.map.get_mut(&key) {
            entry.tick = tick;
            return Some(entry.bitmap.clone());
        }
        let bitmap = cpui::Bitmap::from_rgba(width, height, Arc::clone(&bytes))?;
        let entry_bytes = bytes.len();
        while !cache.map.is_empty()
            && (cache.map.len() >= BITMAP_CACHE_MAX_ENTRIES
                || cache.total_bytes.saturating_add(entry_bytes) > BITMAP_CACHE_MAX_BYTES)
        {
            let Some(oldest) = cache
                .map
                .iter()
                .min_by_key(|(_, entry)| entry.tick)
                .map(|(key, _)| *key)
            else {
                break;
            };
            if let Some(removed) = cache.map.remove(&oldest) {
                cache.total_bytes = cache.total_bytes.saturating_sub(removed.bytes);
            }
        }
        cache.total_bytes = cache.total_bytes.saturating_add(entry_bytes);
        cache.map.insert(
            key,
            BitmapCacheEntry {
                _bytes: bytes,
                bitmap: bitmap.clone(),
                tick,
                bytes: entry_bytes,
            },
        );
        Some(bitmap)
    })
}

/// 清空 `cpui_bitmap` 缓存（文档关闭/切离时调用，随图片缓存生命周期释放）。
pub(crate) fn clear_cpui_bitmap_cache() {
    CPUI_BITMAP_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        cache.map.clear();
        cache.total_bytes = 0;
    });
}

#[cfg(test)]
mod bitmap_cache_tests {
    use super::*;
    use std::sync::Arc;

    fn raster(width: u32, height: u32) -> RasterImage {
        RasterImage::from_rgba(
            width,
            height,
            Arc::<[u8]>::from(vec![7u8; (width * height * 4) as usize]),
        )
        .expect("raster")
    }

    #[test]
    fn same_pixel_allocation_reuses_bitmap_key() {
        clear_cpui_bitmap_cache();
        let image = raster(4, 4);
        assert_eq!(CPUI_BITMAP_CACHE.with(|c| c.borrow().map.len()), 0);
        let a = cpui_bitmap(&image).expect("bitmap");
        let b = cpui_bitmap(&image.clone()).expect("bitmap");
        assert_eq!(a.size(), b.size());
        assert_eq!(
            CPUI_BITMAP_CACHE.with(|c| c.borrow().map.len()),
            1,
            "clone shares pixel Arc → one cached cpui::Bitmap"
        );
        // 同一像素内容但不同分配（像素不同对象）应各自缓存，不误用旧 key。
        let other = raster(4, 4);
        let _ = cpui_bitmap(&other).expect("bitmap");
        assert_eq!(CPUI_BITMAP_CACHE.with(|c| c.borrow().map.len()), 2);
        clear_cpui_bitmap_cache();
        assert_eq!(CPUI_BITMAP_CACHE.with(|c| c.borrow().map.len()), 0);
    }

    #[test]
    fn cache_evicts_least_recently_used_entries() {
        clear_cpui_bitmap_cache();
        let images: Vec<RasterImage> = (0..(24 + 3)).map(|_| raster(2, 2)).collect();
        for image in &images {
            let _ = cpui_bitmap(image).expect("bitmap");
        }
        assert!(
            CPUI_BITMAP_CACHE.with(|c| c.borrow().map.len()) <= 24,
            "cache stays bounded"
        );
        clear_cpui_bitmap_cache();
    }
}

pub(crate) struct Strings;

impl Localizer for Strings {
    fn text(&self, key: &str) -> String {
        match key {
            "preview-code-scroll" => t!("preview-code-scroll").to_string(),
            "preview-code-wrap" => t!("preview-code-wrap").to_string(),
            "preview-code-fold" => t!("preview-code-fold").to_string(),
            "preview-code-unfold" => t!("preview-code-unfold").to_string(),
            "preview-code-zoom" => t!("preview-code-zoom").to_string(),
            "preview-code-copy" => t!("preview-code-copy").to_string(),
            "preview-code-copied" => t!("preview-code-copied").to_string(),
            "richtext-code-language-action" => t!("richtext-code-language-action").to_string(),
            "preview-table-copy" => t!("preview-table-copy").to_string(),
            "preview-table-copied" => t!("preview-table-copied").to_string(),
            "richtext-frontmatter-expand" => t!("richtext-frontmatter-expand").to_string(),
            "richtext-callout-edit" => t!("richtext-callout-edit").to_string(),
            "richtext-frontmatter-fold" => t!("richtext-frontmatter-fold").to_string(),
            "richtext-media-source-open" => t!("richtext-media-source-open").to_string(),
            "richtext-media-source-close" => t!("richtext-media-source-close").to_string(),
            "richtext-media-source-copy" => t!("richtext-media-source-copy").to_string(),
            "richtext-media-source-copied" => t!("richtext-media-source-copied").to_string(),
            "richtext-media-zoom" => t!("richtext-media-zoom").to_string(),
            "richtext-image-remote" => t!("richtext-image-remote").to_string(),
            "richtext-image-failed" => t!("richtext-image-failed").to_string(),
            "preview-image-loading" => t!("preview-image-loading").to_string(),
            "preview-callout-note" => t!("preview-callout-note").to_string(),
            "preview-callout-tip" => t!("preview-callout-tip").to_string(),
            "preview-callout-important" => t!("preview-callout-important").to_string(),
            "preview-callout-warning" => t!("preview-callout-warning").to_string(),
            "preview-callout-caution" => t!("preview-callout-caution").to_string(),
            "preview-mermaid-too-many-edges" => t!("preview-mermaid-too-many-edges").to_string(),
            _ => key.to_owned(),
        }
    }

    fn text_with(&self, key: &str, arg: &str) -> String {
        match key {
            "preview-task-toggle" => t!("preview-task-toggle", text = arg).to_string(),
            "preview-mermaid-parse-failed" => {
                t!("preview-mermaid-parse-failed", reason = arg).to_string()
            }
            "preview-mermaid-unsupported-diagram" => {
                t!("preview-mermaid-unsupported-diagram", kind = arg).to_string()
            }
            "preview-image-load-failed" => {
                t!("preview-image-load-failed", reason = arg).to_string()
            }
            "preview-svg-unsupported" => t!("preview-svg-unsupported", feature = arg).to_string(),
            _ => format!("{} {}", self.text(key), arg),
        }
    }
}

/// 场景生成门面：核心 `Scene` 生成 + app 本地化端口（`Strings`）。
pub(crate) fn build_scene(
    laid: &LaidDoc,
    viewport: (f32, f32),
    ui_state: &UiState,
) -> aimio_markdown::scene::Scene {
    aimio_markdown::scene::build(laid, viewport, ui_state, &Strings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::FontKind;

    #[test]
    fn font_roles_map_to_document_code_math_and_chrome_fonts() {
        let kind = |font: &FontSpec| cpui_font(font).kind;
        assert_eq!(kind(&FontSpec::ui(15.0)), FontKind::Custom(8));
        assert_eq!(
            kind(&FontSpec::new(FontRole::Heading(1), 20.0)),
            FontKind::Custom(8)
        );
        assert_eq!(
            kind(&FontSpec::new(FontRole::Caption, 13.0)),
            FontKind::Custom(8)
        );
        assert_eq!(kind(&FontSpec::mono(13.0)), FontKind::Custom(9));
        assert_eq!(
            kind(&FontSpec::new(FontRole::InlineCode, 13.0)),
            FontKind::Custom(9)
        );
        assert_eq!(kind(&FontSpec::chrome(11.0)), FontKind::Ui);
        assert_eq!(kind(&FontSpec::source(13.0)), FontKind::Mono);
        assert_eq!(
            kind(&FontSpec::new(FontRole::MathMain, 19.0)),
            FontKind::Custom(0)
        );
        // 代码字重/斜体随字体规格保留。
        let code = cpui_font(&FontSpec::mono(13.0).weight(350));
        assert_eq!(code.kind, FontKind::Custom(9));
        assert_eq!(code.weight, cpui::FontWeight(350));
    }
}
