//! 编辑显示态行内排版基础（Phase-12 M4b，自 app `richtext/layout_inline.rs` 迁入核心并去 cpui）：
//! 模型偏移样式 spans、UAX#14 折行（复用核心 `typeset::wrap::wrap_styled`）、行内对象占位宽度、
//! 行盒基线、命中与范围度量（度量以闭包注入，便于核心/测试共用）。

use std::ops::Range;

use crate::document::InlineObject;
use crate::ports::TextEngine;
use crate::render::colors::DocumentColors;
use crate::render::typography::Typography;
use crate::scene::{Color, FontMetrics, FontSpec as Font};
use crate::typeset::inline_html::{HtmlCounters, consume_html_tags};
use crate::typeset::text::TextEngineExt;
use crate::typeset::wrap::wrap_styled;

use super::display::DisplayBlock;

pub const OBJECT_PAD: f32 = 8.0;

/// 与预览 `inline_text::layout::Span` 对齐的样式片段（`range` 按展示文本字节；
/// 隐藏态下展示文本 = 模型文本；标记 span 的 `range` 指向标记字符、`model` 为空区间）。
#[derive(Clone)]
pub struct StyleSpan {
    pub range: Range<usize>,
    /// 对应模型文本字节范围（标记 span / 合成 span 为空区间）。
    pub model: Range<usize>,
    pub font: Font,
    pub color: Color,
    /// 背景（行内代码 `inline_fill` / 高亮 `highlight_bg`）。
    pub bg: Option<Color>,
    pub bg_radius: f32,
    /// 文本首尾水平内边距（行内代码 4z；预览 `Span.pad`）。
    pub pad_x: f32,
    pub strike: bool,
    /// 行内对象元数据（仅对象 run；覆盖单个 `U+FFFC`）。
    pub object: Option<InlineObject>,
    /// 对象显示文本覆盖（脚注引用显示为上标编号而非 `[^id]` 胶囊）。
    pub object_text: Option<String>,
    /// 基线垂直偏移（脚注引用上标 `-0.35em`）。
    pub shift: f32,
    /// 键帽边框（行内 HTML `<kbd>`）。
    pub border: Option<(Color, f32)>,
    /// 零宽隐藏片段（行内 HTML `<kbd>/<sub>/<sup>` 开闭标签本身）。
    pub hidden: bool,
    /// `Painter::text` 自身的基线偏移（对齐预览 `Span.own_baseline`）。
    pub own_baseline: f32,
    pub x_height: f32,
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
    own_baseline: f32,
    x_height: f32,
) -> StyleSpan {
    StyleSpan {
        model: range.clone(),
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
        own_baseline,
        x_height,
    }
}

#[derive(Clone)]
pub struct Line {
    pub range: Range<usize>,
    pub top: f32,
    /// 行左缘相对文本左缘的偏移（表格单元格按列对齐；其余为 0）。
    pub x: f32,
    /// 源行号（按 `\n`/硬换行分段；代码块行号列用）。
    pub source_line: usize,
}

impl Line {
    pub(crate) fn empty() -> Self {
        Self {
            range: 0..0,
            top: 0.0,
            x: 0.0,
            source_line: 0,
        }
    }
}

/// 预览同一口径的行盒基线：字形视觉居中于行高。
pub fn baseline_in(metrics: &FontMetrics, line: f32) -> f32 {
    match metrics.cap_height > 0.0 {
        true => (line + metrics.cap_height) / 2.0,
        false => (line - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent,
    }
}

/// 给定字体的 `own_baseline`（`Painter::text` 口径）与 x-height。
pub fn font_box(engine: &dyn TextEngine, font: Font) -> (f32, f32) {
    let metrics = engine.font_metrics(font);
    let own = baseline_in(&metrics, metrics.ascent + metrics.descent);
    (own, metrics.x_height)
}

/// 文本行盒内 `Painter::text` 顶坐标（`line_top + baseline - own_baseline`）。
pub fn line_text_top(engine: &dyn TextEngine, font: Font, line_top: f32, line_h: f32) -> f32 {
    let metrics = engine.font_metrics(font);
    line_top + baseline_in(&metrics, line_h) - font_box(engine, font).0
}

/// 行内对象在画布里的胶囊标签（原子对象占一个字节字符但显示为可读文本）。
pub fn object_label(object: &InlineObject) -> String {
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
pub(super) fn span_object_width(measure: &dyn Fn(Font, &str) -> f32, span: &StyleSpan) -> f32 {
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
pub fn text_spans(
    engine: &dyn TextEngine,
    block: &DisplayBlock,
    base_font: Font,
    size: f32,
    base_color: Color,
    typo: &Typography,
    colors: &DocumentColors,
    strike_all: bool,
) -> Vec<StyleSpan> {
    let z = (size / 16.0).max(0.01);
    let len = block.text.len();
    let mut spans: Vec<StyleSpan> = Vec::new();
    if len == 0 {
        return spans;
    }
    let metrics_of = |font: Font| font_box(engine, font);
    let mut html = HtmlCounters::default();
    if block.runs.is_empty() {
        let (own, xh) = metrics_of(base_font);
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
            own,
            xh,
        ));
        return spans;
    }
    let mut cursor = 0usize;
    let plain = |range: Range<usize>, spans: &mut Vec<StyleSpan>| {
        if !range.is_empty() {
            let (own, xh) = metrics_of(base_font);
            spans.push(make_span(
                range, base_font, base_color, None, 0.0, 0.0, strike_all, None, None, 0.0, None,
                false, own, xh,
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
                        let (own, xh) = metrics_of(base_font);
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
                            own,
                            xh,
                        ));
                        cursor = end.max(cursor);
                        continue;
                    }
                }
                if let InlineObject::FootnoteRef { identifier, .. } = object
                    && let Some(number) = block.footnote_refs.get(identifier)
                {
                    let font = Font::ui(size * 0.72);
                    let (own, xh) = metrics_of(font);
                    spans.push(make_span(
                        start..end,
                        font,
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
                        own,
                        xh,
                    ));
                    cursor = end.max(cursor);
                    continue;
                }
                let (own, xh) = metrics_of(base_font);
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
                    own,
                    xh,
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
                font = font.weight(typo.bold_weight);
            }
            if marks.italic {
                font = font.italic();
            }
            if kbd {
                font.size = base_font.size * 0.84;
                font.weight = font.weight.max(500);
            }
            if sub || sup {
                font.size = base_font.size * 0.72;
            }
            let color = if kbd || marks.code {
                colors.inline_text
            } else if marks.link.is_some() {
                colors.link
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
            let (own, xh) = metrics_of(font);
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
                own,
                xh,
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

/// 折行（UAX#14、全角标点挤压、行首禁则、超宽字素拆分）；按 `\n` 与硬换行对象分段。
pub fn wrap_text(
    engine: &dyn TextEngine,
    text: &str,
    spans: &[StyleSpan],
    width: f32,
    line_h: f32,
) -> Vec<Line> {
    let measure = |font: Font, s: &str| engine.width(font, s);
    let width = width.max(1.0);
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
        let row_cursor = lines.len();
        let width_of = |a: usize, b: usize| {
            let lo = base + a.min(slice.len());
            let hi = base + b.min(slice.len());
            if let Some(font) = mono_font {
                return measure(font, &text[lo.min(hi)..hi]);
            }
            measure_range(&measure, spans, text, lo..hi)
        };
        let mut row = 0usize;
        wrap_styled(slice, width, &width_of, |range| {
            lines.push(Line {
                range: base + range.start..base + range.end,
                top: (row_cursor + row) as f32 * line_h,
                x: 0.0,
                source_line,
            });
            row += 1;
        });
    }
    if lines.is_empty() {
        lines.push(Line::empty());
    }
    // 行 top 按跨段累计行号统一重算（保持旧实现逐行 +line_h）。
    for (index, line) in lines.iter_mut().enumerate() {
        line.top = index as f32 * line_h;
    }
    lines
}

pub use super::inline_query::{
    align_lines, first_span_index, font_at, hit_line, line_for_offset, measure_range, span_piece,
    spans_in_range,
};
