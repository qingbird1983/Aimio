//! 唯一行内排版：富文档叶子 runs/行内对象 → 可绘制片段与折行（Phase-12 W0/W1）。
//!
//! 复用 `preview::inline_text::wrap_styled` 的 UAX#14 断行与标点规则；行盒基线/字形框与
//! 预览/编辑页现行口径一致。字符↔模型映射与样式片段构建见 `inline_spans.rs`。

use std::ops::Range;

use aimio_richtext::meta::DocMeta;
use aimio_richtext::{Align, BlockId, DocPos, InlineObject, PlacePath, RichText};
use cpui::{Color, Font, FontSystem, Metrics};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::inline_text::wrap_styled;

use super::inline_spans::build_spans;
use super::types::{ModelMap, Span};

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

/// 一次行内排版的输入叶子：顶层块 ID + 模型路径 + 富文本 + 文档元信息。
pub(crate) struct Leaf<'a> {
    pub(crate) block: BlockId,
    pub(crate) path: &'a PlacePath,
    pub(crate) rich: &'a RichText,
    pub(crate) meta: &'a DocMeta,
    pub(crate) math: &'a std::cell::RefCell<crate::preview::math::MathCache>,
    pub(crate) cell: bool,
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
        if let Some(atom) = span.atom_w {
            width += atom;
        } else if text.is_char_boundary(lo) && text.is_char_boundary(hi) {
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
    if has_inline_math(leaf.rich) {
        return super::math_inline::layout(
            leaf, style, fonts, base_font, size, base_color, line_h, width, align,
        );
    }
    let (text, spans) = build_spans(leaf, base_font, size, base_color, style, fonts, strike_all);
    layout_built(text, spans, fonts, base_font, size, line_h, width, align)
}

pub(crate) fn has_inline_math(rich: &RichText) -> bool {
    rich.runs
        .iter()
        .any(|run| matches!(run.marks.inline, Some(InlineObject::Math(_))))
}

/// HTML 片段正文的行内样式（与 `preview::html::Piece` 字段同义；由基座自行排版）。
#[derive(Clone, Default)]
pub(crate) struct PieceMark {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) code: bool,
    pub(crate) kbd: bool,
    pub(crate) sub: bool,
    pub(crate) sup: bool,
    pub(crate) link: Option<String>,
}

/// HTML 块/单元格片段 → 行内排版（合成文字，无模型位置）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_pieces(
    style: &ReadingStyle,
    fonts: &FontSystem,
    pieces: &[(String, PieceMark)],
    size: f32,
    line_h: f32,
    width: f32,
    align: Align,
) -> InlineLayout {
    let typo = &style.typo;
    let colors = style.colors;
    let z = (size / 16.0).max(0.01);
    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::new();
    let base_font = Font::ui(size);
    for (piece_text, mark) in pieces {
        if piece_text.is_empty() {
            continue;
        }
        let mut font = base_font;
        if mark.code {
            font = Font::mono(size * typo.inline_code_ratio);
        }
        if mark.bold {
            font = font.weight(cpui::FontWeight(typo.bold_weight));
        }
        if mark.italic {
            font = font.italic();
        }
        if mark.kbd {
            font.size = size * 0.84;
            font.weight = cpui::FontWeight(if mark.bold { typo.bold_weight } else { 500 });
        }
        if mark.sub || mark.sup {
            font.size = size * 0.72;
        }
        let color = if mark.kbd || mark.code {
            colors.inline_text
        } else if mark.link.is_some() {
            colors.link
        } else {
            colors.text
        };
        let (bg, bg_radius, pad_x, border) = if mark.kbd {
            (
                Some(colors.code_header_fill),
                4.5 * z,
                3.5 * z,
                Some((colors.code_border, 1.0)),
            )
        } else if mark.code {
            (Some(colors.inline_fill), 4.0 * z, 4.0 * z, None)
        } else {
            (None, 0.0, 0.0, None)
        };
        let shift = if mark.sub {
            0.18 * size
        } else if mark.sup {
            -0.35 * size
        } else {
            0.0
        };
        let start = text.len();
        text.push_str(piece_text);
        let (own_baseline, x_height) = font_box(fonts, font);
        spans.push(Span {
            range: start..text.len(),
            model: ModelMap::Synthetic,
            font,
            color,
            bg,
            bg_radius,
            pad_x,
            border,
            strike: false,
            link: mark.link.clone(),
            hidden: false,
            shift,
            own_baseline,
            x_height,
            atom_w: None,
            math: None,
            math_label: None,
        });
    }
    layout_built(text, spans, fonts, base_font, size, line_h, width, align)
}

/// 代码行排版：按语法 token 分片着色，同时保留字符 → 模型偏移映射。
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_code_line(
    _style: &ReadingStyle,
    fonts: &FontSystem,
    leaf: Option<&Leaf<'_>>,
    chunks: &[(usize, String, Color)],
    size: f32,
    line_h: f32,
    width: f32,
) -> InlineLayout {
    let base_font = Font::mono(size);
    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::new();
    for (line_offset, chunk, color) in chunks {
        if chunk.is_empty() {
            continue;
        }
        let start = text.len();
        text.push_str(chunk);
        let model = match leaf {
            Some(leaf) => ModelMap::Consecutive(DocPos {
                block: leaf.block,
                path: leaf.path.clone(),
                offset: *line_offset,
            }),
            None => ModelMap::Synthetic,
        };
        let (own_baseline, x_height) = font_box(fonts, base_font);
        spans.push(Span {
            range: start..text.len(),
            model,
            font: base_font,
            color: *color,
            bg: None,
            bg_radius: 0.0,
            pad_x: 0.0,
            border: None,
            strike: false,
            link: None,
            hidden: false,
            shift: 0.0,
            own_baseline,
            x_height,
            atom_w: None,
            math: None,
            math_label: None,
        });
    }
    layout_built(
        text,
        spans,
        fonts,
        base_font,
        size,
        line_h,
        width,
        Align::Left,
    )
}

#[allow(clippy::too_many_arguments)]
fn layout_built(
    text: String,
    spans: Vec<Span>,
    fonts: &FontSystem,
    base_font: Font,
    size: f32,
    line_h: f32,
    width: f32,
    align: Align,
) -> InlineLayout {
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

#[allow(dead_code)]
fn _keep_imports(_: Option<InlineObject>) {}
