//! 富文档模型与 Markdown 往返编解码（Phase-10 设计稿 §4；Phase-11 扩展结构规则/查找/剪贴板）。
//!
//! - 零 UI、零网络、零新外部依赖（解析复用同 crate `parse`）。
//! - 导入复用 `parse`/markdown-rs AST 与原文偏移，不自建第二解析器。
//! - 未编辑顶层块按原文范围保留字节；编辑过的顶层块规范化重序列化，经源区间补丁写回。
//! - 纯函数编辑规划（`edit` / `flow` / `convert` / `rules` / `search` / `clipboard`）
//!   + 编辑规划器（`planner`，产出 `TextEdit`，不持撤销历史）+ 不变量检查（`invariants`）。

pub mod activity;
mod block_ops;
pub mod callout;
pub mod clipboard;
pub mod convert;
mod edit;
mod export;
mod export_dialect;
mod export_text;
pub mod flow;
pub mod footnote;
mod hash;
mod image_link_html;
mod import;
mod import_inline;
mod inline;
mod inline_rules;
mod invariants;
pub mod link;
pub mod meta;
mod model;
mod mutation;
mod parse_rich;
mod paste;
mod planner;
mod reparse;
pub mod rules;
pub mod search;
mod selection;
mod source;
mod source_map;
mod sync;
mod table;
mod text;
mod text_edit;
pub(crate) mod toc;
mod wiki;

pub use activity::{SelectionActivity, selection_activity};
pub use block_ops::{
    BlockMove, block_markdown, can_move_block, delete_block, move_block, move_block_to,
};
pub use callout::{CalloutFold, CalloutKind, format_head, parse_head};
pub use clipboard::{rich_text_slice_markdown, selection_markdown};
pub use convert::{
    BlockTarget, ConvertOptions, InsertBlock, can_convert_target, can_insert_block, insert_block,
    set_block_kind, set_block_kind_with,
};
pub use edit::{
    EditError, EditKind, EditPlan, FormatMark, SourcePatch, apply_link, delete_selection,
    insert_cell_break, insert_line_break, insert_text, insert_text_styled, paste, set_link,
    split_block, toggle_format, toggle_task,
};
pub use export::{ExportError, export_markdown, serialize_block};
pub use export_text::{export_html, export_plain_text};
pub use image_link_html::{image_tag as html_image_tag, image_tag_at as html_image_tag_at};
pub use import::{import, import_document, import_inline, import_table_cells};
pub use inline::{image_markdown, inline_markdown};
pub use inline_rules::{InputAssistHit, apply_input_assist};
pub use invariants::check_invariants;
pub use link::{LinkContext, LinkContextMode, link_context};
pub(crate) use model::table_cell_ref;
pub use model::{
    Align, Block, BlockId, BlockKind, CalloutHead, DocPos, DocSelection, Eol, InlineObject,
    LinkTarget, Marks, OBJECT_CHAR, PlacePath, RichDoc, RichText, Run, block_plain_text,
    semantic_hash,
};
pub use parse_rich::parse_rich;
pub use paste::{looks_structured_markdown, paste_markdown};
pub use planner::EditPlanner;
pub use reparse::{ReparsePlan, adopt_fresh, plan_reparse, reparse_blocks, reparse_preserving_ids};
pub use rules::{BlockRule, RuleTrigger, apply_block_rule, detect_block_rule};
pub use search::{
    FIND_MATCH_LIMIT, FindMatch, FindResults, find_ranges, replace_all, replace_match,
};
pub use selection::SourceSelection;
pub use source::{
    set_callout_head, set_code_language, set_inline_image, set_inline_image_full,
    set_inline_image_ref, set_inline_math, set_source_block,
};
pub use source_map::SourceMap;
pub use text_edit::{TextEdit, diff_bounds};
pub use wiki::{WikiLinkRef, collect_wiki_links};

/// 显示位置（`DocPos`）→ 整篇源码字节（Phase-29 M1；经 `RichDoc::source_map`）。
pub fn doc_to_source(doc: &RichDoc, pos: &DocPos) -> usize {
    doc.source_map().to_source(doc, pos)
}

/// 整篇源码字节 → 最近可编辑位置（`DocPos`）。
pub fn source_to_doc(doc: &RichDoc, byte: usize) -> DocPos {
    doc.source_map().from_source(doc, byte)
}

/// 指定块（顶层或嵌套）所属顶层块的源码范围。
pub fn source_range_of_block(doc: &RichDoc, id: BlockId) -> Option<std::ops::Range<usize>> {
    doc.source_map().block_range(doc, id)
}
pub use table::{
    TableContext, TableEdit, TableEnter, edit_table, table_context, table_enter_action,
    table_step_selection,
};
