//! 语法高亮门面（Phase-12 M2a；Phase-15 起源码编辑器高亮已迁入 `aimio-editor`）：
//! 只重导出核心 `aimio-markdown::render::highlight` 的 token 类型供绘制适配使用。

pub(crate) use aimio_markdown::render::highlight::{Token, TokenKind};
