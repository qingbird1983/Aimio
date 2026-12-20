//! L3 排版几何（Phase-12 M2b）：唯一 `InlineFlow`/`BlockFlow` 与各块族排版。
//!
//! 输入 `RichDoc` + `RenderStyle` + 端口（`TextEngine`/`MediaProvider`/`Localizer`）→
//! `LaidDoc`（块高/绘制项/可选中文字/模型映射/锚点/滚动区/缓存）；零 UI/零 cpui，
//! 不解析原始 Markdown/HTML（HTML 片段解析归 `typeset::html`），不解码/不联网。
//!
//! 旧 app `md_base` 文件迁入并统一为唯一入口；app 侧只保留 `LayoutCache` 端口适配、
//! 绘制映射与查询（M2c 收口为 `Scene`/核心查询）。

mod blocks;
mod blocks_table;
mod cache_estimate;
mod code;
mod html_layout;
mod html_table;
mod images;
mod inline_spans;
mod layout;
mod math_inline;
mod math_inline_source;
mod scroll_clip;

pub mod cache;
pub mod callout;
pub mod footnote;
pub mod html;
pub mod image;
pub mod inline;
pub mod inline_html;
pub mod inline_query;
pub mod list;
pub mod quote;
pub mod style;
pub mod table;
pub mod text;
pub mod types;
pub mod wrap;

pub use blocks::row_spacing;
pub use cache::{LayoutCache, LayoutEnv};
pub use layout::layout_doc;
pub use style::RenderStyle;
pub use text::TextEngineExt;
pub use types::{
    ActionKind, BlockUiState, DisplayKey, DisplayOptions, Hit, Item, LaidBlock, LaidDoc, LaidLine,
    LeafBox, MarkVisibility, ModelMap, ScrollRegion, Span, UiState,
};
