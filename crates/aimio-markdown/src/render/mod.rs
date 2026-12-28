//! L2 渲染样式层（Phase-12 M2a）：主题调色板、排版规格、阅读偏好范围与语法高亮词法。
//!
//! 零 UI/零 cpui：颜色用自有 `scene::Color`、规格用纯数值；app 的 `ReadingStyle` 与
//! `preview::{document_theme,typography,diagram_theme,highlight}` 仅做 cpui 映射/门面。

pub mod colors;
pub mod diagram;
pub mod highlight;
pub mod reading;
pub mod typography;

pub use colors::{CalloutKind, CalloutTone, DocumentColors, SyntaxColors, callout_tone, colors};
pub use diagram::{DiagramColors, DiagramSpec, DiagramStyle, diagram_colors};
pub use reading::{
    READING_FONT_SIZE_DEFAULT, READING_FONT_SIZE_LARGE, READING_FONT_SIZE_MAX,
    READING_FONT_SIZE_MIN, READING_FONT_SIZE_SMALL, READING_FONT_SIZE_XLARGE,
    READING_LINE_HEIGHT_COMPACT, READING_LINE_HEIGHT_DEFAULT, READING_LINE_HEIGHT_LOOSE,
    READING_LINE_HEIGHT_MAX, READING_LINE_HEIGHT_MIN, READING_PARAGRAPH_SPACING_COMPACT,
    READING_PARAGRAPH_SPACING_DEFAULT, READING_PARAGRAPH_SPACING_LOOSE,
    READING_PARAGRAPH_SPACING_MAX, READING_PARAGRAPH_SPACING_MIN, clamp_reading_font_size,
    clamp_reading_line_height, clamp_reading_paragraph_spacing,
};
pub use typography::{
    CodeSpec, HeadingSpec, ListSpec, MathSpec, PageSpec, QuoteSpec, TYPOGRAPHY, TableSpec,
    TextSpec, Typography,
};
