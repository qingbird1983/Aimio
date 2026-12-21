//! L4 编辑光标查询（零 UI）：基础文本类与公式/图表源码框的可编辑判定、点击定位与
//! 左右/上下/行首尾导航。只消费 `RichDoc` 与基座 `LaidDoc` 几何，不产生第二套排版；
//! 代码块/表格/callout/图片/HTML/frontmatter 等属性块第一轮只读（编辑态后期重设计）。

use crate::document::{Block, BlockKind, DocPos, DocSelection, PlacePath, RichDoc};
use crate::ports::TextEngine;
use crate::scene::{Point, Rect};
use crate::typeset::inline::InlineLine;
use crate::typeset::inline_query as iq;
use crate::typeset::text::TextEngineExt;
use crate::typeset::types::{LaidBlock, LaidDoc, ModelMap};

use super::caret_rect;

/// 顺 `PlacePath` 下降到的自身块（表格单元格停在表格块）。
pub fn resolve_block<'a>(doc: &'a RichDoc, pos: &DocPos) -> Option<&'a Block> {
    let top = doc.top_index(pos.block)?;
    let mut block = doc.blocks.get(top)?;
    let mut path = &pos.path;
    loop {
        match path {
            PlacePath::Text | PlacePath::Cell(_) => return Some(block),
            PlacePath::Child(index, rest) => {
                block = block.children.get(*index as usize)?;
                path = rest;
            }
        }
    }
}

/// 该模型位置是否属于第一轮可编辑范围：基础文本（段落/标题/列表项/普通引用文本）与
/// 公式/Mermaid 源码框；callout、代码块、表格、图片、HTML、frontmatter、脚注均只读。
pub fn editable_pos(doc: &RichDoc, pos: &DocPos) -> bool {
    if doc.blocks.is_empty() {
        return pos.block == 0 && pos.path == PlacePath::Text;
    }
    let Some(top) = doc.top_index(pos.block) else {
        return false;
    };
    let Some(top_block) = doc.blocks.get(top) else {
        return false;
    };
    let mut block = top_block;
    let mut callout = matches!(block.kind, BlockKind::Blockquote { callout: Some(_) });
    let mut path = &pos.path;
    loop {
        match path {
            PlacePath::Text => {
                if callout {
                    return false;
                }
                return match &block.kind {
                    BlockKind::Paragraph | BlockKind::Heading { .. } => true,
                    BlockKind::MathBlock { .. } => true,
                    BlockKind::CodeBlock { lang } => lang
                        .as_deref()
                        .is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid")),
                    _ => false,
                };
            }
            PlacePath::Cell(_) => return false,
            PlacePath::Child(index, rest) => {
                let Some(next) = block.children.get(*index as usize) else {
                    return false;
                };
                block = next;
                if matches!(block.kind, BlockKind::Blockquote { callout: Some(_) }) {
                    callout = true;
                }
                path = rest;
            }
        }
    }
}

fn block_is_editable_area(block: &Block) -> bool {
    match &block.kind {
        BlockKind::Paragraph | BlockKind::Heading { .. } | BlockKind::MathBlock { .. } => {
            block.children.is_empty()
        }
        BlockKind::List { .. }
        | BlockKind::ListItem { .. }
        | BlockKind::Blockquote { callout: None } => {
            block.children.iter().all(block_is_editable_area)
        }
        BlockKind::CodeBlock { lang } => {
            block.children.is_empty()
                && lang
                    .as_deref()
                    .is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid"))
        }
        _ => false,
    }
}

/// 选区（含空选区光标）是否完全落在第一轮可编辑区域（公式/图表源码框或基础文本）；
/// 跨只读块（代码/表格/callout/图片/HTML/frontmatter/脚注）拒绝编辑操作。
pub fn editable_selection(doc: &RichDoc, selection: &DocSelection) -> bool {
    if doc.blocks.is_empty() {
        return selection.anchor == DocPos::start() && selection.caret == DocPos::start();
    }
    let (start, end) = doc.ordered_selection(selection);
    if !editable_pos(doc, &start) || !editable_pos(doc, &end) {
        return false;
    }
    let (Some(start_top), Some(end_top)) = (doc.top_index(start.block), doc.top_index(end.block))
    else {
        return false;
    };
    if start_top > end_top {
        return false;
    }
    doc.blocks[start_top..=end_top]
        .iter()
        .all(block_is_editable_area)
}

fn locate_display(doc: &LaidDoc, pos: &DocPos) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.block)?;
    let block = &doc.blocks[index];
    let offset = iq::offset_for_model(&block.spans, pos)?;
    Some((index, offset))
}

fn model_forward(block: &LaidBlock, at: usize) -> Option<DocPos> {
    for span in &block.spans {
        if span.range.end <= at {
            continue;
        }
        match &span.model {
            ModelMap::Consecutive(start) => {
                let len = span.range.end - span.range.start;
                let delta = at.saturating_sub(span.range.start).min(len);
                return Some(DocPos {
                    block: start.block,
                    path: start.path.clone(),
                    offset: start.offset + delta,
                });
            }
            ModelMap::Anchor(anchor) => return Some(anchor.clone()),
            ModelMap::Synthetic => continue,
        }
    }
    None
}

fn model_backward(block: &LaidBlock, at: usize) -> Option<DocPos> {
    for span in block.spans.iter().rev() {
        if span.range.start >= at {
            continue;
        }
        match &span.model {
            ModelMap::Consecutive(start) => {
                let len = span.range.end - span.range.start;
                let delta = at.saturating_sub(span.range.start).min(len);
                return Some(DocPos {
                    block: start.block,
                    path: start.path.clone(),
                    offset: start.offset + delta,
                });
            }
            ModelMap::Anchor(anchor) => return Some(anchor.clone()),
            ModelMap::Synthetic => continue,
        }
    }
    None
}

fn in_line(block: &LaidBlock, line_range: &std::ops::Range<usize>, pos: &DocPos) -> bool {
    iq::offset_for_model(&block.spans, pos)
        .is_some_and(|display| display >= line_range.start && display <= line_range.end)
}

fn first_editable_in_block(block: &LaidBlock, rich: &RichDoc) -> Option<DocPos> {
    for span in &block.spans {
        match &span.model {
            ModelMap::Consecutive(start) => {
                let pos = DocPos {
                    block: start.block,
                    path: start.path.clone(),
                    offset: start.offset,
                };
                if editable_pos(rich, &pos) {
                    return Some(pos);
                }
            }
            ModelMap::Anchor(anchor) if editable_pos(rich, anchor) => {
                return Some(anchor.clone());
            }
            _ => {}
        }
    }
    None
}

fn last_editable_in_block(block: &LaidBlock, rich: &RichDoc) -> Option<DocPos> {
    for span in block.spans.iter().rev() {
        match &span.model {
            ModelMap::Consecutive(start) => {
                let pos = DocPos {
                    block: start.block,
                    path: start.path.clone(),
                    offset: start.offset + (span.range.end - span.range.start),
                };
                if editable_pos(rich, &pos) {
                    return Some(pos);
                }
            }
            ModelMap::Anchor(anchor) if editable_pos(rich, anchor) => {
                return Some(anchor.clone());
            }
            _ => {}
        }
    }
    None
}

/// 文档首个可编辑位置（空文档/光标未初始化时的规范化落点）。
pub fn initial_pos(doc: &LaidDoc, rich: &RichDoc) -> Option<DocPos> {
    if rich.blocks.is_empty() {
        return Some(DocPos::start());
    }
    doc.blocks
        .iter()
        .find_map(|block| first_editable_in_block(block, rich))
}

/// 内容坐标点命中可编辑位置；点在只读块或空白处返回 `None`（保持原光标）。
pub fn hit_editable_pos(
    doc: &LaidDoc,
    rich: &RichDoc,
    engine: &dyn TextEngine,
    point: Point,
) -> Option<DocPos> {
    let hit = super::hit_test(doc, engine, point)?;
    let model = hit.model?;
    editable_pos(rich, &model).then_some(model)
}

fn next_char_boundary(text: &str, at: usize) -> Option<usize> {
    if at >= text.len() {
        return None;
    }
    text[at..].chars().next().map(|ch| at + ch.len_utf8())
}

fn prev_char_boundary(text: &str, at: usize) -> Option<usize> {
    if at == 0 {
        return None;
    }
    text[..at.min(text.len())]
        .chars()
        .next_back()
        .map(|ch| at - ch.len_utf8())
}

/// 左右移动：步进一个展示字符；只读块/叶自动跳过，跨顶层块到相邻可编辑位置。
pub fn move_horizontal(doc: &LaidDoc, rich: &RichDoc, pos: &DocPos, right: bool) -> Option<DocPos> {
    let Some((index, offset)) = locate_display(doc, pos) else {
        return if right { initial_pos(doc, rich) } else { None };
    };
    let block = &doc.blocks[index];
    if right {
        let mut at = offset;
        while let Some(next) = next_char_boundary(&block.text, at) {
            at = next;
            if let Some(target) = model_forward(block, at)
                && editable_pos(rich, &target)
            {
                return Some(target);
            }
        }
        for block in &doc.blocks[index + 1..] {
            if let Some(target) = first_editable_in_block(block, rich) {
                return Some(target);
            }
        }
    } else {
        let mut at = offset;
        while let Some(prev) = prev_char_boundary(&block.text, at) {
            at = prev;
            if let Some(target) = model_backward(block, at)
                && editable_pos(rich, &target)
            {
                return Some(target);
            }
        }
        for block in doc.blocks[..index].iter().rev() {
            if let Some(target) = last_editable_in_block(block, rich) {
                return Some(target);
            }
        }
    }
    None
}

fn line_at_offset(block: &LaidBlock, offset: usize) -> Option<usize> {
    block
        .lines
        .iter()
        .position(|line| offset <= line.range.end)
        .or_else(|| block.lines.len().checked_sub(1))
}

/// Home/End：当前视觉行内首个/末个可编辑模型位置。
pub fn move_line_edge(doc: &LaidDoc, rich: &RichDoc, pos: &DocPos, end: bool) -> Option<DocPos> {
    let (index, offset) = locate_display(doc, pos)?;
    let block = &doc.blocks[index];
    let line_index = line_at_offset(block, offset)?;
    let line = block.lines.get(line_index)?;
    if end {
        let mut at = line.range.end;
        loop {
            if let Some(target) = model_backward(block, at)
                && in_line(block, &line.range, &target)
                && editable_pos(rich, &target)
            {
                return Some(target);
            }
            if at <= line.range.start {
                break;
            }
            at = prev_char_boundary(&block.text, at)?;
        }
    } else {
        let mut at = line.range.start;
        loop {
            if let Some(target) = model_forward(block, at)
                && in_line(block, &line.range, &target)
                && editable_pos(rich, &target)
            {
                return Some(target);
            }
            let Some(next) = next_char_boundary(&block.text, at) else {
                break;
            };
            if next > line.range.end {
                break;
            }
            at = next;
        }
    }
    None
}

fn candidate_at_x(
    block: &LaidBlock,
    line_range: &std::ops::Range<usize>,
    x: f32,
    engine: &dyn TextEngine,
    rich: &RichDoc,
) -> Option<DocPos> {
    let inline_line = InlineLine {
        range: line_range.clone(),
        x: 0.0,
        top: 0.0,
    };
    let display = iq::hit_line(engine, &block.text, &block.spans, &inline_line, x);
    let forward = model_forward(block, display);
    let backward = model_backward(block, display);
    let line_end = model_backward(block, line_range.end);
    let line_start = model_forward(block, line_range.start);
    [forward, backward, line_end, line_start]
        .into_iter()
        .flatten()
        .find(|pos| in_line(block, line_range, pos) && editable_pos(rich, pos))
}

/// 上下移动：按视觉行（跨块）寻找相邻行组并在保持 `preferred_x` 的列命中最近的
/// 可编辑位置；只读块/无文本行跳过。返回目标位置与新的 preferred_x。
pub fn move_vertical(
    doc: &LaidDoc,
    rich: &RichDoc,
    engine: &dyn TextEngine,
    pos: &DocPos,
    down: bool,
    preferred_x: Option<f32>,
) -> Option<(DocPos, f32)> {
    let (index, offset) = locate_display(doc, pos)?;
    let block = &doc.blocks[index];
    let line_index = line_at_offset(block, offset)?;
    let line = block.lines.get(line_index)?;
    let top = doc.tops.get(index).copied()?;
    let current_top = top + line.top;
    let current_x = caret_rect(doc, engine, pos)?.x;
    let x = preferred_x.unwrap_or(current_x);

    struct Candidate<'a> {
        block: &'a LaidBlock,
        line: &'a crate::typeset::types::LaidLine,
        abs_top: f32,
        left: f32,
        right: f32,
    }
    let measure = |font, s: &str| engine.width(font, s);
    let mut rows: Vec<Candidate<'_>> = Vec::new();
    for (bi, block) in doc.blocks.iter().enumerate() {
        let Some(btop) = doc.tops.get(bi).copied() else {
            continue;
        };
        for line in &block.lines {
            let width = crate::typeset::inline::measure_range(
                &measure,
                &block.spans,
                &block.text,
                line.range.clone(),
            );
            rows.push(Candidate {
                block,
                line,
                abs_top: btop + line.top,
                left: line.left,
                right: line.left + width,
            });
        }
    }
    rows.sort_by(|a, b| a.abs_top.total_cmp(&b.abs_top));
    let mut search_top = current_top;
    loop {
        let next_top = if down {
            rows.iter()
                .map(|row| row.abs_top)
                .filter(|top| *top > search_top + 0.5)
                .fold(f32::INFINITY, f32::min)
        } else {
            rows.iter()
                .map(|row| row.abs_top)
                .filter(|top| *top < search_top - 0.5)
                .fold(f32::NEG_INFINITY, f32::max)
        };
        if !next_top.is_finite() {
            return None;
        }
        search_top = next_top;
        let mut group: Vec<(f32, &Candidate<'_>)> = rows
            .iter()
            .filter(|row| (row.abs_top - next_top).abs() <= 0.5)
            .map(|row| {
                let distance = if x < row.left {
                    row.left - x
                } else if x > row.right {
                    x - row.right
                } else {
                    0.0
                };
                (distance, row)
            })
            .collect();
        group.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, row) in group {
            if let Some(target) =
                candidate_at_x(row.block, &row.line.range, x - row.left, engine, rich)
            {
                return Some((target, x));
            }
        }
    }
}

/// 光标在当前内容坐标中的矩形（供覆盖层/IME 使用；空文档返回 `None`）。
pub fn caret_box(doc: &LaidDoc, engine: &dyn TextEngine, pos: &DocPos) -> Option<Rect> {
    caret_rect(doc, engine, pos)
}

/// 点在只读/空白处时返回 `Ok(None)`，可编辑时返回规范化光标位置。
pub fn normalize_caret(doc: &LaidDoc, rich: &RichDoc, pos: &DocPos) -> DocPos {
    if locate_display(doc, pos).is_some() && editable_pos(rich, pos) {
        pos.clone()
    } else {
        initial_pos(doc, rich).unwrap_or_else(|| pos.clone())
    }
}
