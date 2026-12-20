//! 统一几何查询（Phase-12 M2b：暂留 app、消费核心 `LaidDoc`；M2c 迁核心）。
//!
//! 所有坐标来自 `LaidDoc`（内容坐标）；覆盖层只消费这些结果，不自行计算行盒/折行。

use aimio_markdown::scene::FontSpec as Font;
use aimio_markdown::typeset::inline::{self, InlineLine};
use aimio_markdown::typeset::inline_query;
use aimio_markdown::typeset::text::TextEngineExt;
use aimio_markdown::typeset::{Hit, LaidDoc, LaidLine};
use aimio_richtext::{DocPos, DocSelection};
use cpui::{FontSystem, Rect};

use super::cache::CpuiText;

fn as_inline_line(line: &LaidLine) -> InlineLine {
    InlineLine {
        range: line.range.clone(),
        x: 0.0,
        top: 0.0,
    }
}

/// 命中探测：内容坐标点 →（块、块内文字偏移、模型位置）。
pub(crate) fn hit_test(doc: &LaidDoc, fonts: &FontSystem, point: (f32, f32)) -> Option<Hit> {
    let engine = CpuiText(fonts);
    let mut found: Option<usize> = None;
    for (index, block) in doc.blocks.iter().enumerate() {
        let top = *doc.tops.get(index)?;
        if point.1 >= top && point.1 <= top + block.height {
            found = Some(index);
            break;
        }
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
    let block_y = point.1 - doc.tops[index];
    let measure = |font: Font, s: &str| engine.width(font, s);
    let line_x_distance = |line: &LaidLine| -> f32 {
        let right = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.clone());
        if point.0 >= line.left && point.0 <= right {
            0.0
        } else {
            (line.left - point.0).abs().min((point.0 - right).abs())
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
    let local_x = (point.0 - line.left).max(0.0);
    let offset = match block.text.get(line.range.clone()) {
        Some(slice) if !slice.is_empty() => inline_query::hit_line(
            &engine,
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
pub(crate) fn caret_rect(doc: &LaidDoc, fonts: &FontSystem, pos: &DocPos) -> Option<Rect> {
    let engine = CpuiText(fonts);
    let (index, offset) = locate(doc, pos)?;
    let block = doc.blocks.get(index)?;
    let top = *doc.tops.get(index)?;
    let measure = |font: Font, s: &str| engine.width(font, s);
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

/// 选区 → 内容坐标中的矩形列表（按行；可跨块）。
pub(crate) fn selection_rects(
    doc: &LaidDoc,
    fonts: &FontSystem,
    selection: &DocSelection,
) -> Vec<Rect> {
    let Some(a) = locate(doc, &selection.anchor) else {
        return Vec::new();
    };
    let Some(b) = locate(doc, &selection.caret) else {
        return Vec::new();
    };
    let (start, end) = if a <= b { (a, b) } else { (b, a) };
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
        rects.extend(lines_between(doc, fonts, index, from, to));
    }
    rects
}

fn locate(doc: &LaidDoc, pos: &DocPos) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.block)?;
    let block = &doc.blocks[index];
    let offset = inline_query::offset_for_model(&block.spans, pos)?;
    Some((index, offset))
}

fn lines_between(
    doc: &LaidDoc,
    fonts: &FontSystem,
    index: usize,
    from: usize,
    to: usize,
) -> Vec<Rect> {
    let engine = CpuiText(fonts);
    let Some(block) = doc.blocks.get(index) else {
        return Vec::new();
    };
    let Some(top) = doc.tops.get(index).copied() else {
        return Vec::new();
    };
    let measure = |font: Font, s: &str| engine.width(font, s);
    let mut rects = Vec::new();
    for line in &block.lines {
        let lo = from.max(line.range.start).min(line.range.end);
        let hi = to.min(line.range.end).max(line.range.start);
        if lo >= hi {
            continue;
        }
        let x1 = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.start..lo);
        let x2 = line.left
            + inline::measure_range(&measure, &block.spans, &block.text, line.range.start..hi);
        rects.push(Rect::new(
            x1,
            top + line.top,
            (x2 - x1).max(1.0),
            line.line_h,
        ));
    }
    rects
}

/// 块内可选中文字（测试与复制用）。
pub(crate) fn block_text(doc: &LaidDoc, index: usize) -> Option<&str> {
    doc.blocks.get(index).map(|block| block.text.as_str())
}

fn locate_text(doc: &LaidDoc, pos: (aimio_richtext::BlockId, usize)) -> Option<(usize, usize)> {
    let index = doc.blocks.iter().position(|block| block.id == pos.0)?;
    let block = &doc.blocks[index];
    let mut offset = pos.1.min(block.text.len());
    while offset > 0 && !block.text.is_char_boundary(offset) {
        offset -= 1;
    }
    Some((index, offset))
}

fn ordered_span(a: (usize, usize), b: (usize, usize)) -> ((usize, usize), (usize, usize)) {
    if a <= b { (a, b) } else { (b, a) }
}

/// 阅读选择（块 ID + 块内文字字节偏移）→ 内容坐标选区矩形（按行；可跨块）。
pub(crate) fn text_selection_rects(
    doc: &LaidDoc,
    fonts: &FontSystem,
    anchor: (aimio_richtext::BlockId, usize),
    caret: (aimio_richtext::BlockId, usize),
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
        let from = if index == start.0 { start.1 } else { 0 };
        let to = if index == end.0 {
            end.1
        } else {
            block.text.len()
        };
        if to < from {
            continue;
        }
        rects.extend(lines_between(doc, fonts, index, from, to));
    }
    rects
}

/// 阅读选择（块 ID + 块内文字字节偏移）→ 纯文本（跨块以换行衔接）。
pub(crate) fn selection_text(
    doc: &LaidDoc,
    anchor: (aimio_richtext::BlockId, usize),
    caret: (aimio_richtext::BlockId, usize),
) -> String {
    let Some(a) = locate_text(doc, anchor) else {
        return String::new();
    };
    let Some(b) = locate_text(doc, caret) else {
        return String::new();
    };
    let (start, end) = ordered_span(a, b);
    let mut out = String::new();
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
        if !out.is_empty() && index > start.0 {
            out.push('\n');
        }
        if let Some(slice) = block.text.get(from..to) {
            out.push_str(slice);
        }
    }
    out
}

/// 内容坐标点命中的链接 URL（块内绘制项的矩形 + 块上缘 top 还原到内容坐标）。
pub(crate) fn link_at(doc: &LaidDoc, point: (f32, f32)) -> Option<&str> {
    for (index, block) in doc.blocks.iter().enumerate() {
        let top = *doc.tops.get(index)?;
        for item in &block.items {
            if let super::types::Item::Link { rect, url, .. } = item {
                let abs = Rect::new(rect.x, top + rect.y, rect.width, rect.height);
                if abs.contains(point.0, point.1) {
                    return Some(url.as_str());
                }
            }
        }
    }
    None
}

/// 内容坐标点命中的任务勾选框：(块 ID, 当前勾选态)。
pub(crate) fn task_at(doc: &LaidDoc, point: (f32, f32)) -> Option<(aimio_richtext::BlockId, bool)> {
    for (index, block) in doc.blocks.iter().enumerate() {
        let top = *doc.tops.get(index)?;
        for item in &block.items {
            if let super::types::Item::Task {
                rect,
                checked,
                block,
                ..
            } = item
            {
                let abs = Rect::new(rect.x, top + rect.y, rect.width, rect.height);
                if abs.contains(point.0, point.1) {
                    return Some((*block, *checked));
                }
            }
        }
    }
    None
}
