//! 富文档模型与 Markdown 往返编解码（Phase-10 设计稿 §4；Phase-11 扩展结构规则/查找/剪贴板）。
//!
//! - 零 UI、零网络、零新外部依赖（解析复用同 crate `parse`）。
//! - 导入复用 `parse`/markdown-rs AST 与原文偏移，不自建第二解析器。
//! - 未编辑顶层块按原文范围保留字节；编辑过的顶层块规范化重序列化，经源区间补丁写回。
//! - 纯函数编辑规划（`edit` / `flow` / `convert` / `rules` / `search` / `clipboard`）
//!   + 统一 apply / 快照撤销（`history`）+ 不变量检查（`invariants`）。

pub mod activity;
mod block_ops;
pub mod callout;
pub mod clipboard;
pub mod convert;
mod edit;
mod export;
pub mod flow;
pub mod footnote;
mod hash;
mod history;
mod html_text_link;
mod image_link;
mod image_link_html;
mod image_link_runs;
mod import;
mod inline;
mod inline_rules;
mod invariants;
pub mod link;
pub mod meta;
mod model;
mod mutation;
mod parse_rich;
mod paste;
pub mod rules;
pub mod search;
mod source;
mod sync;
mod table;
mod text;

pub use activity::{SelectionActivity, selection_activity};
pub use block_ops::{
    BlockMove, block_markdown, can_move_block, delete_block, move_block, move_block_to,
};
pub use callout::{CalloutKind, format_head, parse_head};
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
pub use history::{History, MAX_HISTORY_BYTES, MAX_HISTORY_STEPS, RichEditor};
pub use html_text_link::{
    html_text_link_context, inline_html_link_context, remove_html_text_link,
    remove_inline_html_link, set_html_text_link, set_inline_html_link,
};
pub use image_link::{
    ImageLinkContext, image_link_context, image_link_context_at, remove_image_link,
    remove_image_link_at, set_image_link, set_image_link_at,
};
pub use image_link_html::{image_tag as html_image_tag, image_tag_at as html_image_tag_at};
pub use import::{import, import_document};
pub use inline::inline_markdown;
pub use inline_rules::{InputAssistHit, apply_input_assist};
pub use invariants::check_invariants;
pub use link::{LinkContext, LinkContextMode, link_context};
pub(crate) use model::table_cell_ref;
pub use model::{
    Align, Block, BlockId, BlockKind, CalloutHead, DocPos, DocSelection, Eol, InlineObject,
    LinkTarget, Marks, OBJECT_CHAR, PlacePath, RichDoc, RichText, Run, semantic_hash,
};
pub use parse_rich::parse_rich;
pub use paste::{looks_structured_markdown, paste_markdown};
pub use rules::{BlockRule, RuleTrigger, apply_block_rule, detect_block_rule};
pub use search::{
    FIND_MATCH_LIMIT, FindMatch, FindResults, find_ranges, replace_all, replace_match,
};
pub use source::{
    set_callout_head, set_code_language, set_inline_image, set_inline_image_full,
    set_inline_image_ref, set_inline_math, set_source_block,
};
pub use table::{
    TableContext, TableEdit, TableEnter, edit_table, table_context, table_enter_action,
    table_step_selection,
};
