//! 编辑器后端（零 UI；ADR-0016 P2）。
//!
//! 内部模块私有，对外只经本文件重导出的公开入口调用；不依赖 `cpui`/`aimio-app`。
//! 文档真源仍在 `aimio-markdown::document`；这里只提供编辑器模型/几何/高亮/查找/命令计划。

mod commands;
mod find;
mod find_edit;
mod highlight;
mod layout;
mod model;
mod source_box;
mod text_doc;
mod word_nav;

pub use aimio_markdown::document::SourceSelection;
pub use commands::{SelectionPayload, SelectionReceiver, link_plan, wrap_plan};
pub use find::{FindState, replacement_edits, step, sync_matches};
pub use find_edit::{FindEdit, next_match_after};
pub use highlight::{HIGHLIGHT_LIMIT, Highlights};
pub use layout::{
    Layout, PAD_BOTTOM, PAD_TOP, PAD_X, TAB_WIDTH, VisualLine, ensure_layout, width_of,
};
pub use model::{
    Cursor, EditGroup, EditorState, INDENT, Join, LineIndex, TextPatch, apply, clamp_pos,
    next_boundary, preferred_newline, prev_boundary, word_left, word_right,
};
pub use source_box::{
    backspace_edit, clamp_selection, delete_edit, delete_selection_edit, insert_edit,
    move_horizontal, move_line_edge, normalize_newlines, word_selection,
};
pub use text_doc::{TextDoc, TextEdit, diff_bounds};
