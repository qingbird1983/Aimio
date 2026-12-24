//! 顶层模型 diff 与文件投影源区间补丁同步。
//!
//! 顶层空段落（`Block::is_blank_paragraph`）在 Markdown 投影中无字节表示：编辑期保留在
//! 文档中作光标占位/段尾回车的新段，同步时跳过序列化并用空 `source` 锚点定位；
//! 首次输入后它变成普通块，再以顶层插入补丁写入投影。

use std::ops::Range;

use crate::document::edit::{EditError, SourcePatch};
use crate::document::export::serialize_block;
use crate::document::model::*;

fn refresh_origins(block: &mut Block) {
    for child in &mut block.children {
        refresh_origins(child);
    }
    block.origin_hash = semantic_hash(block);
}

fn shift_range(range: &Range<usize>, delta: isize, boundary: usize) -> Range<usize> {
    let shift = |value: usize| -> usize {
        if value < boundary {
            value
        } else if delta >= 0 {
            value + delta as usize
        } else {
            value.saturating_sub(delta.unsigned_abs())
        }
    };
    shift(range.start)..shift(range.end)
}

/// 空段落的锚点：后一个非空块起点（插入在此前）优先，否则前一非空块终点。
fn anchor_blank_blocks(blocks: &mut [Block]) {
    for index in 0..blocks.len() {
        if !blocks[index].is_blank_paragraph() {
            continue;
        }
        let next = blocks[index + 1..]
            .iter()
            .find(|block| !block.is_blank_paragraph())
            .map(|block| block.source.start);
        let prev = blocks[..index]
            .iter()
            .rev()
            .find(|block| !block.is_blank_paragraph())
            .map(|block| block.source.end);
        let at = next.or(prev).unwrap_or(0);
        blocks[index].source = at..at;
    }
}

fn resync(
    work: &mut RichDoc,
    old: &RichDoc,
    old_range: Range<usize>,
    new_range: Range<usize>,
) -> Result<Vec<SourcePatch>, EditError> {
    if old_range.is_empty() && new_range.is_empty() {
        return Ok(Vec::new());
    }
    let sep = format!("{}{}", old.eol.as_str(), old.eol.as_str());
    // 重用查找的索引（审计 35 Nice）：按 BlockId 建 id → 下标映射，重用查找从
    // O(区间 × 全旧块) 降到 O(1)/块；5000 块跨全篇拖拽此前 10-30ms 单次。
    let mut by_id: std::collections::HashMap<BlockId, usize> =
        std::collections::HashMap::with_capacity(old.blocks.len());
    for (index, block) in old.blocks.iter().enumerate() {
        by_id.entry(block.id).or_insert(index);
    }
    let mut pieces = Vec::with_capacity(new_range.len());
    for block in &work.blocks[new_range.clone()] {
        if block.is_blank_paragraph() {
            pieces.push(String::new());
        } else {
            // 未修改而仅重排/挪位的块（整块相等：含 id、内容与旧投影）复用旧原文切片，
            // 避免重排把非规范书写（如 `__粗__`）改成规范形式（Phase-20 M3 字节保真）。
            let reused = by_id
                .get(&block.id)
                .and_then(|index| {
                    let old_block = &old.blocks[*index];
                    (old_block == block).then_some(old_block)
                })
                .and_then(|old_block| old.source.get(old_block.source.clone()))
                .map(|raw| raw.trim_end_matches(['\r', '\n']))
                .filter(|raw| !raw.is_empty())
                .map(str::to_owned);
            let piece = match reused {
                Some(raw) => raw,
                None => serialize_block(block, old.eol)?,
            };
            if piece.trim().is_empty() {
                return Err(EditError::Serialize("serialized block is empty".into()));
            }
            pieces.push(piece);
        }
    }
    let old_eff: Vec<usize> = old_range
        .clone()
        .filter(|&index| !old.blocks[index].is_blank_paragraph())
        .collect();
    let new_eff: Vec<usize> = pieces
        .iter()
        .enumerate()
        .filter(|(_, piece)| !piece.is_empty())
        .map(|(offset, _)| new_range.start + offset)
        .collect();
    let joined = pieces
        .iter()
        .filter(|piece| !piece.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(&sep);

    let mut leading = 0usize;
    let (span, replacement) = if old_eff.is_empty() {
        if new_eff.is_empty() {
            (0..0, String::new())
        } else {
            // 插入非空块（可能取代空段占位）：后侧非空块前插入，否则末尾前置分隔。
            let next = (old_range.end..old.blocks.len())
                .find(|&index| !old.blocks[index].is_blank_paragraph());
            if let Some(index) = next {
                let at = old.blocks[index].source.start;
                (at..at, format!("{joined}{sep}"))
            } else {
                let prev = (0..old_range.start)
                    .rev()
                    .find(|&index| !old.blocks[index].is_blank_paragraph());
                match prev {
                    Some(index) => {
                        let at = old.blocks[index].source.end;
                        leading = sep.len();
                        (at..at, format!("{sep}{joined}"))
                    }
                    None => (0..old.source.len(), joined),
                }
            }
        }
    } else {
        let first = old_eff[0];
        let last = *old_eff.last().unwrap_or(&first);
        if new_eff.is_empty() {
            // 纯删除：后侧有非空块则连带其后分隔，否则连带前分隔；全删清空投影。
            let next =
                (last + 1..old.blocks.len()).find(|&index| !old.blocks[index].is_blank_paragraph());
            if let Some(index) = next {
                let end = old.blocks[index].source.start;
                (old.blocks[first].source.start..end, String::new())
            } else if let Some(index) = (0..first)
                .rev()
                .find(|&index| !old.blocks[index].is_blank_paragraph())
            {
                (
                    old.blocks[index].source.end..old.blocks[last].source.end,
                    String::new(),
                )
            } else {
                (0..old.source.len(), String::new())
            }
        } else {
            let mut span = old.blocks[first].source.start..old.blocks[last].source.end;
            // 部分顶层块（列表）的原生 source 范围含块后换行；替换文本不以换行结尾时
            // 保留该换行作为块分隔，避免吞掉邻块空行。
            if !joined.is_empty() && !joined.ends_with('\n') {
                let consumed = &old.source[span.clone()];
                if consumed.ends_with("\r\n") {
                    span.end -= 2;
                } else if consumed.ends_with('\n') {
                    span.end -= 1;
                }
            }
            (span, joined)
        }
    };
    let span_len = span.end - span.start;
    let delta = replacement.len() as isize - span_len as isize;
    let mut new_source = String::with_capacity(old.source.len() - span_len + replacement.len());
    new_source.push_str(&old.source[..span.start]);
    new_source.push_str(&replacement);
    new_source.push_str(&old.source[span.end..]);
    work.source = new_source;
    work.eol = old.eol;

    // 未改前缀块保持原范围；新范围非空块按新文本长度依次分配（空块最后统一重算锚点）。
    for index in 0..old_range.start {
        work.blocks[index].source = old.blocks[index].source.clone();
    }
    let mut cursor = span.start + leading;
    let mut first_piece = true;
    for (offset, piece) in pieces.iter().enumerate() {
        if piece.is_empty() {
            continue;
        }
        if !first_piece {
            cursor += sep.len();
        }
        first_piece = false;
        let index = new_range.start + offset;
        let len = piece.len();
        work.blocks[index].source = cursor..cursor + len;
        refresh_origins(&mut work.blocks[index]);
        cursor += len;
    }
    let suffix = old.blocks.len() - old_range.end;
    let new_suffix_start = new_range.end;
    if work.blocks.len() - new_suffix_start != suffix {
        return Err(EditError::Invariant(
            "top-level diff prefix/suffix mismatch".into(),
        ));
    }
    for offset in 0..suffix {
        let old_block = &old.blocks[old_range.end + offset];
        let block = &mut work.blocks[new_suffix_start + offset];
        block.source = shift_range(&old_block.source, delta, span.end);
    }
    anchor_blank_blocks(&mut work.blocks);
    // 新范围内的空段占位不参与序列化，但也刷新 origin_hash，保持不变量一致。
    for index in new_range {
        refresh_origins(&mut work.blocks[index]);
    }
    if span.is_empty() && replacement.is_empty() {
        return Ok(Vec::new());
    }
    Ok(vec![SourcePatch {
        range: span,
        replacement,
    }])
}

pub(crate) fn resync_diff(
    work: &mut RichDoc,
    old: &RichDoc,
) -> Result<Vec<SourcePatch>, EditError> {
    let max_prefix = old.blocks.len().min(work.blocks.len());
    let mut prefix = 0;
    while prefix < max_prefix && old.blocks[prefix] == work.blocks[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    let max_suffix = max_prefix - prefix;
    while suffix < max_suffix
        && old.blocks[old.blocks.len() - 1 - suffix] == work.blocks[work.blocks.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old_range = prefix..old.blocks.len() - suffix;
    let new_range = prefix..work.blocks.len() - suffix;
    resync(work, old, old_range, new_range)
}
