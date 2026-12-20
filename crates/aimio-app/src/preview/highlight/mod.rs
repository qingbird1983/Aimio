//! 高亮门面（Phase-12 M2a）：词法高亮与语言表已迁入 `aimio-markdown::render::highlight`。
//! 本模块只重导出，旧预览/编辑/基座调用方路径不变。

#[cfg(test)]
pub(crate) use aimio_markdown::render::highlight::highlight_source;
pub(crate) use aimio_markdown::render::highlight::{
    HighlightCache, LineState, Token, TokenKind, highlight_line, language_label, resolve_fence,
};
