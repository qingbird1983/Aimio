//! 统一 Markdown 排版基座（Phase-12，ADR-0014）。
//!
//! 唯一基座：统一文档/块视图（`aimio-richtext::RichDoc`）→ 排版 → 整页方框流
//! `LaidDoc`（每块 `LaidBlock`：高度/绘制项/可选中文字/字符↔模型映射/锚点/滚动区）
//! → 唯一绘制与几何查询。阅读、翻译回填、编辑、缩略图卡片只做基座上的覆盖层。
//!
//! 当前为 **W0 垂直切片**：段落/标题/列表/表格/代码/公式/图片占位等块可排版、命中、
//! 取光标矩形并产出绘制项；尚未接入阅读/翻译/编辑/缩略图用户路径（W1 影子对比起接入）。
//! 禁止模式层自行计算坐标/行盒/折行/列宽/块间距（设计稿 §3.4）。

#![allow(dead_code, unused_imports)] // TODO(ADR-0014): W1 起接入阅读/翻译/编辑/缩略图后移除。

mod blocks;
mod blocks_table;
mod cache;
mod cache_estimate;
mod code;
mod html;
mod html_table;
mod images;
mod inline;
pub(crate) mod inline_html;
mod inline_query;
mod inline_spans;
mod layout;
mod math_inline;
mod math_inline_source;
mod paint;
pub(crate) mod query;
mod scroll_clip;
#[cfg(test)]
mod shadow_tests;
#[cfg(test)]
mod tests;
mod types;

pub(crate) use blocks::row_spacing;
pub(crate) use cache::LayoutCache;
pub(crate) use layout::layout_doc;
pub(crate) use paint::paint_doc;
pub(crate) use types::{
    ActionKind, BlockUiState, DisplayKey, DisplayOptions, Hit, Item, LaidBlock, LaidDoc, LaidLine,
    LeafBox, MarkVisibility, ModelMap, ScrollRegion, Span, UiState,
};
