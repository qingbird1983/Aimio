//! 富文档模型与 Markdown 往返编解码（Phase-10 设计稿 §4）。
//!
//! - 零 UI、零网络、零新外部依赖（仅依赖 workspace 内 `aimio-md`）。
//! - 导入复用 `aimio-md`/markdown-rs AST 与原文偏移，不自建第二解析器。
//! - 未编辑顶层块按原文范围保留字节；编辑过的顶层块规范化重序列化，经源区间补丁写回。
//! - 纯函数编辑规划（`edit`）+ 统一 apply / 快照撤销（`history`）+ 不变量检查（`invariants`）。

mod edit;
mod export;
mod history;
mod import;
mod inline;
mod invariants;
mod model;
mod mutation;
mod paste;
mod source;
mod sync;
mod table;
mod text;

pub use edit::{
    EditError, EditKind, EditPlan, FormatMark, SourcePatch, delete_selection, insert_text, paste,
    set_link, split_block, toggle_format, toggle_task,
};
pub use export::{ExportError, serialize_block};
pub use history::{History, MAX_HISTORY_BYTES, MAX_HISTORY_STEPS, RichEditor};
pub use import::import;
pub use inline::inline_markdown;
pub use invariants::check_invariants;
pub use model::{
    Align, Block, BlockId, BlockKind, CalloutHead, DocPos, DocSelection, Eol, InlineObject,
    LinkTarget, Marks, OBJECT_CHAR, PlacePath, RichDoc, RichText, Run, semantic_hash,
};
pub use source::{set_code_language, set_inline_image, set_inline_math, set_source_block};
pub use table::{TableEdit, edit_table};
