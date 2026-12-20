//! 块语义哈希：种类 + 文本 + 子块（不含 id/source/origin_hash；空段落占位不参与）。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::document::model::Block;

/// 块语义哈希：种类 + 文本 + 子块（不含 id/source/origin_hash）。
pub fn semantic_hash(block: &Block) -> u64 {
    let mut hasher = DefaultHasher::new();
    hash_block(block, &mut hasher);
    hasher.finish()
}

pub(crate) fn hash_block(block: &Block, hasher: &mut DefaultHasher) {
    block.kind.hash(hasher);
    block.text.hash(hasher);
    // 空段落占位（容器内/顶层）在 Markdown 中无字节表示，不参与语义哈希。
    let children: Vec<&Block> = block
        .children
        .iter()
        .filter(|child| !child.is_blank_paragraph())
        .collect();
    children.len().hash(hasher);
    for child in children {
        hash_block(child, hasher);
    }
}
