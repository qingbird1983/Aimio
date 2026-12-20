//! 行内布局基础：与预览同源的行内样式 spans、折行（UAX#14/标点挤压/禁则）、行内对象
//! 占位宽度、行盒基线与命中。样式/折行数值对齐 `preview/md_inline` + `preview/inline_text`。

use std::ops::Range;

use aimio_richtext::{Align, InlineObject, OBJECT_CHAR};
use cpui::{Color, Font, FontSystem, Metrics};

use crate::preview::document_theme::{DocumentColors, Typography};
use crate::preview::inline_text::wrap_styled;

use super::display::DisplayBlock;
use super::layout::{first_span_index, spans_in_range};
use crate::md_base::inline_html::{HtmlCounters, consume_html_tags};

pub(crate) const OBJECT_PAD: f32 = 8.0;

/// 与预览 `inline_text::layout::Span` 对齐的样式片段。
#[derive(Clone)]
pub(crate) struct StyleSpan {
    pub(crate) range: Range<usize>,
    pub(crate) font: Font,
    pub(crate) color: Color,
    /// 背景（行内代码 `inline_fill` / 高亮 `highlight_bg`）。
    pub(crate) bg: Option<Color>,
    pub(crate) bg_radius: f32,
    /// 文本首尾水平内边距（行内代码 4z；预览 `Span.pad`）。
    pub(crate) pad_x: f32,
    pub(crate) strike: bool,
    /// 行内对象元数据（仅对象 run；覆盖单个 `U+FFFC`）。
    pub(crate) object: Option<InlineObject>,
    /// 对象显示文本覆盖（脚注引用显示为上标编号而非 `[^id]` 胶囊）。
    pub(crate) object_text: Option<String>,
    /// 基线垂直偏移（脚注引用上标 `-0.35em`）。
    pub(crate) shift: f32,
    /// 键帽边框（行内 HTML `<kbd>`）。
    pub(crate) border: Option<(Color, f32)>,
    /// 零宽隐藏片段（行内 HTML `<kbd>/<sub>/<sup>` 开闭标签本身）。
    pub(crate) hidden: bool,
    /// `Painter::text` 自身的基线偏移（对齐预览 `Span.own_baseline`）。
    pub(crate) own_baseline: f32,
    pub(crate) x_height: f32,
}

#[allow(clippy::too_many_arguments)]
fn make_span(
    range: Range<usize>,
    font: Font,
    color: Color,
    bg: Option<Color>,
    bg_radius: f32,
    pad_x: f32,
    strike: bool,
    object: Option<InlineObject>,
    object_text: Option<String>,
    shift: f32,
    border: Option<(Color, f32)>,
    hidden: bool,
    fonts: &FontSystem,
) -> StyleSpan {
    let (own, x_height) = font_box(fonts, font);
    StyleSpan {
        range,
        font,
        color,
        bg,
        bg_radius,
        pad_x,
        strike,
        object,
        object_text,
        shift,
        border,
        hidden,
        own_baseline: own,
        x_height,
    }
}

#[derive(Clone)]
pub(crate) struct Line {
    pub(crate) range: Range<usize>,
    pub(crate) top: f32,
    /// 行左缘相对文本左缘的偏移（表格单元格按列对齐；其余为 0）。
    pub(crate) x: f32,
    /// 源行号（按 `\n`/硬换行分段；代码块行号列用）。
    pub(crate) source_line: usize,
}

/// 预览同一口径的行盒基线：字形视觉居中于行高。
pub(crate) fn baseline_in(metrics: &Metrics, line: f32) -> f32 {
    match metrics.cap_height > 0.0 {
        true => (line + metrics.cap_height) / 2.0,
        false => (line - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent,
    }
}

/// 给定字体的 `own_baseline`（`Painter::text` 口径）与 x-height。
pub(crate) fn font_box(fonts: &FontSystem, font: Font) -> (f32, f32) {
    let metrics = fonts.metrics(font);
    let own = baseline_in(&metrics, metrics.ascent + metrics.descent);
    (own, metrics.x_height)
}

/// 行内对象在画布里的胶囊标签（原子对象占一个字节字符但显示为可读文本）。
pub(crate) fn object_label(object: &InlineObject) -> String {
    match object {
        InlineObject::Math(tex) => format!("${tex}$"),
        InlineObject::Image { alt, .. } => {
            if alt.trim().is_empty() {
                "[图片]".to_owned()
            } else {
                format!("[图片] {alt}")
            }
        }
        InlineObject::ImageRef {
            identifier,
            label,
            alt,
        } => {
            let name = if alt.trim().is_empty() {
                label.as_deref().unwrap_or(identifier)
            } else {
                alt.as_str()
            };
            format!("[图片] {name}")
        }
        InlineObject::FootnoteRef { identifier, .. } => format!("[^{identifier}]"),
        InlineObject::RawHtml { raw } => raw.clone(),
        InlineObject::Break { .. } => String::new(),
    }
}

/// 行内对象占位宽度（胶囊加 `OBJECT_PAD`；脚注上标编号无内边距）。
fn span_object_width(measure: &dyn Fn(Font, &str) -> f32, span: &StyleSpan) -> f32 {
    if let Some(text) = &span.object_text {
        return measure(span.font, text);
    }
    match &span.object {
        Some(object) if !object.is_break() => {
            measure(span.font, &object_label(object)) + OBJECT_PAD
        }
        _ => 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn text_spans(
    block: &DisplayBlock,
    base_font: Font,
    size: f32,
    base_color: Color,
    typo: &Typography,
    colors: &DocumentColors,
    fonts: &FontSystem,
    strike_all: bool,
) -> Vec<StyleSpan> {
    let z = (size / 16.0).max(0.01);
    let len = block.text.len();
    let mut spans: Vec<StyleSpan> = Vec::new();
    if len == 0 {
        return spans;
    }
    let mut html = HtmlCounters::default();
    if block.runs.is_empty() {
        spans.push(make_span(
            0..len,
            base_font,
            base_color,
            None,
            0.0,
            0.0,
            strike_all,
            None,
            None,
            0.0,
            None,
            false,
            fonts,
        ));
        return spans;
    }
    let mut cursor = 0usize;
    let plain = |range: Range<usize>, spans: &mut Vec<StyleSpan>| {
        if !range.is_empty() {
            spans.push(make_span(
                range, base_font, base_color, None, 0.0, 0.0, strike_all, None, None, 0.0, None,
                false, fonts,
            ));
        }
    };
    for run in &block.runs {
        let start = run.range.start.min(len).max(cursor);
        let end = run.range.end.min(len).max(start);
        if start > cursor {
            plain(cursor..start, &mut spans);
        }
        if end > start {
            let marks = &run.marks;
            if let Some(object) = &marks.inline {
                if let InlineObject::RawHtml { raw } = object {
                    let mut next = html;
                    if consume_html_tags(raw, &mut next) {
                        html = next;
                        spans.push(make_span(
                            start..end,
                            base_font,
                            base_color,
                            None,
                            0.0,
                            0.0,
                            false,
                            Some(object.clone()),
                            None,
                            0.0,
                            None,
                            true,
                            fonts,
                        ));
                        cursor = end.max(cursor);
                        continue;
                    }
                }
                if let InlineObject::FootnoteRef { identifier, .. } = object
                    && let Some(number) = block.footnote_refs.get(identifier)
                {
                    spans.push(make_span(
                        start..end,
                        Font::ui(size * 0.72),
                        colors.link,
                        None,
                        0.0,
                        0.0,
                        false,
                        Some(object.clone()),
                        Some(number.to_string()),
                        -0.35 * size,
                        None,
                        false,
                        fonts,
                    ));
                    cursor = end.max(cursor);
                    continue;
                }
                spans.push(make_span(
                    start..end,
                    base_font,
                    base_color,
                    None,
                    0.0,
                    0.0,
                    false,
                    Some(object.clone()),
                    None,
                    0.0,
                    None,
                    false,
                    fonts,
                ));
                cursor = end.max(cursor);
                continue;
            }
            let kbd = html.kbd > 0;
            let sub = html.sub > 0 && html.sup == 0;
            let sup = html.sup > 0;
            let mut font = base_font;
            if marks.code {
                font = Font::mono(size * typo.inline_code_ratio);
            }
            if marks.bold {
                font = font.weight(cpui::FontWeight(typo.bold_weight));
            }
            if marks.italic {
                font = font.italic();
            }
            if kbd {
                font.size = base_font.size * 0.84;
                font.weight = cpui::FontWeight(font.weight.0.max(500));
            }
            if sub || sup {
                font.size = base_font.size * 0.72;
            }
            let color = if kbd {
                colors.inline_text
            } else if marks.link.is_some() {
                colors.link
            } else if marks.code {
                colors.inline_text
            } else {
                base_color
            };
            let (bg, bg_radius, pad_x, border) = if kbd {
                (
                    Some(colors.code_header_fill),
                    4.5 * z,
                    3.5 * z,
                    Some((colors.code_border, 1.0)),
                )
            } else if marks.code {
                (Some(colors.inline_fill), 4.0 * z, 4.0 * z, None)
            } else if marks.highlight {
                (Some(colors.highlight_bg), 2.0 * z, 0.0, None)
            } else {
                (None, 0.0, 0.0, None)
            };
            let shift = if sub {
                0.18 * size
            } else if sup {
                -0.35 * size
            } else {
                0.0
            };
            spans.push(make_span(
                start..end,
                font,
                color,
                bg,
                bg_radius,
                pad_x,
                marks.delete || strike_all,
                None,
                None,
                shift,
                border,
                false,
                fonts,
            ));
        }
        cursor = end.max(cursor);
    }
    if cursor < len {
        plain(cursor..len, &mut spans);
    }
    spans
}
/// 按 `\n` 与硬换行对象切段；返回（段范围，源行号）。
fn text_segments(text: &str, spans: &[StyleSpan]) -> Vec<(Range<usize>, usize)> {
    let mut breaks: Vec<usize> = spans
        .iter()
        .filter(|span| span.object.as_ref().is_some_and(InlineObject::is_break))
        .map(|span| span.range.start)
        .collect();
    breaks.sort_unstable();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut line = 0usize;
    let mut break_index = 0usize;
    for (index, ch) in text.char_indices() {
        let is_break = ch == '\n' || breaks.get(break_index) == Some(&index);
        if is_break {
            if breaks.get(break_index) == Some(&index) {
                break_index += 1;
            }
            out.push((start..index, line));
            line += 1;
            start = index + ch.len_utf8();
        }
    }
    out.push((start..text.len(), line));
    out
}
/// 折行（与预览 `inline_text::wrap` 同一实现：UAX#14、全角标点挤压、行首禁则、超宽字素拆分）；
/// 按 `\n` 与硬换行对象分段。
pub(crate) fn wrap_text(
    fonts: &FontSystem,
    text: &str,
    spans: &[StyleSpan],
    width: f32,
    line_h: f32,
) -> Vec<Line> {
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    let width = width.max(1.0);
    // 代码/源码框：全部 span 同一字体、无 padding/对象/隐藏/偏移，宽度可按整段直接测量，
    // 避免逐 token span 调用 measure 与二分（大代码块每帧/每键输入热路径）。
    let mono_font = spans.first().and_then(|first| {
        spans
            .iter()
            .all(|span| {
                span.font == first.font
                    && span.pad_x == 0.0
                    && span.object.is_none()
                    && span.object_text.is_none()
                    && !span.hidden
                    && span.shift == 0.0
            })
            .then_some(first.font)
    });
    let mut lines: Vec<Line> = Vec::new();
    for (segment, source_line) in text_segments(text, spans) {
        let base = segment.start;
        let slice = &text[segment];
        let mut row_cursor = lines.len();
        let width_of = |a: usize, b: usize| {
            let lo = base + a.min(slice.len());
            let hi = base + b.min(slice.len());
            if let Some(font) = mono_font {
                return fonts.measure(font, &text[lo.min(hi)..hi]);
            }
            measure_range(&measure, spans, text, lo..hi)
        };
        wrap_styled(slice, width, &width_of, |range| {
            lines.push(Line {
                range: base + range.start..base + range.end,
                top: row_cursor as f32 * line_h,
                x: 0.0,
                source_line,
            });
            row_cursor += 1;
        });
    }
    if lines.is_empty() {
        lines.push(Line {
            range: 0..0,
            top: 0.0,
            x: 0.0,
            source_line: 0,
        });
    }
    lines
}
/// 显示宽度（与预览 `Measure::width` 同口径：span 首尾各计 padding；对象按胶囊宽）。
pub(crate) fn measure_range(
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
        if let Some(object) = &span.object
            && lo == span.range.start
            && hi == span.range.end
        {
            let _ = object;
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
pub(crate) fn align_lines(
    fonts: &FontSystem,
    lines: &mut [Line],
    spans: &[StyleSpan],
    text: &str,
    inner_w: f32,
    align: Align,
) {
    if matches!(align, Align::None | Align::Left) {
        return;
    }
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    for line in lines {
        let w = measure_range(&measure, spans, text, line.range.clone());
        line.x = match align {
            Align::Center => ((inner_w - w) * 0.5).max(0.0),
            Align::Right => (inner_w - w).max(0.0),
            _ => 0.0,
        };
    }
}
pub(crate) fn font_at(spans: &[StyleSpan], offset: usize, fallback: Font) -> Font {
    spans
        .get(first_span_index(spans, offset))
        .or_else(|| spans.last())
        .map_or(fallback, |span| span.font)
}
pub(crate) fn line_for_offset(lines: &[Line], offset: usize) -> (usize, &Line) {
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
pub(crate) fn hit_line(
    fonts: &FontSystem,
    text: &str,
    spans: &[StyleSpan],
    line: &Line,
    x: f32,
) -> usize {
    let fallback = Font::ui(14.0);
    let measure = |font: Font, s: &str| fonts.measure(font, s);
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
        let mut buf = [0u8; 4];
        let w = if hidden {
            0.0
        } else {
            match object {
                Some(object) if ch == OBJECT_CHAR && !object.is_break() => {
                    span.map_or(0.0, |span| span_object_width(&measure, span))
                }
                Some(object) if object.is_break() => 0.0,
                _ => fonts.measure(font, ch.encode_utf8(&mut buf)),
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

/// 供 paint 复用的片段度量：返回（前 pad，文本宽，后 pad）；行内代码首尾 padding 只贴 run 首尾。
pub(crate) fn span_piece(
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
