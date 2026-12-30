//! L1 HTML 纯解析（迁自 app `preview/html/{parse,build}` 的纯逻辑；零 UI/cpui）。
//!
//! `semantic::html` 是 HTML 片段解析/构树的唯一实现：L1 归一与旧预览文本共用
//! 同一份类型与 [`blocks_of`]。不设独立解析缓存——排版块级缓存（BlockCacheKey）
//! 已挡住文档不变时的重复展开；如需解析级缓存，接线到排版缓存时按「内容+亮暗」
//! 键并用单条淘汰（审计 39 Nice 20：此前的 `HtmlCache` 零接线、模块注释失实，已删）。

mod align;
mod attrs;
mod parse;
mod preview_text;
mod table;
mod tree;

#[cfg(test)]
mod build_tests;

pub use align::track_align;
pub(crate) use attrs::{attr, image_attrs_from_pairs, style_color_from_pairs};
pub(crate) use parse::Token;
pub use preview_text::preview_text;
pub use table::{HtmlTableCell, HtmlTableRow};
pub use tree::{Block, HtmlTable, ImageSpec, Piece, blocks_of};

pub(crate) fn tokenize(value: &str) -> Vec<Token> {
    parse::tokenize(value)
}
