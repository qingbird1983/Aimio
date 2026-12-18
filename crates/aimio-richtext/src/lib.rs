//! 富文档模型与 Markdown 往返编解码（Phase-10 设计稿 §4）。
//!
//! - 零 UI、零网络、零新外部依赖（仅依赖 workspace 内 `aimio-md`）。
//! - 导入复用 `aimio-md`/markdown-rs AST 与原文偏移，不自建第二解析器。
//! - 未编辑顶层块按原文范围保留字节；编辑过的顶层块规范化重序列化，经源区间补丁写回。
//!
//! W0 原型范围：模型 + 导入 + 序列化 + 源区间补丁；编辑规则/事务/撤销由 W1 补齐。

mod export;
mod import;
mod inline;
mod model;

pub use export::{ExportError, serialize_block};
pub use import::import;
pub use inline::inline_markdown;
pub use model::{
    Align, Block, BlockId, BlockKind, CalloutHead, DocPos, Eol, InlineObject, LinkTarget, Marks,
    OBJECT_CHAR, PlacePath, RichDoc, RichText, Run, semantic_hash,
};
