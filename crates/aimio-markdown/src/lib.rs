//! Aimio Markdown 总后端（Phase-12 / ADR-0015）。
//!
//! 单向流水线：`parse`（原 `aimio-md`）→ `document`（原 `aimio-richtext`）→ L1 `semantic`
//! 语义归一；L2 渲染样式 / L3 排版几何 / L4 出口场景随 M2~M4 迁入（`scene` 先立自有几何与
//! 场景类型，`ports` 放文本测量/媒体/本地化/绘制端口 trait）。
//!
//! 硬约束：零 UI、零 cpui、零 `aimio-app`；`semantic`/`scene` 不直接读 `parse` AST
//! （解析与导入边界只经 `document`/`RichDoc`）。

pub mod document;
pub mod parse;
pub mod ports;
pub mod render;
pub mod scene;
pub mod semantic;
pub mod typeset;
