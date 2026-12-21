//! 行内排版度量/对齐/命中（Phase-12 M4b）：供布局、绘制项生成与交互几何共用。

use std::ops::Range;

use crate::document::OBJECT_CHAR;
use crate::scene::FontSpec as Font;

use super::inline::{Line, StyleSpan, span_object_width};

/// 显示宽度（span 首尾各计 padding；对象按胶囊宽）。
pub fn measure_range(
    measure: &dyn Fn(Font, &str) -> f32,
    spans: &[StyleSpan],
    text: &str,
    range: Range<usize>,
) -> f32 {
    let start = range.start.min(text.len());
    let end = range.end.min(text.len()).max(start);
    let mut width = 0.0;
    for span in spans_in_range(spans, start..end) {
        if span.hidden {
            continue;
        }
        let lo = start.max(span.range.start);
        let hi = end.min(span.range.end);
        if lo >= hi {
            continue;
        }
        if lo == span.range.start {
            width += span.pad_x;
        }
        if span.object.is_some() && lo == span.range.start && hi == span.range.end {
            width += span_object_width(measure, span);
        } else if text.is_char_boundary(lo) && text.is_char_boundary(hi) {
            width += measure(span.font, &text[lo..hi]);
        }
        if hi == span.range.end {
            width += span.pad_x;
        }
    }
    width
}

/// 按列对齐把每行在 `inner_w` 内水平偏移（Center/Right；Left/None 保持 0）。
pub fn align_lines(
    measure: &dyn Fn(Font, &str) -> f32,
    lines: &mut [Line],
    spans: &[StyleSpan],
    text: &str,
    inner_w: f32,
    align: crate::document::Align,
) {
    if matches!(
        align,
        crate::document::Align::None | crate::document::Align::Left
    ) {
        return;
    }
    for line in lines {
        let w = measure_range(measure, spans, text, line.range.clone());
        line.x = match align {
            crate::document::Align::Center => ((inner_w - w) * 0.5).max(0.0),
            crate::document::Align::Right => (inner_w - w).max(0.0),
            _ => 0.0,
        };
    }
}

pub fn font_at(spans: &[StyleSpan], offset: usize, fallback: Font) -> Font {
    spans
        .get(first_span_index(spans, offset))
        .or_else(|| spans.last())
        .map_or(fallback, |span| span.font)
}

pub fn line_for_offset(lines: &[Line], offset: usize) -> (usize, &Line) {
    if lines.is_empty() {
        static EMPTY: Line = Line {
            range: 0..0,
            top: 0.0,
            x: 0.0,
            source_line: 0,
        };
        return (0, &EMPTY);
    }
    for (index, line) in lines.iter().enumerate() {
        if offset <= line.range.end {
            return (index, line);
        }
    }
    let last = lines.len().saturating_sub(1);
    (last, &lines[last])
}

/// 命中一条行内位置：`x` 为相对文本左缘的局部坐标 → 字节偏移（含 span 首尾 padding）。
pub fn hit_line(
    measure: &dyn Fn(Font, &str) -> f32,
    text: &str,
    spans: &[StyleSpan],
    line: &Line,
    x: f32,
) -> usize {
    let fallback = Font::ui(14.0);
    let mut acc = 0.0f32;
    let mut offset = line.range.start.min(text.len());
    let end = line.range.end.min(text.len());
    let mut span_index = first_span_index(spans, offset);
    while offset < end {
        let Some(ch) = text[offset..end].chars().next() else {
            break;
        };
        while spans
            .get(span_index)
            .is_some_and(|span| span.range.end <= offset)
        {
            span_index += 1;
        }
        let span = spans.get(span_index);
        let hidden = span.is_some_and(|span| span.hidden);
        let font = span.map_or(fallback, |span| span.font);
        let object = span.and_then(|span| span.object.as_ref());
        let lead = if hidden {
            0.0
        } else {
            span.filter(|span| offset == span.range.start)
                .map_or(0.0, |span| span.pad_x)
        };
        let trail = if hidden {
            0.0
        } else {
            span.filter(|span| offset + ch.len_utf8() == span.range.end)
                .map_or(0.0, |span| span.pad_x)
        };
        let w = if hidden {
            0.0
        } else {
            match object {
                Some(object) if ch == OBJECT_CHAR && !object.is_break() => {
                    span.map_or(0.0, |span| span_object_width(measure, span))
                }
                Some(object) if object.is_break() => 0.0,
                _ => {
                    let mut buf = [0u8; 4];
                    measure(font, ch.encode_utf8(&mut buf))
                }
            }
        };
        if x < acc + lead + w * 0.5 {
            break;
        }
        acc += lead + w + trail;
        offset += ch.len_utf8();
    }
    offset.clamp(line.range.start.min(text.len()), end)
}

/// 供绘制复用的片段度量：返回（前 pad，文本宽，后 pad）；行内代码首尾 padding 只贴 run 首尾。
pub fn span_piece(
    measure: &dyn Fn(Font, &str) -> f32,
    span: &StyleSpan,
    text: &str,
    lo: usize,
    hi: usize,
) -> (f32, f32, f32) {
    if span.hidden {
        return (0.0, 0.0, 0.0);
    }
    let lead = if lo == span.range.start {
        span.pad_x
    } else {
        0.0
    };
    let trail = if hi == span.range.end {
        span.pad_x
    } else {
        0.0
    };
    let width = if let Some(_object) = &span.object {
        if lo == span.range.start && hi == span.range.end {
            span_object_width(measure, span)
        } else {
            0.0
        }
    } else if text.is_char_boundary(lo) && text.is_char_boundary(hi) {
        measure(span.font, &text[lo..hi])
    } else {
        0.0
    };
    (lead, width, trail)
}

/// 首个 `range.end > at` 的 span 下标（按 range 有序；用于按行/范围局部扫描）。
pub fn first_span_index(spans: &[StyleSpan], at: usize) -> usize {
    let mut lo = 0usize;
    let mut hi = spans.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if spans[mid].range.end <= at {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// 与 `range` 相交的 span 连续切片（二分定位首尾，供折行/绘制/命中按行遍历）。
pub fn spans_in_range(spans: &[StyleSpan], range: Range<usize>) -> &[StyleSpan] {
    let start = first_span_index(spans, range.start);
    let end = spans.partition_point(|span| span.range.start < range.end);
    if start < end { &spans[start..end] } else { &[] }
}
