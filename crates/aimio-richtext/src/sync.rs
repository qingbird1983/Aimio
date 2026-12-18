//! 顶层模型 diff 与文件投影源区间补丁同步。

use std::ops::Range;

use crate::edit::{EditError, SourcePatch};
use crate::export::serialize_block;
use crate::model::*;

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
    let pieces: Vec<String> = work.blocks[new_range.clone()]
        .iter()
        .map(|block| serialize_block(block, old.eol))
        .collect::<Result<Vec<_>, _>>()?;
    for piece in &pieces {
        if piece.trim().is_empty() {
            return Err(EditError::Serialize("serialized block is empty".into()));
        }
    }
    let (span, replacement) = if pieces.is_empty() {
        if old_range.start == 0 && old_range.end == old.blocks.len() {
            (0..old.source.len(), String::new())
        } else if old_range.end < old.blocks.len() {
            (
                old.blocks[old_range.start].source.start..old.blocks[old_range.end].source.start,
                String::new(),
            )
        } else {
            (
                old.blocks[old_range.start - 1].source.end
                    ..old.blocks[old_range.end - 1].source.end,
                String::new(),
            )
        }
    } else if old_range.is_empty() {
        if !old.blocks.is_empty() {
            return Err(EditError::Unsupported(
                "top-level insertion before existing block".into(),
            ));
        }
        (0..old.source.len(), pieces.join(&sep))
    } else {
        (
            old.blocks[old_range.start].source.start..old.blocks[old_range.end - 1].source.end,
            pieces.join(&sep),
        )
    };
    let delta = replacement.len() as isize - (span.end - span.start) as isize;
    let mut new_source =
        String::with_capacity(old.source.len() - (span.end - span.start) + replacement.len());
    new_source.push_str(&old.source[..span.start]);
    new_source.push_str(&replacement);
    new_source.push_str(&old.source[span.end..]);
    work.source = new_source;
    work.eol = old.eol;

    // 未改前缀块保持原范围；替换块按新文本长度分配范围；后缀块整体平移。
    let prefix_len = old_range.start.min(new_range.start);
    for index in 0..prefix_len {
        work.blocks[index].source = old.blocks[index].source.clone();
    }
    let mut cursor = span.start;
    for (offset, index) in new_range.clone().enumerate() {
        let len = pieces[offset].len();
        let block = &mut work.blocks[index];
        block.source = cursor..cursor + len;
        refresh_origins(block);
        cursor += len + sep.len();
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
    if span.start == span.end && replacement.is_empty() {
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
