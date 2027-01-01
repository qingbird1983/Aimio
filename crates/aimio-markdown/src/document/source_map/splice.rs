//! 增量重解析的 `SourceMap` 拼接（Phase-29 M3）：替换块映射 + 后续块偏移平移 + 局部映射并入。

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use super::{LeafMap, SourceMap};
use crate::document::model::{Block, BlockId};

fn shift(value: usize, delta: isize) -> usize {
    if delta >= 0 {
        value.saturating_add(delta as usize)
    } else {
        value.saturating_sub(delta.unsigned_abs())
    }
}

fn shift_range(range: &Range<usize>, delta: isize) -> Range<usize> {
    shift(range.start, delta)..shift(range.end, delta)
}

fn shift_range32(range: &Range<u32>, delta: isize) -> Range<u32> {
    let to_u32 = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
    to_u32(shift(range.start as usize, delta))..to_u32(shift(range.end as usize, delta))
}

fn add_range(range: &Range<usize>, offset: usize) -> Range<usize> {
    range.start.saturating_add(offset)..range.end.saturating_add(offset)
}

fn add_range32(range: &Range<u32>, offset: usize) -> Range<u32> {
    let to_u32 = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
    to_u32((range.start as usize).saturating_add(offset))
        ..to_u32((range.end as usize).saturating_add(offset))
}

/// 按块 id 映射重写映射表的 top/block（整篇重解析后保留旧块身份）。
pub(crate) fn remap_ids(map: &SourceMap, ids: &HashMap<BlockId, BlockId>) -> SourceMap {
    let mut leaves = Vec::with_capacity(map.leaves.len());
    for leaf in &map.leaves {
        let (Some(&top), Some(&block)) = (ids.get(&leaf.top), ids.get(&leaf.block)) else {
            continue;
        };
        let mut copy = leaf.clone();
        copy.top = top;
        copy.block = block;
        leaves.push(copy);
    }
    SourceMap::from_leaves(leaves)
}

/// 增量拼接：去掉被重解析顶层块 `replaced_top` 的旧叶；`shifted_tops` 的叶按 `delta` 平移；
/// 局部新文档的叶按 `ids` 重映射并整体平移 `offset`（局部文本坐标 → 整篇源坐标）。
pub(crate) fn splice_incremental(
    old: &SourceMap,
    replaced_top: BlockId,
    shifted_tops: &HashSet<BlockId>,
    delta: isize,
    local: &SourceMap,
    ids: &HashMap<BlockId, BlockId>,
    offset: usize,
) -> SourceMap {
    let mut leaves = Vec::with_capacity(old.leaves.len() + local.leaves.len());
    let mut replace_slot: Option<usize> = None;
    for leaf in &old.leaves {
        if leaf.top == replaced_top {
            if replace_slot.is_none() {
                replace_slot = Some(leaves.len());
            }
            continue;
        }
        let mut copy = leaf.clone();
        if shifted_tops.contains(&leaf.top) {
            copy.source = shift_range(&copy.source, delta);
            for segment in &mut copy.segments {
                segment.source = shift_range32(&segment.source, delta);
            }
        }
        leaves.push(copy);
    }
    let local_leaves = local_leaves(local, ids, offset);
    let at = replace_slot.unwrap_or_else(|| {
        // 被替换旧块无叶（空块）：按源位置插入到后续块之前。
        leaves
            .iter()
            .position(|leaf| leaf.source.start > offset)
            .unwrap_or(leaves.len())
    });
    leaves.splice(at..at, local_leaves);
    SourceMap::from_leaves(leaves)
}

fn local_leaves(local: &SourceMap, ids: &HashMap<BlockId, BlockId>, offset: usize) -> Vec<LeafMap> {
    let mut out = Vec::with_capacity(local.leaves.len());
    for leaf in &local.leaves {
        let (Some(&top), Some(&block)) = (ids.get(&leaf.top), ids.get(&leaf.block)) else {
            continue;
        };
        let mut copy = leaf.clone();
        copy.top = top;
        copy.block = block;
        copy.source = add_range(&copy.source, offset);
        for segment in &mut copy.segments {
            segment.source = add_range32(&segment.source, offset);
        }
        out.push(copy);
    }
    out
}

/// 为手工构造的空段落（无旧叶）补齐零长度锚点映射。
pub(crate) fn complete_empty_leaves(map: &mut SourceMap, blocks: &[Block]) {
    super::remap::add_empty_leaves(blocks, 0, &mut map.leaves);
}
