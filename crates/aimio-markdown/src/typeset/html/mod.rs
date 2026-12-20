//! HTML 片段解析与布局树（L3）：纯解析（手写扫描器）与块级/行内片段组装；
//! 原 app `preview/html/{parse,build}` 迁入核心，app 旧预览与 L3 共用同一份实现。

pub mod align;
pub mod build;
pub mod parse;

pub use align::track_align;
pub use build::{Align, Block, HtmlTable, ImageSpec, Piece, WidthSpec, blocks_of};
pub use build::{
    Align as HtmlAlign, Block as HtmlBlock, ImageSpec as HtmlImageSpec, Piece as HtmlPiece,
    WidthSpec as HtmlWidthSpec,
};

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

/// 供 L3 基座与旧预览读取 HTML 片段块（复用内容+亮暗缓存）。
pub fn html_blocks(value: &str, dark: bool, cache: &mut HtmlCache) -> Rc<Vec<Block>> {
    cache.blocks(value, dark)
}
