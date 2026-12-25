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

/// 核心 `FontSpec` → cpui `Font`（UI/等宽/公式 KaTeX 字体栈 + 字重/斜体/等宽数字）。
pub(crate) fn cpui_font(font: &FontSpec) -> cpui::Font {
    use crate::preview::fonts;
    let math_kind = match font.role {
        FontRole::MathMain => Some(fonts::MATH_MAIN),
        FontRole::MathItalic => Some(fonts::MATH_ITALIC),
        FontRole::MathBold => Some(fonts::MATH_BOLD),
        FontRole::MathBoldItalic => Some(fonts::MATH_BOLD_ITALIC),
        FontRole::MathDoubleStruck => Some(fonts::MATH_DOUBLE_STRUCK),
        FontRole::MathScript => Some(fonts::MATH_SCRIPT),
        FontRole::MathFraktur => Some(fonts::MATH_FRAKTUR),
        FontRole::MathTypewriter => Some(fonts::MATH_TYPEWRITER),
        _ => None,
    };
    let mut out = match math_kind {
        Some(kind) => cpui::Font::new(kind, font.size),
        None if font.monospace => cpui::Font::mono(font.size),
        None => cpui::Font::ui(font.size),
    };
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

/// 核心 `RasterImage` → cpui `Bitmap`（共享 RGBA 像素；`cpui::Bitmap` 每次构造会分配新 key，
/// 绘制适配层按需构造）。
pub(crate) fn cpui_bitmap(raster: &RasterImage) -> Option<cpui::Bitmap> {
    let (width, height) = raster.pixel_size();
    cpui::Bitmap::from_rgba(width, height, raster.pixel_arc())
}

pub(crate) struct Strings;

impl Localizer for Strings {
    fn text(&self, key: &str) -> String {
        match key {
            "preview-code-scroll" => t!("preview-code-scroll").to_string(),
            "preview-code-wrap" => t!("preview-code-wrap").to_string(),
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
            "richtext-media-link-edit" => t!("richtext-media-link-edit").to_string(),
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
