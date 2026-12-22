//! 集成测试共享桩（审计 28·11⑤）：`TextEngine`/`MediaProvider`/`Localizer`
//! 的统一 Mock 与常用 `lay` 构造，替代各测试文件逐份复制。
//! 语义有差异的变体（带参数/带记录的 MockMedia、扩展 Localizer 等）仍留在各自文件。
//! 纯测试代码，不进正式产物；各测试 crate 只用到共享桩的一个子集。

#![allow(dead_code)]

use aimio_markdown::document::RichDoc;
use aimio_markdown::ports::{
    DiagramAsset, ImageAsset, ImageRequest, Localizer, MathAsset, MediaProvider, TextEngine,
};
use aimio_markdown::scene::{Color, FontMetrics, FontSpec, Scene};
use aimio_markdown::typeset::{
    DisplayOptions, LaidDoc, LayoutCache, LayoutEnv, RenderStyle, UiState,
};

/// metrics 统一口径（两版 MockText 共用）。
fn metrics(font: &FontSpec) -> FontMetrics {
    FontMetrics {
        ascent: font.size * 0.8,
        descent: font.size * 0.2,
        line_gap: 0.0,
        x_height: font.size * 0.5,
        cap_height: font.size * 0.7,
        cell: font.size * 0.6,
    }
}

/// 等宽文本桩：每字符固定 `0.6 × 字号`（原 m1b / m2 系 / m3_editing_flow 口径）。
pub struct MockText;

impl TextEngine for MockText {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        font.size * 0.6 * text.chars().count() as f32
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        metrics(font)
    }
}

/// 宽文本桩：非 ASCII 字符按双倍宽（原 m1a / scene_query / typeset_flow /
/// m4 / m3_image 口径）。
pub struct MockTextWide;

impl TextEngine for MockTextWide {
    fn measure(&self, text: &str, font: &FontSpec) -> f32 {
        let unit = font.size * 0.6;
        text.chars()
            .map(|ch| if ch.is_ascii() { unit } else { unit * 2.0 })
            .sum()
    }

    fn metrics(&self, font: &FontSpec) -> FontMetrics {
        metrics(font)
    }
}

/// 无媒体桩：图片/公式一律不加载，图表回退源码卡片（原 m2 系 / m3_editing_flow 口径）。
pub struct EmptyMedia;

impl MediaProvider for EmptyMedia {
    fn load_image(&self, _request: &ImageRequest<'_>) -> Option<ImageAsset> {
        None
    }

    fn image_error(&self, _request: &ImageRequest<'_>) -> Option<String> {
        None
    }

    fn layout_math(
        &self,
        _source: &str,
        _display: bool,
        _size: f32,
        _color: Color,
    ) -> Option<MathAsset> {
        None
    }

    fn layout_mermaid(
        &self,
        _source: &str,
        _width: f32,
        _background: Color,
        _dark: bool,
    ) -> Result<DiagramAsset, String> {
        Err("no diagram".to_owned())
    }
}

/// 本地化桩：直接回显 key（`[{key}]`；原多数文件口径）。
pub struct KeyLocalizer;

impl Localizer for KeyLocalizer {
    fn text(&self, key: &str) -> String {
        format!("[{key}]")
    }
}

/// 阅读规格（各文件 lay 复制版的共同字面值）。
fn style() -> RenderStyle {
    RenderStyle::new(false, 16, 1.625, Color::hex(0x1f2329))
}

/// 统一 lay：宽度/编辑态可调；其余规格（暗色 false、16px、1.625 行距、
/// 0x1f2329 墨色、无 base_path、缩放 1.0）与各文件复制版一致。
pub fn lay(doc: &RichDoc, width: f32, editing: bool, ui: &UiState) -> LaidDoc {
    let style = style();
    let text = MockText;
    let media = EmptyMedia;
    let localizer = KeyLocalizer;
    let env = LayoutEnv {
        style: &style,
        text: &text,
        media: &media,
        localizer: &localizer,
        width,
        options: DisplayOptions {
            editing,
            ..Default::default()
        },
        base_path: None,
        scale_factor: 1.0,
    };
    LayoutCache::default().layout(doc, &env, None, ui)
}

/// 统一场景构建（多数文件 scene_of 复制版的共同字面值，纵向窗口 0..3000）。
pub fn scene_of(laid: &LaidDoc, ui: &UiState) -> Scene {
    let localizer = KeyLocalizer;
    aimio_markdown::scene::build(laid, (0.0, 3000.0), ui, &localizer)
}
