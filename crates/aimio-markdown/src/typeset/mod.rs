//! L3 排版几何（Phase-12 M2b/M3）：唯一 `InlineFlow`/`BlockFlow` 与各块族排版。
//!
//! 输入 L1 `LayoutGroup`（`RichDoc` 经 `semantic` 归一投影）+ `RenderStyle` + 端口
//! （`TextEngine`/`MediaProvider`/`Localizer`）→ `LaidDoc`（块高/绘制项/可选中文字/模型映射/
//! 锚点/滚动区/媒体请求/缓存）；零 UI/零 cpui，不解析原始 Markdown/HTML，不解码/不联网。

mod blocks;
mod blocks_table;
mod cache_estimate;
mod code;
mod code_card;
mod diagram_card;
mod display;
mod footnote_layout;
mod images;
mod inline_flat;
mod inline_markup;
mod inline_spans;
mod layout;
mod layout_flow;
mod math_inline;
mod math_inline_source;
mod media_card;
mod scroll_clip;
mod source_box;
mod source_card;
mod source_scan;
mod table_layout;
mod table_width;

pub mod cache;
mod cache_support;
pub mod callout;
pub mod footnote;
pub mod image;
pub mod inline;
pub mod inline_query;
pub mod list;
pub mod quote;
pub mod style;
pub mod table;
pub mod text;
pub mod types;
pub mod wrap;

pub use cache::LayoutCache;
pub use cache_support::LayoutEnv;
pub use display::{MarkerTransient, SourceDisplay};
pub use layout::layout_doc;
pub use style::RenderStyle;
pub use text::TextEngineExt;
pub use types::{
    ActionKind, BlockChrome, BlockUiState, DisplayKey, DisplayOptions, Hit, HoverRing, Item,
    LaidBlock, LaidDoc, LaidLine, LeafBox, MarkVisibility, MediaButton, MediaKind, MediaLink,
    MediaSlot, ModelMap, ScrollRegion, SourceCardMap, Span, UiState, WikiLinkStatus,
};
