//! 统一源码卡直写 `TextDoc` 后的派生文档重建（Phase-29 M2 过渡）：
//! 从新源文本重解析，同时按旧文档恢复顶层块身份，避免展开态/光标所在块被重排丢失。

use super::import::import;
use super::model::{Block, BlockId, RichDoc};
use super::source_map;
use crate::parse::ParseError;

/// shortcut: 每次源码卡编辑整篇重解析并重建 source_map；M3 局部重解析后替换。
pub fn reparse_preserving_ids(source: &str, previous: &RichDoc) -> Result<RichDoc, ParseError> {
    let mut fresh = import(source)?;
    let max_old = max_id(&previous.blocks);
    shift_ids(&mut fresh.blocks, max_old);
    let mapping = map_blocks(&fresh.blocks, source, &previous.blocks, &previous.source);
    for (new_index, old_index) in mapping.into_iter().enumerate() {
        if let Some(old_index) = old_index {
            inherit_ids(&previous.blocks[old_index], &mut fresh.blocks[new_index]);
        }
    }
    let mut rebuilt = RichDoc::new(fresh.blocks, source.to_owned());
    source_map::refresh(&mut rebuilt);
    Ok(rebuilt)
}

fn max_id(blocks: &[Block]) -> BlockId {
    blocks
        .iter()
        .map(|block| block.id.max(max_id(&block.children)))
        .max()
        .unwrap_or(0)
}

fn shift_ids(blocks: &mut [Block], offset: BlockId) {
    for block in blocks {
        block.id += offset;
        shift_ids(&mut block.children, offset);
    }
}

/// 新块 → 旧块下标：前缀/后缀按原文逐字节相同匹配，中间按位置或同类型首块继承。
fn map_blocks(
    new: &[Block],
    new_source: &str,
    old: &[Block],
    old_source: &str,
) -> Vec<Option<usize>> {
    let new_raw: Vec<&str> = new
        .iter()
        .map(|block| new_source.get(block.source.clone()).unwrap_or(""))
        .collect();
    let old_raw: Vec<&str> = old
        .iter()
        .map(|block| old_source.get(block.source.clone()).unwrap_or(""))
        .collect();
    let mut mapping = vec![None; new.len()];
    let shortest = new.len().min(old.len());
    let mut prefix = 0;
    while prefix < shortest && new_raw[prefix] == old_raw[prefix] {
        mapping[prefix] = Some(prefix);
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < shortest - prefix
        && new_raw[new.len() - 1 - suffix] == old_raw[old.len() - 1 - suffix]
    {
        mapping[new.len() - 1 - suffix] = Some(old.len() - 1 - suffix);
        suffix += 1;
    }
    let old_mid = prefix..old.len() - suffix;
    let new_mid = prefix..new.len() - suffix;
    if old_mid.len() == new_mid.len() {
        for offset in 0..old_mid.len() {
            mapping[new_mid.start + offset] = Some(old_mid.start + offset);
        }
    } else if !old_mid.is_empty() && !new_mid.is_empty() {
        let old_first = &old[old_mid.start];
        let target = (new_mid.start..new_mid.end)
            .find(|&index| {
                std::mem::discriminant(&new[index].kind) == std::mem::discriminant(&old_first.kind)
            })
            .unwrap_or(new_mid.start);
        mapping[target] = Some(old_mid.start);
    }
    mapping
}

fn inherit_ids(old: &Block, new: &mut Block) {
    new.id = old.id;
    if old.children.len() == new.children.len() {
        for (old_child, new_child) in old.children.iter().zip(new.children.iter_mut()) {
            inherit_ids(old_child, new_child);
        }
    }
}
