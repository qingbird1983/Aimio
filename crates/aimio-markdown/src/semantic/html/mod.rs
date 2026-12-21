//! L1 HTML 纯解析（迁自 app `preview/html/{parse,build}` 的纯逻辑；零 UI/cpui）。
//!
//! `semantic::html` 是 HTML 片段解析/构树的唯一实现：L1 归一、旧预览文本与覆盖层
//! 共用同一份类型与 `HtmlCache`（按片段内容+亮暗缓存 `blocks_of`）。

mod align;
mod attrs;
mod parse;
mod preview_text;
mod table;
mod tree;

#[cfg(test)]
mod build_tests;

pub use align::track_align;
pub(crate) use attrs::{attr, image_attrs_from_pairs};
pub(crate) use parse::Token;
pub use preview_text::preview_text;
pub use table::{HtmlTableCell, HtmlTableRow};
pub use tree::{Block, HtmlTable, ImageSpec, Piece, blocks_of};

pub(crate) fn tokenize(value: &str) -> Vec<Token> {
    parse::tokenize(value)
}

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// 按「片段内容 + 亮暗」缓存 `blocks_of` 结果：可见 HTML 块每帧不再重复解析。
const HTML_CACHE_LIMIT: usize = 64;

#[derive(Default)]
pub struct HtmlCache {
    entries: HashMap<u64, Rc<Vec<Block>>>,
}

impl HtmlCache {
    pub fn blocks(&mut self, value: &str, dark: bool) -> Rc<Vec<Block>> {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        value.hash(&mut hasher);
        dark.hash(&mut hasher);
        let key = hasher.finish();
        if let Some(cached) = self.entries.get(&key) {
            return Rc::clone(cached);
        }
        let blocks = Rc::new(blocks_of(value, dark));
        if self.entries.len() >= HTML_CACHE_LIMIT {
            self.entries.clear();
        }
        self.entries.insert(key, Rc::clone(&blocks));
        blocks
    }
}

/// 供基座与旧预览读取 HTML 片段块（复用内容+亮暗缓存）。
pub fn html_blocks(value: &str, dark: bool, cache: &mut HtmlCache) -> Rc<Vec<Block>> {
    cache.blocks(value, dark)
}
