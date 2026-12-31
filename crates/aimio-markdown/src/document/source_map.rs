//! 叶子文本显示偏移 ↔ 整篇源码字节的对应表（Phase-29 M1）。
//!
//! 由解析/导入时 AST 原文范围生成（不改解析语义、不手工 patch）：每个叶文本一份
//! 分段映射 `显示区间 ↔ 源码区间`（等长逐字节对应，不等长时只保证端点吸附；零长源码区间
//! 表示生成文字/占位对象对应点）。查询规则见 Phase-29 设计稿 §映射吸附规则。
//!
//! shortcut: 导入时由 AST 生成；编辑提交后 `refresh` 目前整篇重解析并映射回现有块 id，
//! M3 切源码真源/单源重解析时改为按变更块增量重建。

use std::ops::Range;

use crate::document::model::{
    Block, BlockId, DocPos, PlacePath, RichDoc, RichText, first_pos_in_block, table_cell_ref,
};

/// 单段映射：显示字节区间 ↔ 源码字节区间（绝对整篇偏移）。
#[derive(Clone, Debug, PartialEq, Eq)]
struct Segment {
    display: Range<u32>,
    source: Range<u32>,
}

impl Segment {
    fn equal(display: Range<usize>, source: Range<usize>) -> Option<Self> {
        let to_u32 = |v: usize| u32::try_from(v).ok();
        Some(Self {
            display: to_u32(display.start)?..to_u32(display.end)?,
            source: to_u32(source.start)?..to_u32(source.end)?,
        })
    }
}

/// 一个叶文本的映射（`block` 为实际持有文本的块 id；表格单元格带 `cell`）。
#[derive(Clone, Debug, PartialEq, Eq)]
struct LeafMap {
    top: BlockId,
    block: BlockId,
    cell: Option<u32>,
    /// 该叶可覆盖的源码范围（用于按源码字节挑选叶）；空时退回顶层块范围。
    source: Range<usize>,
    segments: Vec<Segment>,
}

/// 文档源码坐标映射表（随 `RichDoc` 解析结果生成）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceMap {
    leaves: Vec<LeafMap>,
}

/// 导入期记录器（`import_document` 内使用，完成后并入 `RichDoc`）。
#[derive(Default)]
pub(crate) struct SourceMapBuilder {
    leaves: Vec<LeafMap>,
}

impl SourceMapBuilder {
    fn entry_mut(&mut self, block: BlockId, cell: Option<u32>) -> &mut LeafMap {
        if let Some(index) = self
            .leaves
            .iter()
            .position(|leaf| leaf.block == block && leaf.cell == cell)
        {
            return &mut self.leaves[index];
        }
        self.leaves.push(LeafMap {
            top: block,
            block,
            cell,
            source: 0..0,
            segments: Vec::new(),
        });
        self.leaves.last_mut().expect("just pushed")
    }

    fn push_segment(&mut self, block: BlockId, cell: Option<u32>, segment: Segment) {
        let entry = self.entry_mut(block, cell);
        if let Some(last) = entry.segments.last_mut()
            && last.display.end == segment.display.start
            && last.source.end == segment.source.start
            && last.display.len() == last.source.len()
            && segment.display.len() == segment.source.len()
        {
            last.display.end = segment.display.end;
            last.source.end = segment.source.end;
            return;
        }
        entry.segments.push(segment);
    }

    /// 记录文本节点：`raw` 为节点原文切片，`value` 为归一文本，`display_base` 为 `value`
    /// 在叶文本中的起始字节；`source_of(raw_relative_offset)` 返回整篇源码绝对字节。
    /// 记录空单元格/空叶文本的锚点（源码零长度位置）。
    pub(crate) fn record_empty_leaf(&mut self, block: BlockId, cell: Option<u32>, at: usize) {
        let _ = self.entry_mut(block, cell);
        if let Some(seg) = Segment::equal(0..0, at..at) {
            self.push_segment(block, cell, seg);
        }
    }

    pub(crate) fn record_source_block(&mut self, block: BlockId, source: Range<usize>) {
        let _ = self.entry_mut(block, None);
        if let Some(seg) = Segment::equal(0..source.len(), source) {
            self.push_segment(block, None, seg);
        }
    }

    pub(crate) fn record_text(
        &mut self,
        block: BlockId,
        cell: Option<u32>,
        display_base: usize,
        raw: &str,
        value: &str,
        source_of: &dyn Fn(usize) -> usize,
    ) {
        let mut ri = 0usize;
        let mut vi = 0usize;
        while vi < value.len() {
            let Some(ch) = value[vi..].chars().next() else {
                break;
            };
            let ch_len = ch.len_utf8();
            if raw[ri..].starts_with(ch) {
                // 连续直接匹配逐字符合并；跨映射断点时按端点范围（不等长）记段。
                let mut len = ch_len;
                while vi + len < value.len() {
                    let Some(next) = value[vi + len..].chars().next() else {
                        break;
                    };
                    let next_len = next.len_utf8();
                    if raw[ri + len..].starts_with(next)
                        && source_of(ri + len) + next_len == source_of(ri + len + next_len)
                        && source_of(ri) + len + next_len == source_of(ri + len + next_len)
                    {
                        len += next_len;
                    } else {
                        break;
                    }
                }
                if let Some(seg) = Segment::equal(
                    display_base + vi..display_base + vi + len,
                    source_of(ri)..source_of(ri + len),
                ) {
                    self.push_segment(block, cell, seg);
                }
                ri += len;
                vi += len;
                continue;
            }
            // 反斜杠转义：`\x` → 显示 `x`（端点映射到反斜杠前/字符后）。
            if raw[ri..].starts_with('\\') {
                let after = ri + 1;
                if raw[after..].starts_with(ch) {
                    if let Some(seg) = Segment::equal(
                        display_base + vi..display_base + vi + ch_len,
                        source_of(ri)..source_of(after + ch_len),
                    ) {
                        self.push_segment(block, cell, seg);
                    }
                    ri = after + ch_len;
                    vi += ch_len;
                    continue;
                }
            }
            // HTML 实体：`&...;` → 显示字符（端点映射整段实体）。
            if raw[ri..].starts_with('&')
                && let Some(semi) = raw[ri..].find(';')
            {
                let end = ri + semi + 1;
                if let Some(seg) = Segment::equal(
                    display_base + vi..display_base + vi + ch_len,
                    source_of(ri)..source_of(end),
                ) {
                    self.push_segment(block, cell, seg);
                }
                ri = end;
                vi += ch_len;
                continue;
            }
            // 对不上：显示字符作为生成文字（源码零长对应点），源码侧跳过不匹配字节。
            if let Some(seg) = Segment::equal(
                display_base + vi..display_base + vi + ch_len,
                source_of(ri)..source_of(ri),
            ) {
                self.push_segment(block, cell, seg);
            }
            vi += ch_len;
            if ri < raw.len() {
                let skip = raw[ri..].chars().next().map_or(0, char::len_utf8);
                ri += skip;
            }
        }
    }

    /// 记录行内代码/代码块等「源码带围栏、显示只取内容」的映射：在 `raw` 中定位 `value`。
    pub(crate) fn record_embedded(
        &mut self,
        block: BlockId,
        cell: Option<u32>,
        display_base: usize,
        raw: &str,
        value: &str,
        source_of: &dyn Fn(usize) -> usize,
    ) {
        if value.is_empty() {
            return;
        }
        if let Some(offset) = raw.find(value)
            && let Some(seg) = Segment::equal(
                display_base..display_base + value.len(),
                source_of(offset)..source_of(offset + value.len()),
            )
        {
            self.push_segment(block, cell, seg);
            return;
        }
        // 含缩进/转义差异：按文本节点规则逐字符对齐。
        self.record_text(block, cell, display_base, raw, value, source_of);
    }

    /// 记录原子行内对象（占一个 `OBJECT_CHAR`）：显示区间映射到整段源码范围。
    pub(crate) fn record_object(
        &mut self,
        block: BlockId,
        cell: Option<u32>,
        display_base: usize,
        source: Range<usize>,
    ) {
        let len = crate::document::model::OBJECT_CHAR.len_utf8();
        if let Some(seg) =
            Segment::equal(display_base..display_base + len, source.start..source.end)
        {
            self.push_segment(block, cell, seg);
        }
    }

    /// 完成：由块树补全每个叶所属顶层块/叶源码范围；未记录的叶不建项（查询时回退块首/块尾）。
    pub(crate) fn finish(mut self, blocks: &[Block]) -> SourceMap {
        for leaf in &mut self.leaves {
            let Some((top, range)) = locate_top_block(blocks, leaf.block) else {
                continue;
            };
            leaf.top = top.id;
            let starts = leaf.segments.first().map(|s| s.source.start as usize);
            let ends = leaf.segments.last().map(|s| s.source.end as usize);
            leaf.source = match (starts, ends) {
                (Some(start), Some(end)) => start.min(end)..start.max(end),
                _ => range,
            };
            leaf.segments
                .sort_by_key(|seg| (seg.display.start, seg.display.end));
        }
        self.leaves.retain(|leaf| {
            leaf.block != 0
                && blocks
                    .iter()
                    .any(|b| b.id == leaf.top || contains_block(b, leaf.block))
        });
        SourceMap {
            leaves: self.leaves,
        }
    }
}

fn contains_block(block: &Block, id: BlockId) -> bool {
    block.id == id || block.children.iter().any(|child| contains_block(child, id))
}

/// 找 `id` 所在顶层块及顶层源码范围（顶层自身或嵌套块）。
fn locate_top_block(blocks: &[Block], id: BlockId) -> Option<(&Block, Range<usize>)> {
    for top in blocks {
        if top.id == id || contains_block(top, id) {
            return Some((top, top.source.clone()));
        }
    }
    None
}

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
        self.leaves
            .iter()
            .find(|leaf| leaf.block == block && leaf.cell == cell)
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
        let mut candidates: Vec<&LeafMap> = self
            .leaves
            .iter()
            .filter(|leaf| leaf.top == top.id)
            .collect();
        candidates.sort_by_key(|leaf| (leaf.source.start, leaf.source.end));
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

mod remap;
mod splice;
pub(crate) use remap::refresh;
use remap::{find_near_pos, map_leaf_from_source, snap_boundary};
pub(crate) use splice::{complete_empty_leaves, remap_ids, splice_incremental};
