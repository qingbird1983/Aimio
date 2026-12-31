//! L4 查询（零 UI）：命中、字符↔模型/源位置、选区/光标、词/叶范围、锚点/大纲/跳转与命中区。
//!
//! 输入核心 `LaidDoc`/`Scene` 与 `TextEngine`；几何统一用核心 `scene::{Point, Rect}`。
//! 覆盖层只消费这些结果，不自行计算行盒/折行/块高。

use std::ops::Range;

use crate::document::{
    BlockId, BlockKind, DocPos, DocSelection, PlacePath, RichDoc, block_plain_text,
};
use crate::ports::TextEngine;
use crate::scene::{HitPayload, HitRegion, Point, Rect, Scene};
use crate::typeset::inline::{self, InlineLine};
use crate::typeset::inline_query;
use crate::typeset::text::TextEngineExt;
use crate::typeset::types::{Item, LaidDoc, LaidLine, MediaKind};

pub use crate::typeset::types::Hit;

pub mod caret;
mod media_hover;
pub use media_hover::media_hover_at;
mod source;
pub use source::*;
mod page;
pub use page::*;
fn as_inline_line(line: &LaidLine) -> InlineLine {
    InlineLine {
        range: line.range.clone(),
        x: 0.0,
        top: 0.0,
    }
}

/// 命中探测：内容坐标点 →（块、块内文字偏移、模型位置）。
pub fn hit_test(doc: &LaidDoc, engine: &dyn TextEngine, point: Point) -> Option<Hit> {
    // 预览基准下空段落/空单元格块高为 0，但编辑覆盖层仍需凭锚点行命中：
    // 先按真实块高命中正文块；落空时再把带锚点行的零高块按行高作为命中区。
    let mut found: Option<usize> = doc.blocks.iter().enumerate().find_map(|(index, block)| {
        let top = *doc.tops.get(index)?;
        (point.y >= top && point.y <= top + block.height).then_some(index)
    });
    if found.is_none() {
        found = doc.blocks.iter().enumerate().find_map(|(index, block)| {
            if block.height > 0.001 || block.lines.is_empty() {
                return None;
            }
            let top = *doc.tops.get(index)?;
            let bottom = block
                .lines
                .iter()
                .map(|line| top + line.top + line.line_h)
                .fold(top, f32::max);
            (point.y >= top && point.y <= bottom + 0.5).then_some(index)
        });
    }
    let index = found?;
    let block = &doc.blocks[index];
    if block.lines.is_empty() {
        return Some(Hit {
            block: index,
            text_offset: None,
            model: None,
        });
    }
    let block_y = point.y - doc.tops[index];
    let measure = |font, s: &str| engine.width(font, s);
    let line_x_distance = |line: &LaidLine| -> f32 {
        let right = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.clone());
        if point.x >= line.left && point.x <= right {
            0.0
        } else {
            (line.left - point.x).abs().min((point.x - right).abs())
        }
    };
    let candidates: Vec<&LaidLine> = block
        .lines
        .iter()
        .filter(|line| block_y >= line.top - 0.5 && block_y <= line.top + line.line_h + 0.5)
        .collect();
    let line = if candidates.is_empty() {
        block.lines.iter().min_by(|a, b| {
            let da = (block_y - (a.top + a.line_h * 0.5)).abs();
            let db = (block_y - (b.top + b.line_h * 0.5)).abs();
            da.total_cmp(&db)
        })?
    } else {
        candidates
            .into_iter()
            .min_by(|a, b| line_x_distance(a).total_cmp(&line_x_distance(b)))?
    };
    let local_x = (point.x - line.left).max(0.0);
    let offset = match block.text.get(line.range.clone()) {
        Some(slice) if !slice.is_empty() => inline_query::hit_line(
            engine,
            &block.text,
            &block.spans,
            &as_inline_line(line),
            local_x,
        ),
        _ => line.range.start,
    };
    let model = inline_query::model_at(&block.spans, block.text.len(), offset);
    Some(Hit {
        block: index,
        text_offset: Some(offset),
        model,
    })
}

/// 模型位置 → 内容坐标中的光标矩形（宽 2，高为该行行高）。
pub fn caret_rect(doc: &LaidDoc, engine: &dyn TextEngine, pos: &DocPos) -> Option<Rect> {
    let (index, offset) = locate(doc, pos)?;
    let block = doc.blocks.get(index)?;
    let top = *doc.tops.get(index)?;
    let measure = |font, s: &str| engine.width(font, s);
    let line = block
        .lines
        .iter()
        .find(|line| offset <= line.range.end)
        .or_else(|| block.lines.last())?;
    let clamped = offset.clamp(line.range.start, line.range.end);
    let x = line.left
        + inline::measure_range(
            &measure,
            &block.spans,
            &block.text,
            line.range.start..clamped,
        );
    Some(Rect::new(x, top + line.top, 2.0, line.line_h))
}

/// 光标落点处的文字字号（取落点所在行内 span 的 `font.size`，供覆盖层按标题/正文/代码等
/// 不同字号调整光标竖条高度；空行回退该行/块相关 span，没有 span 时返回 None）。
pub fn caret_font_size(doc: &LaidDoc, pos: &DocPos) -> Option<f32> {
    let (index, offset) = locate(doc, pos)?;
    let block = doc.blocks.get(index)?;
    let line = block
        .lines
        .iter()
        .find(|line| offset <= line.range.end)
        .or_else(|| block.lines.last())?;
    let clamped = offset.clamp(line.range.start, line.range.end);
    let probe = if clamped < line.range.end {
        clamped
    } else if clamped > line.range.start {
        clamped - 1
    } else {
        clamped
    };
    let covering = block
        .spans
        .iter()
        .rev()
        .find(|span| span.range.start <= probe && probe < span.range.end);
    covering
        .or_else(|| {
            block
                .spans
                .iter()
                .find(|span| span.range.start < line.range.end && span.range.end > line.range.start)
        })
        .or_else(|| block.spans.last())
        .map(|span| span.font.size)
}

/// 选区 → 内容坐标中的矩形列表（按行；可跨块）。
pub fn selection_rects(
    doc: &LaidDoc,
    engine: &dyn TextEngine,
    selection: &DocSelection,
) -> Vec<Rect> {
    let (Some(a), Some(a_before)) = (
        locate(doc, &selection.anchor),
        locate_before(doc, &selection.anchor),
    ) else {
        return Vec::new();
    };
    let (Some(b), Some(b_before)) = (
        locate(doc, &selection.caret),
        locate_before(doc, &selection.caret),
    ) else {
        return Vec::new();
    };
    // 起点越过开标记、终点不越过闭标记（显示 Markdown 标记时选区只覆盖正文）。
    let (start, end) = if a <= b { (a, b_before) } else { (b, a_before) };
    let mut rects = Vec::new();
    for index in start.0..=end.0.min(doc.blocks.len().saturating_sub(1)) {
        let Some(block) = doc.blocks.get(index) else {
            continue;
        };
        let from = if index == start.0 { start.1 } else { 0 };
        let to = if index == end.0 {
            end.1
        } else {
            block.text.len()
        };
        if to < from {
            continue;
        }
        rects.extend(lines_between(doc, engine, index, from, to, None));
    }
    rects
}

fn locate(doc: &LaidDoc, pos: &DocPos) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.block)?;
    let block = &doc.blocks[index];
    let offset = inline_query::offset_for_model(&block.spans, pos)?;
    Some((index, offset))
}

fn locate_before(doc: &LaidDoc, pos: &DocPos) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.block)?;
    let block = &doc.blocks[index];
    let offset = inline_query::offset_for_model_before(&block.spans, pos)?;
    Some((index, offset))
}

fn lines_between(
    doc: &LaidDoc,
    engine: &dyn TextEngine,
    index: usize,
    from: usize,
    to: usize,
    viewport: Option<(f32, f32)>,
) -> Vec<Rect> {
    let Some(block) = doc.blocks.get(index) else {
        return Vec::new();
    };
    let Some(top) = doc.tops.get(index).copied() else {
        return Vec::new();
    };
    let measure = |font, s: &str| engine.width(font, s);
    let mut rects = Vec::new();
    for line in &block.lines {
        let line_top = top + line.top;
        if let Some((v0, v1)) = viewport {
            // 行盒与视口不相交：跳过测量（审计 27·4）
            if line_top + line.line_h < v0 || line_top > v1 {
                continue;
            }
        }
        let lo = from.max(line.range.start).min(line.range.end);
        let hi = to.min(line.range.end).max(line.range.start);
        if lo >= hi {
            continue;
        }
        let x1 = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.start..lo);
        let x2 = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.start..hi);
        rects.push(Rect::new(x1, line_top, (x2 - x1).max(1.0), line.line_h));
    }
    rects
}

/// 块内可选中文字（测试与复制口径）。
pub fn block_text(doc: &LaidDoc, index: usize) -> Option<&str> {
    doc.blocks.get(index).map(|block| block.text.as_str())
}

fn locate_text(doc: &LaidDoc, pos: (BlockId, usize)) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.0)?;
    let block = &doc.blocks[index];
    let mut offset = pos.1.min(block.text.len());
    while offset > 0 && !block.text.is_char_boundary(offset) {
        offset -= 1;
    }
    Some((index, offset))
}

/// 阅读选区坐标（顶层块 id + 布局文本偏移）→ 整篇源字节。
pub fn reading_pos_to_source(
    rich: &RichDoc,
    laid: &LaidDoc,
    pos: (BlockId, usize),
) -> Option<usize> {
    let (index, offset) = locate_text(laid, pos)?;
    let block = laid.blocks.get(index)?;
    let model = inline_query::model_at(&block.spans, block.text.len(), offset)?;
    Some(rich.source_map().to_source(rich, &model))
}

/// 整篇源字节 → 阅读选区坐标（顶层块 id + 布局文本偏移）。
pub fn source_to_reading_pos(
    rich: &RichDoc,
    laid: &LaidDoc,
    byte: usize,
) -> Option<(BlockId, usize)> {
    let model = rich.source_map().from_source(rich, byte);
    let index = laid.blocks.iter().position(|b| b.id == model.block)?;
    let block = laid.blocks.get(index)?;
    let offset = inline_query::offset_for_model(&block.spans, &model)?;
    Some((block.id, offset))
}

fn ordered_span(a: (usize, usize), b: (usize, usize)) -> ((usize, usize), (usize, usize)) {
    if a <= b { (a, b) } else { (b, a) }
}

/// 阅读选择（块 ID + 块内文字字节偏移）→ 内容坐标选区矩形（按行；可跨块）。
///
/// `viewport` 为内容坐标纵窗 `(top, bottom)`：审计 27·4 视口过滤下推，
/// 视口外的块/行直接跳过，不做逐行测量（全选大文档不再每帧全量计算）。
pub fn text_selection_rects(
    doc: &LaidDoc,
    engine: &dyn TextEngine,
    anchor: (BlockId, usize),
    caret: (BlockId, usize),
    viewport: Option<(f32, f32)>,
) -> Vec<Rect> {
    let Some(a) = locate_text(doc, anchor) else {
        return Vec::new();
    };
    let Some(b) = locate_text(doc, caret) else {
        return Vec::new();
    };
    let (start, end) = ordered_span(a, b);
    let mut rects = Vec::new();
    for index in start.0..=end.0.min(doc.blocks.len().saturating_sub(1)) {
        let Some(block) = doc.blocks.get(index) else {
            continue;
        };
        let top = doc.tops.get(index).copied().unwrap_or(0.0);
        if let Some((v0, v1)) = viewport {
            // 块整体在视口外：整块跳过（含测量）
            if top + block.height < v0 || top > v1 {
                continue;
            }
        }
        let from = if index == start.0 { start.1 } else { 0 };
        let to = if index == end.0 {
            end.1
        } else {
            block.text.len()
        };
        if to < from {
            continue;
        }
        rects.extend(lines_between(doc, engine, index, from, to, viewport));
    }
    rects
}

/// 离屏估算占位块的模型纯文本回退（窗口化排版：占位块 `LaidBlock.text` 为空）。
fn estimated_block_text(doc: &LaidDoc, rich: &RichDoc, index: usize) -> Option<String> {
    if !doc.estimated.get(index).copied().unwrap_or(false) {
        return None;
    }
    let source = *doc.sources.get(index)?;
    rich.blocks.get(source).map(block_plain_text)
}

fn locate_text_rich(
    doc: &LaidDoc,
    rich: &RichDoc,
    pos: (BlockId, usize),
) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.0)?;
    let fallback = estimated_block_text(doc, rich, index);
    let text = fallback.as_deref().unwrap_or_else(|| {
        doc.blocks
            .get(index)
            .map_or("", |block| block.text.as_str())
    });
    let mut offset = pos.1.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    Some((index, offset))
}

/// 阅读选择（块 ID + 块内文字字节偏移）→ 纯文本（跨块以换行衔接）。
///
/// 窗口化排版下离屏块被回收为估算占位（`text` 为空）：对占位块回退到 `RichDoc`
/// 模型派生的纯文本，避免全选/滚动后选区复制静默丢块或变空（审计 45·3）。
pub fn selection_text(
    doc: &LaidDoc,
    rich: &RichDoc,
    anchor: (BlockId, usize),
    caret: (BlockId, usize),
) -> String {
    let Some(a) = locate_text_rich(doc, rich, anchor) else {
        return String::new();
    };
    let Some(b) = locate_text_rich(doc, rich, caret) else {
        return String::new();
    };
    let (start, end) = ordered_span(a, b);
    let mut out = String::new();
    for index in start.0..=end.0.min(doc.blocks.len().saturating_sub(1)) {
        let Some(block) = doc.blocks.get(index) else {
            continue;
        };
        let fallback = estimated_block_text(doc, rich, index);
        let text = fallback.as_deref().unwrap_or(block.text.as_str());
        let from = if index == start.0 { start.1 } else { 0 };
        let to = if index == end.0 { end.1 } else { text.len() };
        let mut from = from.min(text.len());
        let mut to = to.min(text.len());
        while from > 0 && !text.is_char_boundary(from) {
            from -= 1;
        }
        while to > 0 && !text.is_char_boundary(to) {
            to -= 1;
        }
        if to < from {
            continue;
        }
        if !out.is_empty() && index > start.0 {
            out.push('\n');
        }
        out.push_str(&text[from..to]);
    }
    out
}

/// 内容坐标点命中的块级公式（编辑态媒体槽）：返回公式块自身 id（含嵌套子块）。
pub fn block_math_at(doc: &LaidDoc, rich: &RichDoc, point: Point) -> Option<BlockId> {
    math_block_slot(doc, rich, None, Some(point)).map(|(block, _)| block)
}

/// 块级公式媒体本体的内容坐标矩形（公式浮层锚点）。
pub fn block_math_rect(doc: &LaidDoc, rich: &RichDoc, block: BlockId) -> Option<Rect> {
    math_block_slot(doc, rich, Some(block), None).map(|(_, rect)| rect)
}

fn math_block_slot(
    doc: &LaidDoc,
    rich: &RichDoc,
    want: Option<BlockId>,
    point: Option<Point>,
) -> Option<(BlockId, Rect)> {
    for (index, laid) in doc.blocks.iter().enumerate() {
        let top = doc.tops.get(index).copied().unwrap_or(0.0);
        for slot in &laid.media {
            if slot.kind != MediaKind::Math {
                continue;
            }
            let rect = Rect::new(
                slot.rect.x,
                top + slot.rect.y,
                slot.rect.width,
                slot.rect.height,
            );
            if point.is_some_and(|p| !rect.contains(p)) {
                continue;
            }
            let path = slot.source_path.clone().unwrap_or(PlacePath::Text);
            let pos = DocPos {
                block: laid.id,
                path,
                offset: 0,
            };
            let Some(block) = caret::resolve_block(rich, &pos) else {
                continue;
            };
            if !matches!(block.kind, BlockKind::MathBlock { .. }) {
                continue;
            }
            if want.is_none_or(|id| id == block.id) {
                return Some((block.id, rect));
            }
        }
    }
    None
}

/// 内容坐标点命中的链接 URL（块内绘制项的矩形 + 块上缘 top 还原到内容坐标）。
pub fn link_at(doc: &LaidDoc, point: Point) -> Option<&str> {
    for (index, block) in doc.blocks.iter().enumerate() {
        let top = *doc.tops.get(index)?;
        for item in &block.items {
            if let Item::Link { rect, url, .. } = item {
                let abs = Rect::new(rect.x, top + rect.y, rect.width, rect.height);
                if abs.contains(point) {
                    return Some(url.as_str());
                }
            }
        }
    }
    None
}

/// 内容坐标点命中的任务勾选框：(块 ID, 当前勾选态)。
pub fn task_at(doc: &LaidDoc, point: Point) -> Option<(BlockId, bool)> {
    for (index, block) in doc.blocks.iter().enumerate() {
        let top = *doc.tops.get(index)?;
        for item in &block.items {
            if let Item::Task {
                rect,
                checked,
                block,
                ..
            } = item
            {
                let abs = Rect::new(rect.x, top + rect.y, rect.width, rect.height);
                if abs.contains(point) {
                    return Some((*block, *checked));
                }
            }
        }
    }
    None
}

/// 覆盖层拖选/双击命中的词范围（块模型叶内按空白/词/符号分类）。
pub fn word_range(text: &str, pos: usize) -> Range<usize> {
    fn class(ch: char) -> u8 {
        if ch.is_whitespace() {
            0
        } else if ch.is_alphanumeric() || ch == '_' {
            1
        } else {
            2
        }
    }
    let pos = pos.min(text.len());
    let before = text[..pos].chars().next_back();
    let after = text[pos..].chars().next();
    let kind = match before.map(class) {
        Some(0) | None => match after.map(class) {
            Some(c) if c != 0 => c,
            Some(_) => 0,
            None => return pos..pos,
        },
        Some(c) => c,
    };
    let (mut start, mut end) = (pos, pos);
    while let Some(ch) = text[..start].chars().next_back() {
        if class(ch) != kind {
            break;
        }
        start -= ch.len_utf8();
    }
    while let Some(ch) = text[end..].chars().next() {
        if class(ch) != kind {
            break;
        }
        end += ch.len_utf8();
    }
    start..end
}

/// 双击选词：选择点所在模型叶内的词范围。
pub fn word_range_hit(doc: &LaidDoc, at: (BlockId, usize)) -> Option<(BlockId, usize, usize)> {
    let index = doc.blocks.iter().position(|b| b.id == at.0)?;
    let block = &doc.blocks[index];
    for leaf in &block.leaves {
        if at.1 >= leaf.range.start && at.1 <= leaf.range.end {
            let local = at.1 - leaf.range.start;
            let range = word_range(&leaf.text, local);
            return Some((
                at.0,
                leaf.range.start + range.start,
                leaf.range.start + range.end,
            ));
        }
    }
    None
}

/// 三击/Ctrl+A 选叶：选择点所在模型叶的完整范围。
pub fn leaf_range_hit(doc: &LaidDoc, at: (BlockId, usize)) -> Option<(BlockId, usize, usize)> {
    let index = doc.blocks.iter().position(|b| b.id == at.0)?;
    let block = &doc.blocks[index];
    for leaf in &block.leaves {
        if at.1 >= leaf.range.start && at.1 <= leaf.range.end {
            return Some((at.0, leaf.range.start, leaf.range.end));
        }
    }
    None
}

/// 全选范围（Q-245）：整篇文档首块起至末块止。
///
/// 窗口化排版下离屏块是估算占位（`LaidBlock.text` 为空）：占位块的回退文本长度
/// 取自 `RichDoc` 模型，保证长文档全选范围覆盖到真正的末块（审计 45·3）。
pub fn document_range_hit(
    doc: &LaidDoc,
    rich: &RichDoc,
) -> Option<((BlockId, usize), (BlockId, usize))> {
    let mut first: Option<BlockId> = None;
    let mut last: Option<(BlockId, usize)> = None;
    for (index, block) in doc.blocks.iter().enumerate() {
        let fallback = estimated_block_text(doc, rich, index);
        let len = fallback.as_deref().unwrap_or(block.text.as_str()).len();
        if len == 0 {
            continue;
        }
        if first.is_none() {
            first = Some(block.id);
        }
        last = Some((block.id, len));
    }
    Some(((first?, 0), last?))
}
