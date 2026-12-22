//! Aimio Markdown 总后端（Phase-12 / ADR-0015）。
//!
//! 单向流水线：`parse`（原 `aimio-md`）→ `document`（原 `aimio-richtext`）→ L1 `semantic`
//! 语义归一；L2 `render` / L3 `typeset` / L4 `scene`+`query` 与端口 `ports`。
//!
//! 硬约束：零 UI、零 cpui、零 `aimio-app`；`semantic`/`render`/`typeset`/`scene`/`query` 不直接读 `parse` AST
//! （解析与导入边界只经 `document`/`RichDoc`）。

pub mod document;
pub mod media;
pub mod parse;
pub mod ports;
pub mod query;
pub mod render;
pub mod scene;
pub mod semantic;
pub mod typeset;
