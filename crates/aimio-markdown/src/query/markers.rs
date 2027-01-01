//! 源码标记显隐的纯计算（Phase-29 M2）：光标接触元素 → 整篇源字节区间。
//!
//! 布局层只消费源区间（`MarkerTransient.reveal_ranges` / `SourceDisplay.marker_pins`），
//! 不认 `DocPos`，也不在编辑页另算一套标记宽度。

use std::ops::Range;

use crate::document::{Block, BlockId, BlockKind, DocPos, Marks, PlacePath, RichDoc};

/// 光标接触元素的整篇源字节区间（供 `MarkerTransient.reveal_ranges`）。
///
/// 返回元素正文/块前缀的源范围：布局层把元素自身源范围与这些区间相交/相接判定标记可见。
pub fn marker_reveal_ranges(doc: &RichDoc, caret: &DocPos) -> Vec<Range<usize>> {
    let Some(top) = doc.find_block(caret.block) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(prefix) = block_prefix_reveal(doc, top, caret) {
        out.push(prefix);
    }
    inline_reveal_ranges(doc, caret, &mut out);
    out
}

fn line_start(source: &str, at: usize) -> usize {
    let at = at.min(source.len());
    source[..at].rfind('\n').map_or(0, |index| index + 1)
}

fn child_path(indices: &[u32], leaf: PlacePath) -> PlacePath {
    indices
        .iter()
        .rev()
        .fold(leaf, |path, &index| PlacePath::child(index, path))
}

/// 块内首个可编辑叶位置（与 `document::first_pos_in_block` 同口径）。
fn first_pos(block: &Block, top: BlockId, indices: &mut Vec<u32>) -> Option<DocPos> {
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::CodeBlock { .. } => {
            Some(DocPos {
                block: top,
                path: child_path(indices, PlacePath::Text),
                offset: 0,
            })
        }
        BlockKind::Table { header, .. } if !header.is_empty() => Some(DocPos {
            block: top,
            path: child_path(indices, PlacePath::Cell(0)),
            offset: 0,
        }),
        _ => {
            for (index, child) in block.children.iter().enumerate() {
                indices.push(index as u32);
                if let Some(pos) = first_pos(child, top, indices) {
                    return Some(pos);
                }
                indices.pop();
            }
            None
        }
    }
}

fn code_fence_range(doc: &RichDoc, top: &Block) -> Option<Range<usize>> {
    let start = top.source.start;
    let rest = doc.source.get(start..)?;
    let end = rest
        .find('\n')
        .map_or(doc.source.len(), |offset| start + offset);
    (end > start && end <= doc.source.len()).then_some(start..end)
}

fn prefix_from(doc: &RichDoc, container: &Block, caret: &DocPos) -> Option<Range<usize>> {
    if container.source.is_empty() {
        return None;
    }
    let end = doc.source_map().to_source(doc, caret);
    let start = line_start(&doc.source, container.source.start);
    (end > start && end <= doc.source.len()).then_some(start..end)
}

/// 块级前缀标记（标题 `# `、引用 `>`、列表标记/任务框、代码围栏首行）的 reveal 区间。
fn block_prefix_reveal(doc: &RichDoc, top: &Block, caret: &DocPos) -> Option<Range<usize>> {
    if caret.offset != 0 {
        return None;
    }
    match &top.kind {
        BlockKind::CodeBlock { .. } if caret.path == PlacePath::Text => code_fence_range(doc, top),
        BlockKind::Heading { .. } if caret.path == PlacePath::Text => prefix_from(doc, top, caret),
        BlockKind::Blockquote { .. } => {
            let first = first_pos(top, top.id, &mut Vec::new())?;
            (caret.path == first.path)
                .then(|| prefix_from(doc, top, caret))
                .flatten()
        }
        BlockKind::List { .. } => {
            let PlacePath::Child(index, _) = &caret.path else {
                return None;
            };
            let item = top.children.get(*index as usize)?;
            let mut indices = vec![*index];
            let first = first_pos(item, top.id, &mut indices)?;
            (caret.path == first.path)
                .then(|| prefix_from(doc, item, caret))
                .flatten()
        }
        _ => None,
    }
}

const STYLE_PREDICATES: [fn(&Marks) -> bool; 6] = [
    |marks| marks.bold,
    |marks| marks.italic,
    |marks| marks.delete,
    |marks| marks.highlight,
    |marks| marks.code,
    |marks| marks.sub || marks.sup,
];

fn inline_reveal_ranges(doc: &RichDoc, caret: &DocPos, out: &mut Vec<Range<usize>>) {
    let Some(text) = doc.text_at(caret) else {
        return;
    };
    let offset = caret.offset;
    let map = doc.source_map();
    let source_range = |lo: usize, hi: usize| -> Option<Range<usize>> {
        let range = map.to_source_range(doc, caret, lo..hi);
        (range.end > range.start).then_some(range)
    };
    let runs = text.runs.as_slice();
    for predicate in STYLE_PREDICATES {
        let mut index = 0usize;
        while index < runs.len() {
            if !predicate(&runs[index].marks) {
                index += 1;
                continue;
            }
            let mut lo = usize::MAX;
            let mut hi = 0usize;
            while index < runs.len() && predicate(&runs[index].marks) {
                lo = lo.min(runs[index].range.start);
                hi = hi.max(runs[index].range.end);
                index += 1;
            }
            if lo != usize::MAX
                && lo <= offset
                && offset <= hi
                && let Some(range) = source_range(lo, hi)
            {
                out.push(range);
            }
        }
    }
    // 笔记方言（WikiLink / 图片嵌入 / 行内标签，Phase-30）：光标接触时暴露整段源语法。
    for range in crate::semantic::inline_dialect::marker_ranges(&text.text) {
        if range.start <= offset
            && offset <= range.end
            && let Some(range) = source_range(range.start, range.end)
        {
            out.push(range);
        }
    }
    let mut index = 0usize;
    while index < runs.len() {
        let Some(target) = runs[index].marks.link.as_ref() else {
            index += 1;
            continue;
        };
        let mut lo = usize::MAX;
        let mut hi = 0usize;
        while index < runs.len() && runs[index].marks.link.as_ref() == Some(target) {
            lo = lo.min(runs[index].range.start);
            hi = hi.max(runs[index].range.end);
            index += 1;
        }
        if lo != usize::MAX
            && lo <= offset
            && offset <= hi
            && let Some(range) = source_range(lo, hi)
        {
            out.push(range);
        }
    }
}
