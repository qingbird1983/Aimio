//! L4 编辑光标查询（零 UI）：基础文本类、代码块（含公式/图表源码框）、表格单元格、
//! callout/引用宗与 HTML/frontmatter/Raw 源码框的可编辑判定、点击定位与左右/上下/行首尾
//! 导航。只消费 `RichDoc` 与基座 `LaidDoc` 几何，不产生第二套排版；编辑页内所有源码框
//! （含含图/表格 HTML 块级 raw 与 HTML 独占图 `<img>` 标签）都可编辑，不再按内容锁只读。

use crate::document::{Block, BlockId, BlockKind, DocPos, DocSelection, PlacePath, RichDoc};
use crate::ports::TextEngine;
use crate::scene::Point;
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

/// 该模型位置是否可编辑：基础文本、代码块、表格单元格、callout 子树、frontmatter/HTML/Raw/
/// Definition 源码框、独占图片/公式/图表源码与脚注正文（编辑页全局可编辑）。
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
    let mut path = &pos.path;
    loop {
        match path {
            PlacePath::Text => {
                return matches!(
                    block.kind,
                    BlockKind::Paragraph
                        | BlockKind::Heading { .. }
                        | BlockKind::HtmlBlock { .. }
                        | BlockKind::MathBlock { .. }
                        | BlockKind::CodeBlock { .. }
                        | BlockKind::Frontmatter { .. }
                        | BlockKind::Raw { .. }
                        | BlockKind::Definition { .. }
                        | BlockKind::Image { .. }
                );
            }
            PlacePath::Cell(cell) => {
                return matches!(block.kind, BlockKind::Table { .. })
                    && crate::document::table_cell_ref(block, *cell as usize).is_some();
            }
            PlacePath::Child(index, rest) => {
                let Some(next) = block.children.get(*index as usize) else {
                    return false;
                };
                block = next;
                path = rest;
            }
        }
    }
}

fn block_is_editable_area(block: &Block) -> bool {
    match &block.kind {
        BlockKind::Paragraph
        | BlockKind::Heading { .. }
        | BlockKind::MathBlock { .. }
        | BlockKind::CodeBlock { .. }
        | BlockKind::Table { .. }
        | BlockKind::Frontmatter { .. }
        | BlockKind::Definition { .. }
        | BlockKind::Image { .. }
        | BlockKind::Raw { .. } => block.children.is_empty(),
        BlockKind::HtmlBlock { .. } => block.children.is_empty(),
        BlockKind::List { .. }
        | BlockKind::ListItem { .. }
        | BlockKind::Blockquote { .. }
        | BlockKind::FootnoteDefinition { .. } => block.children.iter().all(block_is_editable_area),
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
    model_forward_from(block, 0, at)
}

/// [`model_forward`] 的游标版：`at` 单调递增的调用方（`move_horizontal` 向右）
/// 从上次进展的 span 索引继续，不逐字符从头线性扫（审计 43·39：5 万字符块
/// 单键数万次 O(spans) 查找降为摊销 O(1)，结果与从头扫完全一致）。
fn model_forward_from(block: &LaidBlock, start: usize, at: usize) -> Option<DocPos> {
    for span in block.spans[start.min(block.spans.len())..].iter() {
        if span.range.end <= at {
            continue;
        }
        match &span.model {
            ModelMap::Consecutive(start) => {
                let len = span.range.end - span.range.start;
                let delta = at.saturating_sub(span.range.start).min(len);
                return Some(iq::consecutive_pos(start, span, delta));
            }
            ModelMap::Anchor(anchor) => return Some(anchor.clone()),
            ModelMap::Synthetic => continue,
        }
    }
    // 块末尾的连续片段（如 HTML 实体展示字符之后）：边界仍映射到 raw 末尾，
    // 避免右移越过实体 end 落到下一块。
    for span in block.spans.iter().rev() {
        if span.range.end != at {
            continue;
        }
        if let ModelMap::Consecutive(start) = &span.model {
            return Some(iq::consecutive_pos(
                start,
                span,
                span.range.end - span.range.start,
            ));
        }
    }
    None
}

fn model_backward(block: &LaidBlock, at: usize) -> Option<DocPos> {
    model_backward_from(block, block.spans.len(), at)
}

/// [`model_backward`] 的游标版：`at` 单调递减时只扫 `spans[..end]`（尾部
/// span 已被调用方的游标排除），结果与全量反扫一致（审计 43·39）。
fn model_backward_from(block: &LaidBlock, end: usize, at: usize) -> Option<DocPos> {
    for span in block.spans[..end.min(block.spans.len())].iter().rev() {
        if span.range.start > at {
            continue;
        }
        match &span.model {
            ModelMap::Consecutive(start) => {
                let len = span.range.end - span.range.start;
                let delta = at.saturating_sub(span.range.start).min(len);
                return Some(iq::consecutive_pos(start, span, delta));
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
                    offset: start.offset + span.raw_len,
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
    // 编辑态 HTML 块：rendered 预览文字不可落光标；仅展开源码卡的 raw 行与 HTML 表格单元格文字行可编辑。
    if matches!(
        rich.find_block(model.block).map(|block| &block.kind),
        Some(BlockKind::HtmlBlock { .. })
    ) && let (Some(block), Some(offset)) = (doc.blocks.get(hit.block), hit.text_offset)
        && !block.lines.iter().any(|line| {
            (line.source_card || line.html_table)
                && offset >= line.range.start
                && offset <= line.range.end
        })
    {
        return None;
    }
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
        // 游标指向第一个 `range.end > at` 的 span，随 at 单调推进。
        let mut cursor = 0usize;
        while let Some(next) = next_char_boundary(&block.text, at) {
            at = next;
            while cursor < block.spans.len() && block.spans[cursor].range.end <= at {
                cursor += 1;
            }
            if let Some(target) = model_forward_from(block, cursor, at)
                && target != *pos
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
        // 反向游标：`spans[cursor..]` 的 `range.start` 全部 `> at`，随 at 递减收缩。
        let mut cursor = block.spans.len();
        while let Some(prev) = prev_char_boundary(&block.text, at) {
            at = prev;
            while cursor > 0 && block.spans[cursor - 1].range.start > at {
                cursor -= 1;
            }
            if let Some(target) = model_backward_from(block, cursor, at)
                && target != *pos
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
    let folded_media = |neighbor: usize| {
        doc.blocks.get(neighbor).and_then(|b| {
            if !b.lines.is_empty() {
                return None;
            }
            let top = doc
                .sources
                .get(neighbor)
                .and_then(|&source| rich.blocks.get(source))?;
            let foldable = matches!(
                top.kind,
                BlockKind::MathBlock { .. } | BlockKind::Image { .. } | BlockKind::CodeBlock { .. }
            );
            if !foldable {
                return None;
            }
            let target = DocPos {
                block: b.id,
                path: PlacePath::Text,
                offset: 0,
            };
            editable_pos(rich, &target).then_some(target)
        })
    };
    // 折叠媒体块（公式 / Mermaid / 独占图片）与折叠代码块没有文本行：跨块边界进入时先停在起点
    // （由 app 自动展开源码框或展开代码块），不跳过它。
    if (down && line_index + 1 == block.lines.len()) || (!down && line_index == 0) {
        let mut neighbor = if down {
            Some(index + 1)
        } else {
            index.checked_sub(1)
        };
        while let Some(bi) = neighbor {
            if doc.blocks.get(bi).is_none_or(|b| !b.lines.is_empty()) {
                break;
            }
            if let Some(target) = folded_media(bi) {
                let current_x = caret_rect(doc, engine, pos).map(|r| r.x).unwrap_or(0.0);
                return Some((target, preferred_x.unwrap_or(current_x)));
            }
            neighbor = if down {
                Some(bi + 1)
            } else {
                bi.checked_sub(1)
            };
        }
    }
    let line = block.lines.get(line_index)?;
    let top = doc.tops.get(index).copied()?;
    let current_top = top + line.top;
    let current_x = caret_rect(doc, engine, pos)?.x;
    let x = preferred_x.unwrap_or(current_x);
    let measure = |font, s: &str| engine.width(font, s);

    // 行 top 沿（块序, 行序）单调递增（正常流，tops 为前缀和）：
    // 从当前行向目标方向顺序推进，只测量途经的下一个 top 组；
    // 审计 27·10：此前每次按键全量收集所有实排行并排序（O(n) 测量 × n log n）。
    let row_span = |bi: usize, li: usize| -> Option<(f32, f32, f32)> {
        let b = doc.blocks.get(bi)?;
        let l = b.lines.get(li)?;
        let btop = doc.tops.get(bi).copied()?;
        let width =
            crate::typeset::inline::measure_range(&measure, &b.spans, &b.text, l.range.clone());
        Some((btop + l.top, l.left, l.left + width))
    };
    // 扁平行游标：next() 沿方向给出下一行的 (块索引, 行索引)。
    struct Rows<'a> {
        doc: &'a LaidDoc,
        bi: usize,
        li: isize,
        down: bool,
    }
    impl Iterator for Rows<'_> {
        type Item = (usize, usize);
        fn next(&mut self) -> Option<(usize, usize)> {
            loop {
                if self.li >= 0 && (self.li as usize) < self.doc.blocks.get(self.bi)?.lines.len() {
                    let out = (self.bi, self.li as usize);
                    self.li += if self.down { 1 } else { -1 };
                    return Some(out);
                }
                // 越过块边界：向下进下一块首行，向上退上一块末行。
                if self.down {
                    self.bi += 1;
                    self.li = 0;
                } else {
                    self.bi = self.bi.checked_sub(1)?;
                    self.li = self.doc.blocks.get(self.bi)?.lines.len() as isize - 1;
                }
                if self.li < 0 {
                    // 上一块没有行（不应出现，防御）
                    continue;
                }
            }
        }
    }
    let mut cursor = Rows {
        doc,
        bi: index,
        li: line_index as isize + if down { 1 } else { -1 },
        down,
    };
    let mut search_top = current_top;
    loop {
        let mut group_top: Option<f32> = None;
        let mut group: Vec<(f32, usize, usize)> = Vec::new();
        for (bi, li) in cursor.by_ref() {
            let Some((abs_top, left, right)) = row_span(bi, li) else {
                continue;
            };
            let crossed = if down {
                abs_top > search_top + 0.5
            } else {
                abs_top < search_top - 0.5
            };
            if !crossed {
                continue;
            }
            match group_top {
                None => group_top = Some(abs_top),
                Some(t) if (abs_top - t).abs() <= 0.5 => {}
                Some(_) => break, // 离开同 top 组
            }
            let distance = if x < left {
                left - x
            } else if x > right {
                x - right
            } else {
                0.0
            };
            group.push((distance, bi, li));
        }
        search_top = group_top?;
        group.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, bi, li) in &group {
            let b = &doc.blocks[bi];
            let l = &b.lines[li];
            if let Some(target) = candidate_at_x(b, &l.range, x - l.left, engine, rich) {
                return Some((target, x));
            }
        }
    }
}

/// 收起源码框后若光标仍在块内：移到块后最近可编辑位置（无则块前）。
pub fn leave_media_block(doc: &LaidDoc, rich: &RichDoc, block: BlockId) -> Option<DocPos> {
    let index = doc.blocks.iter().position(|b| b.id == block)?;
    for b in &doc.blocks[index + 1..] {
        if let Some(target) = first_editable_in_block(b, rich) {
            return Some(target);
        }
    }
    for b in doc.blocks[..index].iter().rev() {
        if let Some(target) = last_editable_in_block(b, rich) {
            return Some(target);
        }
    }
    initial_pos(doc, rich)
}

/// 点在只读/空白处时返回 `Ok(None)`，可编辑时返回规范化光标位置。
pub fn normalize_caret(doc: &LaidDoc, rich: &RichDoc, pos: &DocPos) -> DocPos {
    // 块级公式在编辑态无源码卡行文本（无展示 span），但它是键盘停靠点（Enter/退出浮层用）。
    let math_block = matches!(
        rich.find_block(pos.block).map(|block| &block.kind),
        Some(BlockKind::MathBlock { .. })
    );
    if editable_pos(rich, pos) && (locate_display(doc, pos).is_some() || math_block) {
        pos.clone()
    } else {
        initial_pos(doc, rich).unwrap_or_else(|| pos.clone())
    }
}
