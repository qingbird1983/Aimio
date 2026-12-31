//! 唯一行内排版：富文档叶子 runs/行内对象 → 可绘制片段与折行（Phase-12 W0/W1）。
//!
//! 复用 `preview::inline_text::wrap_styled` 的 UAX#14 断行与标点规则；行盒基线/字形框与
//! 预览/编辑页现行口径一致。字符↔模型映射与样式片段构建见 `inline_spans.rs`。

use std::ops::Range;

use super::text::TextEngineExt;
use crate::document::{BlockId, DocPos, PlacePath};
use crate::ports::TextEngine;
use crate::scene::{Align, Color, FontMetrics, FontSpec as Font};

use super::inline_flat::{FlatInline, FlatNode};
use super::style::RenderStyle;
use super::wrap::wrap_styled;

use super::inline_spans::build_spans;
use super::types::{ModelMap, Span};

#[derive(Clone)]
pub struct InlineLine {
    pub range: Range<usize>,
    /// 行左缘相对文本左缘的偏移（表格对齐/居中时非 0）。
    pub x: f32,
    pub top: f32,
}

#[derive(Clone)]
pub(crate) struct InlineLayout {
    pub(crate) text: String,
    pub(crate) spans: Vec<Span>,
    pub(crate) lines: Vec<InlineLine>,
    pub(crate) height: f32,
    pub(crate) line_h: f32,
    pub(crate) baseline: f32,
    pub(crate) glyph_top: f32,
    pub(crate) glyph_h: f32,
}

/// 一次行内排版的输入叶子：顶层块 ID + 模型路径 + 展平后的行内原子。
pub(crate) struct Leaf<'a> {
    pub(crate) block: BlockId,
    pub(crate) path: &'a PlacePath,
    pub(crate) atoms: &'a [FlatInline],
    pub(crate) media: &'a crate::media::MediaEnv<'a>,
    pub(crate) cell: bool,
    pub(crate) doc: &'a crate::document::RichDoc,
    /// 显式全显（`MarkVisibility::Shown`）；其余模式仅显示 pin / 瞬态 reveal 覆盖的标记。
    pub(crate) shown_all: bool,
    pub(crate) pins: &'a [Range<usize>],
    pub(crate) reveal: &'a [Range<usize>],
    pub(crate) heading_level: Option<u8>,
    /// 标题前缀 `# ` 的整篇源字节区间（固定显隐/光标 reveal 用）。
    pub(crate) heading_prefix: Option<Range<usize>>,
}

/// 空表格单元格（编辑态）占位行：零宽字符 + `Anchor` 映射 + `atom_w` 覆盖单元格内宽，
/// 使其可点击/显示光标；高度 0 不改行高，阅读态不生成。
pub(crate) fn empty_anchor_line(
    engine: &dyn TextEngine,
    block: BlockId,
    path: &PlacePath,
    width: f32,
    size: f32,
    line_h: f32,
) -> InlineLayout {
    let font = Font::ui(size);
    let metrics = engine.font_metrics(font);
    let text = "\u{200b}".to_owned();
    let span = Span {
        range: 0..text.len(),
        model: ModelMap::Anchor(DocPos {
            block,
            path: path.clone(),
            offset: 0,
        }),
        raw_len: text.len(),
        font,
        color: Color::rgba(0.0, 0.0, 0.0, 0.0),
        bg: None,
        bg_radius: 0.0,
        pad_x: 0.0,
        border: None,
        strike: false,
        underline: false,
        link: None,
        hidden: false,
        shift: 0.0,
        x_height: metrics.x_height,
        atom_w: Some(width.max(1.0)),
        math: None,
        math_label: None,
    };
    InlineLayout {
        text: text.clone(),
        spans: vec![span],
        lines: vec![InlineLine {
            range: 0..text.len(),
            x: 0.0,
            top: 0.0,
        }],
        height: 0.0,
        line_h,
        baseline: baseline_in(&metrics, line_h),
        glyph_top: 0.0,
        glyph_h: 0.0,
    }
}

/// 预览同一口径的行盒基线：字形视觉居中于行高。
pub(crate) fn baseline_in(metrics: &FontMetrics, line: f32) -> f32 {
    match metrics.cap_height > 0.0 {
        true => (line + metrics.cap_height) / 2.0,
        false => (line - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent,
    }
}

/// `Painter::text` 口径的字形自身基线（top 坐标到基线的距离）与 x-height。
pub(crate) fn font_box(engine: &dyn TextEngine, font: Font) -> (f32, f32) {
    let metrics = engine.font_metrics(font);
    let own = baseline_in(&metrics, metrics.ascent + metrics.descent);
    (own, metrics.x_height)
}

/// 显示宽度：span 首尾各计 padding（与预览/编辑页 `measure_range` 同口径）。
pub fn measure_range(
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

pub fn first_span_index(spans: &[Span], at: usize) -> usize {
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

pub fn spans_in_range(spans: &[Span], range: Range<usize>) -> &[Span] {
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
    style: &RenderStyle,
    engine: &dyn TextEngine,
    base_font: Font,
    size: f32,
    base_color: Color,
    line_h: f32,
    width: f32,
    first_line_width: Option<f32>,
    strike_all: bool,
    align: Align,
    keep_trailing: bool,
) -> InlineLayout {
    if has_inline_math(leaf.atoms) {
        return super::math_inline::layout(
            leaf, style, engine, base_font, size, base_color, line_h, width, align,
        );
    }
    let (text, spans) = build_spans(leaf, base_font, size, base_color, style, engine, strike_all);
    layout_built(
        text,
        spans,
        engine,
        base_font,
        line_h,
        width,
        first_line_width,
        align,
        keep_trailing,
    )
}

pub(crate) fn has_inline_math(atoms: &[FlatInline]) -> bool {
    atoms
        .iter()
        .any(|atom| matches!(atom.node, FlatNode::Math(_)))
}

/// 代码行排版：按语法 token 分片着色，同时保留字符 → 模型偏移映射。
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_code_line(
    style: &RenderStyle,
    engine: &dyn TextEngine,
    block: BlockId,
    path: &PlacePath,
    chunks: &[(usize, String, Color)],
    size: f32,
    line_h: f32,
    width: f32,
    keep_trailing: bool,
) -> (InlineLayout, Vec<f32>) {
    let base_font = Font::mono(size).weight(style.typo.code_weight);
    let metrics = engine.font_metrics(base_font);
    let x_height = metrics.x_height;
    let mut text = String::new();
    let mut spans: Vec<Span> = Vec::with_capacity(chunks.len());
    let mut widths: Vec<f32> = Vec::with_capacity(chunks.len());
    for (line_offset, chunk, color) in chunks {
        if chunk.is_empty() {
            continue;
        }
        let start = text.len();
        text.push_str(chunk);
        widths.push(engine.width(base_font, chunk));
        let model = ModelMap::Consecutive(DocPos {
            block,
            path: path.clone(),
            offset: *line_offset,
        });
        spans.push(Span {
            range: start..text.len(),
            model,
            raw_len: chunk.len(),
            font: base_font,
            color: *color,
            bg: None,
            bg_radius: 0.0,
            pad_x: 0.0,
            border: None,
            strike: false,
            underline: false,
            link: None,
            hidden: false,
            shift: 0.0,
            x_height,
            atom_w: None,
            math: None,
            math_label: None,
        });
    }
    let width = width.max(1.0);
    if widths.iter().sum::<f32>() <= width {
        // 单行快路径（未超宽）：直接用已测分片宽度成行，免通用折行再测；分片宽度回传供绘制项复用。
        let glyph_h = (metrics.ascent + metrics.descent).ceil();
        let end = if keep_trailing {
            text.len()
        } else {
            text.trim_end_matches([' ', '\t']).len()
        };
        return (
            InlineLayout {
                text,
                spans,
                lines: vec![InlineLine {
                    range: 0..end,
                    x: 0.0,
                    top: 0.0,
                }],
                height: line_h,
                line_h,
                baseline: baseline_in(&metrics, line_h),
                glyph_top: (line_h - glyph_h) * 0.5,
                glyph_h,
            },
            widths,
        );
    }
    let laid = layout_built(
        text,
        spans,
        engine,
        base_font,
        line_h,
        width,
        None,
        Align::Left,
        keep_trailing,
    );
    (laid, Vec::new())
}

#[allow(clippy::too_many_arguments)]
fn layout_built(
    text: String,
    spans: Vec<Span>,
    engine: &dyn TextEngine,
    base_font: Font,
    line_h: f32,
    width: f32,
    first_line_width: Option<f32>,
    align: Align,
    keep_trailing: bool,
) -> InlineLayout {
    let measure = |font: Font, s: &str| engine.width(font, s);
    let width = width.max(1.0);
    let mut lines: Vec<InlineLine> = Vec::new();
    let mut row_cursor = 0usize;
    let mut first_line = true;
    for (segment, _) in segments(&text) {
        let base = segment.start;
        let slice = &text[segment];
        let width_of = |a: usize, b: usize| {
            let lo = base + a.min(slice.len());
            let hi = base + b.min(slice.len());
            measure_range(&measure, &spans, &text, lo.min(hi)..hi)
        };
        let mut segment_lines = 0usize;
        wrap_styled(
            slice,
            width,
            if first_line { first_line_width } else { None },
            &width_of,
            keep_trailing,
            |range| {
                lines.push(InlineLine {
                    range: base + range.start..base + range.end,
                    x: 0.0,
                    top: row_cursor as f32 * line_h,
                });
                row_cursor += 1;
                segment_lines += 1;
            },
        );
        if segment_lines > 0 {
            first_line = false;
        }
    }
    if lines.is_empty() {
        lines.push(InlineLine {
            range: 0..0,
            x: 0.0,
            top: 0.0,
        });
    }
    if !matches!(align, Align::Left) {
        for line in &mut lines {
            let w = measure_range(&measure, &spans, &text, line.range.clone());
            line.x = match align {
                Align::Center => ((width - w) * 0.5).max(0.0),
                Align::Right => (width - w).max(0.0),
                _ => 0.0,
            };
        }
    }
    let metrics = engine.font_metrics(base_font);
    let glyph_h = (metrics.ascent + metrics.descent).ceil();
    let baseline = baseline_in(&metrics, line_h);
    let glyph_top = (line_h - glyph_h) * 0.5;
    let height = lines.len().max(1) as f32 * line_h;
    InlineLayout {
        text,
        spans,
        lines,
        height,
        line_h,
        baseline,
        glyph_top,
        glyph_h,
    }
}
