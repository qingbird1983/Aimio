//! 唯一行内排版：把富文档叶子的 runs/行内对象排成可绘制片段与折行（Phase-12 W0 切片）。
//!
//! 复用 `preview::inline_text::wrap_styled` 的 UAX#14 断行与标点规则；行盒基线/字形框与
//! 预览/编辑页现行口径一致。样式 → `Span` 的字符↔模型映射是本切片重点：普通文字逐字节
//! 对应模型偏移，合成文字（对象标签等）锚定到对象位置。

use std::ops::Range;

use aimio_richtext::{Align, BlockId, DocPos, InlineObject, PlacePath, RichText};
use cpui::{Color, Font, FontSystem, FontWeight, Metrics};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::inline_text::wrap_styled;

use super::types::{Item, ModelMap, Span};

#[derive(Clone)]
pub(crate) struct InlineLine {
    pub(crate) range: Range<usize>,
    /// 行左缘相对文本左缘的偏移（表格对齐/居中时非 0）。
    pub(crate) x: f32,
    pub(crate) top: f32,
}

#[derive(Clone)]
pub(crate) struct InlineLayout {
    pub(crate) text: String,
    pub(crate) spans: Vec<Span>,
    pub(crate) lines: Vec<InlineLine>,
    pub(crate) height: f32,
    pub(crate) font_size: f32,
    pub(crate) line_h: f32,
    pub(crate) baseline: f32,
    pub(crate) glyph_top: f32,
    pub(crate) glyph_h: f32,
}

/// 一次行内排版的输入叶子：顶层块 ID + 模型路径 + 富文本。
pub(crate) struct Leaf<'a> {
    pub(crate) block: BlockId,
    pub(crate) path: &'a PlacePath,
    pub(crate) rich: &'a RichText,
}

/// 预览同一口径的行盒基线：字形视觉居中于行高。
pub(crate) fn baseline_in(metrics: &Metrics, line: f32) -> f32 {
    match metrics.cap_height > 0.0 {
        true => (line + metrics.cap_height) / 2.0,
        false => (line - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent,
    }
}

/// `Painter::text` 口径的字形自身基线（top 坐标到基线的距离）与 x-height。
pub(crate) fn font_box(fonts: &FontSystem, font: Font) -> (f32, f32) {
    let metrics = fonts.metrics(font);
    let own = baseline_in(&metrics, metrics.ascent + metrics.descent);
    (own, metrics.x_height)
}

fn object_label(object: &InlineObject) -> String {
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
        InlineObject::Break { .. } => "\n".to_owned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_span(
    range: Range<usize>,
    model: ModelMap,
    font: Font,
    color: Color,
    bg: Option<Color>,
    bg_radius: f32,
    pad_x: f32,
    strike: bool,
    hidden: bool,
    shift: f32,
    fonts: &FontSystem,
) -> Span {
    let (own_baseline, x_height) = font_box(fonts, font);
    Span {
        range,
        model,
        font,
        color,
        bg,
        bg_radius,
        pad_x,
        strike,
        hidden,
        shift,
        own_baseline,
        x_height,
    }
}

/// 叶子的可选中文字与样式片段（含对象标签合成文字）。
fn build_spans(
    leaf: &Leaf<'_>,
    base_font: Font,
    size: f32,
    base_color: Color,
    style: &ReadingStyle,
    fonts: &FontSystem,
    strike_all: bool,
) -> (String, Vec<Span>) {
    let rich = leaf.rich;
    let typo = &style.typo;
    let colors = style.colors;
    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::new();
    if rich.text.is_empty() && rich.runs.is_empty() {
        return (text, spans);
    }
    let plain_run = |range: Range<usize>, out: &mut String, spans: &mut Vec<Span>| {
        let Some(slice) = rich.text.get(range.clone()) else {
            return;
        };
        if slice.is_empty() {
            return;
        }
        let start = out.len();
        out.push_str(slice);
        let pos = DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset: range.start,
        };
        spans.push(make_span(
            start..out.len(),
            ModelMap::Consecutive(pos),
            base_font,
            base_color,
            None,
            0.0,
            0.0,
            strike_all,
            false,
            0.0,
            fonts,
        ));
    };
    if rich.runs.is_empty() {
        plain_run(0..rich.text.len(), &mut text, &mut spans);
        return (text, spans);
    }
    let len = rich.text.len();
    let mut cursor = 0usize;
    for run in &rich.runs {
        let start = run.range.start.min(len).max(cursor);
        let end = run.range.end.min(len).max(start);
        if start > cursor {
            plain_run(cursor..start, &mut text, &mut spans);
        }
        if end <= start {
            cursor = end.max(cursor);
            continue;
        }
        let marks = &run.marks;
        if let Some(object) = &marks.inline {
            let object_pos = DocPos {
                block: leaf.block,
                path: leaf.path.clone(),
                offset: start,
            };
            let label = object_label(object);
            let out_start = text.len();
            if object.is_break() {
                text.push('\n');
                spans.push(make_span(
                    out_start..text.len(),
                    ModelMap::Anchor(object_pos),
                    base_font,
                    base_color,
                    None,
                    0.0,
                    0.0,
                    false,
                    false,
                    0.0,
                    fonts,
                ));
            } else {
                text.push_str(&label);
                let chip = !matches!(object, InlineObject::FootnoteRef { .. });
                spans.push(make_span(
                    out_start..text.len(),
                    ModelMap::Anchor(object_pos),
                    base_font,
                    if object.is_break() {
                        base_color
                    } else {
                        colors.inline_text
                    },
                    chip.then_some(colors.inline_fill),
                    if chip { 4.0 * (size / 16.0) } else { 0.0 },
                    if chip { 4.0 * (size / 16.0) } else { 0.0 },
                    false,
                    false,
                    0.0,
                    fonts,
                ));
            }
            cursor = end.max(cursor);
            continue;
        }
        let Some(slice) = rich.text.get(start..end) else {
            cursor = end.max(cursor);
            continue;
        };
        let mut font = base_font;
        if marks.code {
            font = Font::mono(size * typo.inline_code_ratio);
        }
        if marks.bold {
            font = font.weight(FontWeight(typo.bold_weight));
        }
        if marks.italic {
            font = font.italic();
        }
        let color = if marks.link.is_some() {
            colors.link
        } else if marks.code {
            colors.inline_text
        } else {
            base_color
        };
        let (bg, bg_radius, pad_x) = if marks.code {
            (
                Some(colors.inline_fill),
                4.0 * (size / 16.0),
                4.0 * (size / 16.0),
            )
        } else if marks.highlight {
            (Some(colors.highlight_bg), 2.0 * (size / 16.0), 0.0)
        } else {
            (None, 0.0, 0.0)
        };
        let out_start = text.len();
        text.push_str(slice);
        let pos = DocPos {
            block: leaf.block,
            path: leaf.path.clone(),
            offset: start,
        };
        spans.push(make_span(
            out_start..text.len(),
            ModelMap::Consecutive(pos),
            font,
            color,
            bg,
            bg_radius,
            pad_x,
            marks.delete || strike_all,
            false,
            0.0,
            fonts,
        ));
        cursor = end.max(cursor);
    }
    if cursor < len {
        plain_run(cursor..len, &mut text, &mut spans);
    }
    (text, spans)
}

/// 显示宽度：span 首尾各计 padding（与预览/编辑页 `measure_range` 同口径）。
pub(crate) fn measure_range(
    measure: &dyn Fn(Font, &str) -> f32,
    spans: &[Span],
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
        if text.is_char_boundary(lo) && text.is_char_boundary(hi) {
            width += measure(span.font, &text[lo..hi]);
        }
        if hi == span.range.end {
            width += span.pad_x;
        }
    }
    width
}

pub(crate) fn first_span_index(spans: &[Span], at: usize) -> usize {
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

pub(crate) fn spans_in_range(spans: &[Span], range: Range<usize>) -> &[Span] {
    let start = first_span_index(spans, range.start);
    let end = spans.partition_point(|span| span.range.start < range.end);
    if start < end { &spans[start..end] } else { &[] }
}

fn segments(text: &str) -> Vec<(Range<usize>, usize)> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut line = 0usize;
    for (index, ch) in text.char_indices() {
        if ch == '\n' {
            out.push((start..index, line));
            line += 1;
            start = index + 1;
        }
    }
    out.push((start..text.len(), line));
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn layout(
    leaf: &Leaf<'_>,
    style: &ReadingStyle,
    fonts: &FontSystem,
    base_font: Font,
    size: f32,
    base_color: Color,
    line_h: f32,
    width: f32,
    strike_all: bool,
    align: Align,
) -> InlineLayout {
    let (text, spans) = build_spans(leaf, base_font, size, base_color, style, fonts, strike_all);
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    let width = width.max(1.0);
    let mut lines: Vec<InlineLine> = Vec::new();
    let mut row_cursor = 0usize;
    for (segment, _) in segments(&text) {
        let base = segment.start;
        let slice = &text[segment];
        let width_of = |a: usize, b: usize| {
            let lo = base + a.min(slice.len());
            let hi = base + b.min(slice.len());
            measure_range(&measure, &spans, &text, lo.min(hi)..hi)
        };
        wrap_styled(slice, width, &width_of, |range| {
            lines.push(InlineLine {
                range: base + range.start..base + range.end,
                x: 0.0,
                top: row_cursor as f32 * line_h,
            });
            row_cursor += 1;
        });
    }
    if lines.is_empty() {
        lines.push(InlineLine {
            range: 0..0,
            x: 0.0,
            top: 0.0,
        });
    }
    if !matches!(align, Align::None | Align::Left) {
        for line in &mut lines {
            let w = measure_range(&measure, &spans, &text, line.range.clone());
            line.x = match align {
                Align::Center => ((width - w) * 0.5).max(0.0),
                Align::Right => (width - w).max(0.0),
                _ => 0.0,
            };
        }
    }
    let metrics = fonts.metrics(base_font);
    let glyph_h = (metrics.ascent + metrics.descent).ceil();
    let baseline = baseline_in(&metrics, line_h);
    let glyph_top = (line_h - glyph_h) * 0.5;
    let height = lines.len().max(1) as f32 * line_h;
    InlineLayout {
        text,
        spans,
        lines,
        height,
        font_size: size,
        line_h,
        baseline,
        glyph_top,
        glyph_h,
    }
}
