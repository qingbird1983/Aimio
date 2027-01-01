//! 叶子文本显示偏移 ↔ 整篇源码字节的对应表（Phase-29 M1）。
//!
//! 由解析/导入时 AST 原文范围生成（不改解析语义、不手工 patch）：每个叶文本一份
//! 分段映射 `显示区间 ↔ 源码区间`（等长逐字节对应，不等长时只保证端点吸附；零长源码区间
//! 表示生成文字/占位对象对应点）。查询规则见 Phase-29 设计稿 §映射吸附规则。
//!
//! shortcut: 导入时由 AST 生成；编辑提交后 `refresh` 目前整篇重解析并映射回现有块 id，
//! M3 切源码真源/单源重解析时改为按变更块增量重建。

use std::collections::HashMap;
use std::ops::Range;

use crate::document::model::{Block, BlockId};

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
    /// `(block, cell)` → 叶下标（查询 O(1)）。
    index: HashMap<(BlockId, Option<u32>), usize>,
    /// 顶层块 → 该块叶下标（按 `(source.start, source.end)` 排序，`from_source` 二分）。
    by_top: HashMap<BlockId, Vec<usize>>,
}

impl SourceMap {
    fn from_leaves(leaves: Vec<LeafMap>) -> Self {
        let mut index = HashMap::with_capacity(leaves.len());
        let mut by_top: HashMap<BlockId, Vec<usize>> = HashMap::new();
        for (slot, leaf) in leaves.iter().enumerate() {
            index.insert((leaf.block, leaf.cell), slot);
            by_top.entry(leaf.top).or_default().push(slot);
        }
        for slots in by_top.values_mut() {
            slots.sort_by_key(|&slot| {
                let leaf = &leaves[slot];
                (leaf.source.start, leaf.source.end)
            });
        }
        Self {
            leaves,
            index,
            by_top,
        }
    }
}

/// 导入期记录器（`import_document` 内使用，完成后并入 `RichDoc`）。
#[derive(Default)]
pub(crate) struct SourceMapBuilder {
    leaves: Vec<LeafMap>,
    index: HashMap<(BlockId, Option<u32>), usize>,
}

impl SourceMapBuilder {
    fn entry_mut(&mut self, block: BlockId, cell: Option<u32>) -> &mut LeafMap {
        if let Some(&slot) = self.index.get(&(block, cell)) {
            return &mut self.leaves[slot];
        }
        let slot = self.leaves.len();
        self.leaves.push(LeafMap {
            top: block,
            block,
            cell,
            source: 0..0,
            segments: Vec::new(),
        });
        self.index.insert((block, cell), slot);
        &mut self.leaves[slot]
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
            // 反斜杠转义优先于直接匹配：显示字符 `\` 对应 `\\` 时不能只吃掉一个字节。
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
            if raw[ri..].starts_with(ch) {
                // 连续直接匹配逐字符合并；跨映射断点时按端点范围（不等长）记段。
                let mut len = ch_len;
                while vi + len < value.len() {
                    let Some(next) = value[vi + len..].chars().next() else {
                        break;
                    };
                    let next_len = next.len_utf8();
                    // 反斜杠一律留给转义分支单独成段（避免把 `\\` 吞进前一段的直接匹配）。
                    if next != '\\'
                        && raw[ri + len..].starts_with(next)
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

    /// 记录行内代码/代码块等「源码带围栏、显示只取内容」的映射：在 `raw[search_from..]`
    /// 中定位 `value`（代码块跳过首行围栏，避免与语言名命中混淆）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_embedded(
        &mut self,
        block: BlockId,
        cell: Option<u32>,
        display_base: usize,
        search_from: usize,
        raw: &str,
        value: &str,
        source_of: &dyn Fn(usize) -> usize,
    ) {
        if value.is_empty() {
            return;
        }
        if let Some(offset) = raw
            .get(search_from..)
            .and_then(|rest| rest.find(value))
            .map(|offset| offset + search_from)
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
        // 一次遍历建 块 id → (顶层块 id, 顶层源范围) 索引（原逐叶扫描为 O(N²)）。
        fn register(
            block: &Block,
            top: (BlockId, Range<usize>),
            out: &mut HashMap<BlockId, (BlockId, Range<usize>)>,
        ) {
            out.insert(block.id, top.clone());
            for child in &block.children {
                register(child, top.clone(), out);
            }
        }
        let mut owners: HashMap<BlockId, (BlockId, Range<usize>)> =
            HashMap::with_capacity(blocks.len());
        for top in blocks {
            let range = top.source.clone();
            register(top, (top.id, range), &mut owners);
        }
        for leaf in &mut self.leaves {
            let Some((top, range)) = owners.get(&leaf.block) else {
                continue;
            };
            leaf.top = *top;
            let starts = leaf.segments.first().map(|s| s.source.start as usize);
            let ends = leaf.segments.last().map(|s| s.source.end as usize);
            leaf.source = match (starts, ends) {
                (Some(start), Some(end)) => start.min(end)..start.max(end),
                _ => range.clone(),
            };
            leaf.segments
                .sort_by_key(|seg| (seg.display.start, seg.display.end));
        }
        self.leaves
            .retain(|leaf| leaf.block != 0 && owners.contains_key(&leaf.block));
        SourceMap::from_leaves(self.leaves)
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

mod query;
mod remap;
mod splice;
pub(crate) use remap::refresh;
pub(crate) use splice::{complete_empty_leaves, remap_ids, splice_incremental};
