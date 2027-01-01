//! `SourceMap` 查询：显示偏移 ↔ 源码字节换算、块范围与源字节定位（自 `source_map.rs` 外移守体量门禁）。

use std::ops::Range;

use super::remap::{find_near_pos, map_leaf_from_source, snap_boundary};
use super::{LeafMap, Segment, SourceMap, contains_block, locate_top_block};
use crate::document::model::{
    Block, BlockId, DocPos, PlacePath, RichDoc, RichText, first_pos_in_block, table_cell_ref,
};

struct Resolved<'a> {
    block: &'a Block,
    cell: Option<u32>,
    text: &'a RichText,
}

fn resolve<'a>(doc: &'a RichDoc, pos: &DocPos) -> Option<Resolved<'a>> {
    let top = doc.blocks.iter().find(|b| b.id == pos.block)?;
    let mut block = top;
    let mut path = &pos.path;
    loop {
        match path {
            PlacePath::Text => {
                return Some(Resolved {
                    block,
                    cell: None,
                    text: &block.text,
                });
            }
            PlacePath::Cell(cell) => {
                let text = table_cell_ref(block, *cell as usize)?;
                return Some(Resolved {
                    block,
                    cell: Some(*cell),
                    text,
                });
            }
            PlacePath::Child(index, rest) => {
                block = block.children.get(*index as usize)?;
                path = rest;
            }
        }
    }
}

/// 按块 id + 单元格定位叶在 `DocPos` 里的路径与文本。
fn leaf_path(
    doc: &RichDoc,
    block_id: BlockId,
    cell: Option<u32>,
) -> Option<(BlockId, PlacePath, usize)> {
    fn search_children(blocks: &[Block], id: BlockId, indices: &mut Vec<u32>) -> Option<Vec<u32>> {
        for (index, block) in blocks.iter().enumerate() {
            indices.push(index as u32);
            if block.id == id {
                return Some(indices.clone());
            }
            if let Some(found) = search_children(&block.children, id, indices) {
                return Some(found);
            }
            indices.pop();
        }
        None
    }
    let top = doc.blocks.iter().find(|b| contains_block(b, block_id))?;
    let indices = if top.id == block_id {
        Vec::new()
    } else {
        let mut indices = Vec::new();
        search_children(&top.children, block_id, &mut indices)?
    };
    let mut path = match cell {
        Some(c) => PlacePath::Cell(c),
        None => PlacePath::Text,
    };
    for &index in indices.iter().rev() {
        path = PlacePath::Child(index, Box::new(path));
    }
    let len = find_block(top, block_id)
        .map(|block| match cell {
            Some(c) => table_cell_ref(block, c as usize).map_or(0, |t| t.text.len()),
            None => {
                crate::document::model::source_text(block).map_or(block.text.text.len(), str::len)
            }
        })
        .unwrap_or(0);
    Some((top.id, path, len))
}

fn find_block(block: &Block, id: BlockId) -> Option<&Block> {
    if block.id == id {
        return Some(block);
    }
    for child in &block.children {
        if let Some(found) = find_block(child, id) {
            return Some(found);
        }
    }
    None
}

impl SourceMap {
    fn leaf_entry(&self, block: BlockId, cell: Option<u32>) -> Option<&LeafMap> {
        self.index
            .get(&(block, cell))
            .map(|&slot| &self.leaves[slot])
    }

    /// 从显示位置（`DocPos`）换算整篇源码字节。
    pub fn to_source(&self, doc: &RichDoc, pos: &DocPos) -> usize {
        let Some(resolved) = resolve(doc, pos) else {
            return 0;
        };
        let fallback =
            locate_top_block(&doc.blocks, resolved.block.id).map_or(0, |(top, _)| top.source.start);
        let Some(leaf) = self.leaf_entry(resolved.block.id, resolved.cell) else {
            return fallback;
        };
        let max_display = leaf
            .segments
            .last()
            .map_or(0, |seg| seg.display.end as usize);
        let offset = pos.offset.min(resolved.text.text.len().max(max_display));
        if leaf.segments.is_empty() {
            return leaf.source.start.max(fallback);
        }
        let mut chosen: Option<&Segment> = None;
        for seg in &leaf.segments {
            if seg.display.start as usize <= offset {
                chosen = Some(seg);
            } else {
                break;
            }
        }
        let Some(seg) = chosen else {
            return leaf.segments[0].source.start as usize;
        };
        let display_start = seg.display.start as usize;
        let display_len = (seg.display.end - seg.display.start) as usize;
        let source_start = seg.source.start as usize;
        let source_len = (seg.source.end - seg.source.start) as usize;
        let within = offset.saturating_sub(display_start);
        if within >= display_len {
            if within == display_len {
                return source_start + source_len;
            }
            // 落在段间（通常为生成文字）：退回该段源码末端。
            return source_start + source_len;
        }
        if display_len == source_len {
            source_start + within
        } else if within == 0 {
            source_start
        } else {
            source_start + source_len
        }
    }

    /// 同一叶内模型显示区间 → 整篇源码字节范围。
    ///
    /// 起点跳过元素开标记（与 `to_source` 一致）；终点取前一个内容段的源末端，不跨过闭标记。
    pub fn to_source_range(
        &self,
        doc: &RichDoc,
        pos: &DocPos,
        range: std::ops::Range<usize>,
    ) -> std::ops::Range<usize> {
        let start_pos = DocPos {
            offset: range.start,
            ..pos.clone()
        };
        let start = self.to_source(doc, &start_pos);
        if range.end <= range.start {
            return start..start;
        }
        let end = resolve(doc, pos).and_then(|resolved| {
            let leaf = self.leaf_entry(resolved.block.id, resolved.cell)?;
            leaf.segments.iter().find_map(|seg| {
                let display_start = seg.display.start as usize;
                let display_end = seg.display.end as usize;
                if display_start < range.end && range.end <= display_end {
                    let within = range.end - display_start;
                    let display_len = display_end - display_start;
                    let source_len = (seg.source.end - seg.source.start) as usize;
                    let source_start = seg.source.start as usize;
                    Some(if display_len == source_len {
                        source_start + within
                    } else {
                        source_start + source_len
                    })
                } else {
                    None
                }
            })
        });
        let end = end.unwrap_or_else(|| {
            self.to_source(
                doc,
                &DocPos {
                    offset: range.end,
                    ..pos.clone()
                },
            )
        });
        start..end.max(start)
    }

    /// 从整篇源码字节换算到最近的显示位置（吸附规则见设计稿）。
    pub fn from_source(&self, doc: &RichDoc, byte: usize) -> DocPos {
        let byte = byte.min(doc.source.len());
        let top = doc
            .blocks
            .iter()
            .rev()
            // 空块锚点优先（连续空段落共享同一锚点时取最后一个，对应新插入的空段）。
            .find(|block| block.source.is_empty() && block.source.start == byte)
            .or_else(|| {
                doc.blocks.iter().find(|block| {
                    !block.source.is_empty()
                        && block.source.start <= byte
                        && byte < block.source.end
                })
            })
            .or_else(|| {
                // 块尾边界（不含分隔换行）优先落在该块末端，而不是跳到下一块。
                doc.blocks
                    .iter()
                    .find(|block| !block.source.is_empty() && block.source.end == byte)
            })
            .or_else(|| {
                doc.blocks
                    .iter()
                    .find(|block| !block.source.is_empty() && byte < block.source.start)
            })
            .or_else(|| {
                doc.blocks
                    .iter()
                    .rev()
                    .find(|block| !block.source.is_empty())
            });
        let Some(top) = top else {
            return doc.start_pos();
        };
        // `by_top` 已按 (source.start, source.end) 排序，免逐叶过滤/排序。
        let candidates: Vec<&LeafMap> = self
            .by_top
            .get(&top.id)
            .map(|slots| slots.iter().map(|&slot| &self.leaves[slot]).collect())
            .unwrap_or_default();
        if candidates.is_empty() {
            let mut indices = Vec::new();
            if let Some(pos) = first_pos_in_block(top, top.id, &mut indices) {
                return find_near_pos(doc, top, pos, byte);
            }
            return doc.start_pos();
        }
        // 选包含 byte 的叶；否则取后一个叶首（标记/间隙吸附到后文本），无则取最后叶尾。
        let containing = candidates
            .iter()
            .find(|leaf| {
                !leaf.source.is_empty() && leaf.source.start <= byte && byte < leaf.source.end
            })
            .copied();
        let (leaf, pinned) = if let Some(leaf) = containing {
            (leaf, None)
        } else if let Some(leaf) = candidates.iter().find(|leaf| leaf.source.end == byte) {
            // 叶文本末尾（如表格单元格文本后的填充空格）精确落回前一个叶末端。
            (*leaf, Some(usize::MAX))
        } else if let Some(next) = candidates.iter().find(|leaf| leaf.source.start > byte) {
            (*next, Some(0usize))
        } else if let Some(last) = candidates.last() {
            (*last, Some(usize::MAX))
        } else {
            return doc.start_pos();
        };
        let offset = match pinned {
            Some(0) => 0,
            Some(_) => map_leaf_from_source(leaf, leaf.source.end),
            None => map_leaf_from_source(leaf, byte),
        };
        let Some((top_id, path, len)) = leaf_path(doc, leaf.block, leaf.cell) else {
            return doc.start_pos();
        };
        let offset = snap_boundary(doc, top_id, &path, offset.min(len)).min(len);
        DocPos {
            block: top_id,
            path,
            offset,
        }
    }

    /// 顶层块（或嵌套块所属顶层块）的完整源码范围。
    pub fn block_range(&self, doc: &RichDoc, id: BlockId) -> Option<Range<usize>> {
        locate_top_block(&doc.blocks, id).map(|(_, range)| range)
    }

    /// 源字节所在顶层块及范围（用于分栏/源码展开/选区定位）。
    pub fn block_at_source(&self, doc: &RichDoc, byte: usize) -> Option<(BlockId, Range<usize>)> {
        let byte = byte.min(doc.source.len());
        let block = doc
            .blocks
            .iter()
            .find(|b| !b.source.is_empty() && b.source.start <= byte && byte < b.source.end)
            .or_else(|| {
                doc.blocks
                    .iter()
                    .find(|b| !b.source.is_empty() && byte < b.source.start)
            })
            .or_else(|| doc.blocks.iter().rev().find(|b| !b.source.is_empty()))?;
        Some((block.id, block.source.clone()))
    }
}
