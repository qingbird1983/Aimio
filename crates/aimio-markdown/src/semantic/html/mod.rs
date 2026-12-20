//! L1 HTML 纯解析（迁自 app `preview/html/{parse,build,align}` 的纯逻辑；零 UI/cpui）。
//!
//! 只做容错标签扫描、属性/对齐/宽度提取与块/行内片段组装；图片/链接/表格的语义节点化
//! 与跨片段标签配对在 `semantic::{block,inline}`。

mod align;
mod attrs;
mod parse;
mod table;
mod tree;

pub(crate) use align::track_align;
pub(crate) use attrs::{attr, image_attrs_from_pairs};
pub(crate) use parse::Token;
pub(crate) use tree::{Block, HtmlTable, ImageSpec, Piece, blocks_of};

pub(crate) fn tokenize(value: &str) -> Vec<Token> {
    parse::tokenize(value)
}
