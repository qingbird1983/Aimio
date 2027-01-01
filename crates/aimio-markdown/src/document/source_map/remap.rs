use std::ops::Range;

use super::{LeafMap, Segment, SourceMap};
use crate::document::model::{
    Block, BlockId, BlockKind, DocPos, PlacePath, RichDoc, first_pos_in_block, last_pos_in_block,
};

/// 编辑后刷新文档源映射（`RichDoc.source` 与各块 `source` 范围已由同步器更新）。
///
/// shortcut: 目前对整篇 `source` 重新解析并映射回现有块 id，M3 单源重解析改为按变更块增量重建。
pub(crate) fn refresh(doc: &mut RichDoc) {
    let Ok(parsed) = crate::document::import::import(&doc.source) else {
        doc.set_source_map(SourceMap::default());
        return;
    };
    let map = remap(parsed.source_map(), &parsed, doc);
    doc.set_source_map(map);
}

fn remap(map: &SourceMap, parsed: &RichDoc, target: &RichDoc) -> SourceMap {
    use std::collections::HashMap;

    // 解析文档顶层块 → 目标文档顶层块（空占位块不参与解析，按 source 范围/序号匹配）。
    let mut top_pairs: Vec<(&Block, &Block)> = Vec::new();
    let mut used = vec![false; target.blocks.len()];
    for parsed_top in &parsed.blocks {
        let exact = target
            .blocks
            .iter()
            .enumerate()
            .find(|(index, block)| {
                !used[*index] && !block.is_blank_paragraph() && block.source == parsed_top.source
            })
            .or_else(|| {
                target
                    .blocks
                    .iter()
                    .enumerate()
                    .filter(|(index, block)| !used[*index] && !block.is_blank_paragraph())
                    .max_by_key(|(_, block)| overlap(&block.source, &parsed_top.source))
            })
            .filter(|(_, block)| overlap(&block.source, &parsed_top.source) > 0)
            .or_else(|| {
                target
                    .blocks
                    .iter()
                    .enumerate()
                    .find(|(index, block)| !used[*index] && !block.is_blank_paragraph())
            });
        if let Some((index, block)) = exact {
            used[index] = true;
            top_pairs.push((parsed_top, block));
        }
    }

    let mut block_map: HashMap<BlockId, BlockId> = HashMap::new();
    let mut top_map: HashMap<BlockId, BlockId> = HashMap::new();
    for (parsed_top, target_top) in top_pairs {
        top_map.insert(parsed_top.id, target_top.id);
        map_block_ids(parsed_top, target_top, &mut block_map);
    }

    let mut leaves = Vec::with_capacity(map.leaves.len());
    for leaf in &map.leaves {
        let Some(&top) = top_map.get(&leaf.top) else {
            continue;
        };
        let Some(&block) = block_map.get(&leaf.block) else {
            continue;
        };
        let mut remapped = leaf.clone();
        remapped.top = top;
        remapped.block = block;
        remapped.source = leaf.source.clone();
        leaves.push(remapped);
    }
    add_empty_leaves(&target.blocks, 0, &mut leaves);
    SourceMap::from_leaves(leaves)
}

pub(super) fn add_empty_leaves(blocks: &[Block], parent_top: BlockId, out: &mut Vec<LeafMap>) {
    for block in blocks {
        let top = if parent_top == 0 {
            block.id
        } else {
            parent_top
        };
        if matches!(block.kind, BlockKind::Paragraph)
            && block.text.text.is_empty()
            && block.source.is_empty()
            && !out
                .iter()
                .any(|leaf| leaf.block == block.id && leaf.cell.is_none())
        {
            let at = block.source.start;
            if let (Ok(at32), Some(seg)) = (u32::try_from(at), Segment::equal(0..0, at..at)) {
                out.push(LeafMap {
                    top,
                    block: block.id,
                    cell: None,
                    source: at32 as usize..at32 as usize,
                    segments: vec![seg],
                });
            }
        }
        add_empty_leaves(&block.children, top, out);
    }
}

fn overlap(a: &Range<usize>, b: &Range<usize>) -> usize {
    let start = a.start.max(b.start);
    let end = a.end.min(b.end);
    end.saturating_sub(start)
}

fn map_block_ids(
    parsed: &Block,
    target: &Block,
    out: &mut std::collections::HashMap<BlockId, BlockId>,
) {
    out.insert(parsed.id, target.id);
    for (p, t) in parsed.children.iter().zip(&target.children) {
        map_block_ids(p, t, out);
    }
}

pub(super) fn map_leaf_from_source(leaf: &LeafMap, byte: usize) -> usize {
    if leaf.segments.is_empty() {
        return 0;
    }
    let next = leaf
        .segments
        .iter()
        .find(|seg| (seg.source.end as usize) > byte && (seg.source.start as usize) <= byte);
    if let Some(seg) = next {
        let display_start = seg.display.start as usize;
        let display_len = (seg.display.end - seg.display.start) as usize;
        let source_start = seg.source.start as usize;
        let source_len = (seg.source.end - seg.source.start) as usize;
        if display_len == 0 {
            return display_start;
        }
        if byte == source_start {
            return display_start;
        }
        if display_len == source_len {
            return display_start + (byte - source_start).min(display_len);
        }
        return display_start + display_len;
    }
    // 落在两个叶段之间的语法标记上：吸附到后一个可落位文本首；没有则前段尾。
    if let Some(seg) = leaf
        .segments
        .iter()
        .find(|seg| (seg.source.start as usize) > byte)
    {
        return seg.display.start as usize;
    }
    leaf.segments
        .last()
        .map_or(0, |seg| seg.display.end as usize)
}

pub(super) fn snap_boundary(
    doc: &RichDoc,
    block: BlockId,
    path: &PlacePath,
    offset: usize,
) -> usize {
    let pos = DocPos {
        block,
        path: path.clone(),
        offset,
    };
    let text = match doc.text_at(&pos) {
        Some(text) => text.text.as_str(),
        None => match crate::document::source::source_text_at(doc, &pos) {
            Some(text) => text,
            None => return 0,
        },
    };
    let mut clamped = offset.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    clamped
}

pub(super) fn find_near_pos(doc: &RichDoc, top: &Block, fallback: DocPos, byte: usize) -> DocPos {
    if byte >= top.source.end
        && let Some(pos) = last_pos(top, top.id)
    {
        return pos;
    }
    if let Some(pos) = first_pos(top, top.id) {
        return pos;
    }
    let _ = doc;
    fallback
}

fn first_pos(block: &Block, top: BlockId) -> Option<DocPos> {
    let mut indices = Vec::new();
    first_pos_in_block(block, top, &mut indices)
}

fn last_pos(block: &Block, top: BlockId) -> Option<DocPos> {
    let mut indices = Vec::new();
    last_pos_in_block(block, top, &mut indices)
}
