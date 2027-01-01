//! 源码文本变更后的派生文档重建（Phase-29 M3）：
//! 块内普通编辑只重解析受影响顶层块并局部拼接 `SourceMap`；结构敏感或无法局部时回退整篇。
//! 两条路径都保留未变块/对应旧块的 `BlockId`，避免展开态与光标所在块被重排丢失。

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use super::import::import;
use super::model::{Block, BlockId, BlockKind, RichDoc};
use super::source_map;
use crate::parse::ParseError;

/// 一次文本替换的重解析计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReparsePlan {
    /// 编辑后新源文本中替换出的区间（`old_range.start .. old_range.start + insert.len()`）。
    pub changed: Range<usize>,
    /// 结构敏感、不在可局部重解析块内或跨块时为 true（整篇重解析）。
    pub full: bool,
    /// 受影响的旧顶层块下标（`full` 时为 None）。
    pub block: Option<usize>,
    /// 旧源文本中被替换的字节区间。
    pub old_range: Range<usize>,
}

/// 计算把旧源 `old_range` 替换为 `insert` 后的重解析计划。
///
/// 只有落在单个段落/标题/代码块源范围内且不触碰块边界的编辑才计划为局部；
/// 局部结果是否仍成立由 `reparse_blocks` 校验（不成立时自动回退整篇）。
pub fn plan_reparse(doc: &RichDoc, old_range: Range<usize>, insert: &str) -> ReparsePlan {
    let changed = old_range.start..old_range.start.saturating_add(insert.len());
    let fallback = ReparsePlan {
        changed: changed.clone(),
        full: true,
        block: None,
        old_range: old_range.clone(),
    };
    let Some(removed) = doc.source.get(old_range.clone()) else {
        return fallback;
    };
    let Some(index) = doc.blocks.iter().position(|block| {
        old_range.start >= block.source.start && old_range.end <= block.source.end
    }) else {
        return fallback;
    };
    let block = &doc.blocks[index];
    if !block.children.is_empty()
        || !matches!(
            block.kind,
            BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::CodeBlock { .. }
        )
    {
        return fallback;
    }
    // 段落/标题内增删换行可能改变块结构（拆块/合并/前缀变化），直接回退整篇。
    let multiline = matches!(block.kind, BlockKind::Paragraph | BlockKind::Heading { .. });
    if multiline
        && (removed.contains('\n')
            || removed.contains('\r')
            || insert.contains('\n')
            || insert.contains('\r'))
    {
        return fallback;
    }
    // 代码块首/末围栏行（含分隔换行）被触碰时回退整篇：删掉闭合围栏会让后续块被吞进代码块，
    // 局部 `import` 无法看出这种跨块结构变化（审计 47·3）。
    if matches!(block.kind, BlockKind::CodeBlock { .. }) {
        let text = &doc.source[block.source.clone()];
        let first_line_end = text
            .find('\n')
            .map_or(block.source.end, |at| block.source.start + at + 1);
        let last_line_start = text
            .rfind('\n')
            .map_or(block.source.start, |at| block.source.start + at);
        if old_range.start < first_line_end || old_range.end > last_line_start {
            return fallback;
        }
    }
    ReparsePlan {
        changed,
        full: false,
        block: Some(index),
        old_range,
    }
}

/// 按计划重建派生文档；局部计划校验失败时自动回退整篇（结果与整篇解析一致）。
pub fn reparse_blocks(
    old: &RichDoc,
    source: &str,
    plan: &ReparsePlan,
) -> Result<RichDoc, ParseError> {
    if !plan.full
        && let Some(doc) = try_reparse_block(old, source, plan)
    {
        return Ok(doc);
    }
    reparse_document(old, source)
}

/// 整篇重解析并保留旧块身份。
pub fn reparse_preserving_ids(source: &str, previous: &RichDoc) -> Result<RichDoc, ParseError> {
    reparse_document(previous, source)
}

fn reparse_document(previous: &RichDoc, source: &str) -> Result<RichDoc, ParseError> {
    let fresh = import(source)?;
    Ok(adopt_fresh(fresh, previous))
}

/// 用已解析的新文档 `fresh` 替换旧文档，并保留未变块的身份（块 id 按内容/位置匹配）；
/// 后台整篇解析落地时直接复用解析结果，避免二次 import（审计 47·10）。
pub fn adopt_fresh(fresh: RichDoc, previous: &RichDoc) -> RichDoc {
    let mapping = map_blocks(
        &fresh.blocks,
        &fresh.source,
        &previous.blocks,
        &previous.source,
    );
    let mut next_id = max_id(&previous.blocks) + 1;
    let mut ids: HashMap<BlockId, BlockId> = HashMap::new();
    let blocks: Vec<Block> = fresh
        .blocks
        .iter()
        .enumerate()
        .map(|(index, block)| {
            let old = mapping[index].map(|old_index| &previous.blocks[old_index]);
            reassign(block, old, &mut next_id, &mut ids)
        })
        .collect();
    let map = source_map::remap_ids(fresh.source_map(), &ids);
    finish(blocks, &fresh.source, map)
}

/// shortcut: 未变块按值克隆（O(块数) 拷贝，免重解析/SourceMap 重建）；若长文档拷贝成瓶颈再引入结构共享。
fn try_reparse_block(old: &RichDoc, source: &str, plan: &ReparsePlan) -> Option<RichDoc> {
    let index = plan.block?;
    let old_block = old.blocks.get(index)?;
    let delta = source.len() as isize - old.source.len() as isize;
    let start = old_block.source.start;
    let new_end = (old_block.source.end as isize).checked_add(delta)?;
    if new_end < start as isize {
        return None;
    }
    let local_text = source.get(start..new_end as usize)?;
    let fresh = import(local_text).ok()?;
    if fresh.blocks.len() != 1 {
        return None;
    }
    let fresh_block = &fresh.blocks[0];
    if fresh_block.source != (0..local_text.len())
        || !same_local_kind(&old_block.kind, &fresh_block.kind)
    {
        return None;
    }
    let mut next_id = max_id(&old.blocks) + 1;
    let mut ids: HashMap<BlockId, BlockId> = HashMap::new();
    let mut new_block = reassign(fresh_block, Some(old_block), &mut next_id, &mut ids);
    shift_block_sources(&mut new_block, start as isize);
    let shifted: HashSet<BlockId> = old.blocks[index + 1..]
        .iter()
        .map(|block| block.id)
        .collect();
    let mut blocks = old.blocks.clone();
    for block in &mut blocks[index + 1..] {
        shift_block_sources(block, delta);
    }
    blocks[index] = new_block;
    let map = source_map::splice_incremental(
        old.source_map(),
        old_block.id,
        &shifted,
        delta,
        fresh.source_map(),
        &ids,
        start,
    );
    Some(finish(blocks, source, map))
}

fn finish(blocks: Vec<Block>, source: &str, mut map: source_map::SourceMap) -> RichDoc {
    let mut doc = RichDoc::new(blocks, source.to_owned());
    source_map::complete_empty_leaves(&mut map, &doc.blocks);
    doc.set_source_map(map);
    doc
}

fn same_local_kind(old: &BlockKind, new: &BlockKind) -> bool {
    match (old, new) {
        (BlockKind::Paragraph, BlockKind::Paragraph) => true,
        (BlockKind::Heading { level: a }, BlockKind::Heading { level: b }) => a == b,
        (BlockKind::CodeBlock { lang: a }, BlockKind::CodeBlock { lang: b }) => a == b,
        _ => false,
    }
}

fn shift_block_sources(block: &mut Block, delta: isize) {
    shift_range(&mut block.source, delta);
    for child in &mut block.children {
        shift_block_sources(child, delta);
    }
}

fn shift_range(range: &mut Range<usize>, delta: isize) {
    let shift = |value: usize| -> usize {
        if delta >= 0 {
            value.saturating_add(delta as usize)
        } else {
            value.saturating_sub(delta.unsigned_abs())
        }
    };
    range.start = shift(range.start);
    range.end = shift(range.end);
}

/// 按旧块对应关系赋 id：有旧块时继承（含同数量子块），新增块分配新 id；同时记录 fresh→final 映射。
fn reassign(
    block: &Block,
    old: Option<&Block>,
    next_id: &mut BlockId,
    ids: &mut HashMap<BlockId, BlockId>,
) -> Block {
    let mut out = block.clone();
    out.id = match old {
        Some(old) => old.id,
        None => {
            let id = *next_id;
            *next_id += 1;
            id
        }
    };
    ids.insert(block.id, out.id);
    let inherit_children = old.is_some_and(|old| old.children.len() == block.children.len());
    out.children = block
        .children
        .iter()
        .enumerate()
        .map(|(index, child)| {
            let old_child = if inherit_children {
                old.and_then(|old| old.children.get(index))
            } else {
                None
            };
            reassign(child, old_child, next_id, ids)
        })
        .collect();
    out
}

fn max_id(blocks: &[Block]) -> BlockId {
    blocks
        .iter()
        .map(|block| block.id.max(max_id(&block.children)))
        .max()
        .unwrap_or(0)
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
