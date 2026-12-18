//! 富编辑页排版与几何：块折行（UAX#14）、行内样式 spans、行/块几何、命中与光标。
//!
//! 布局按 `(叶身份, 内容修订, 列宽)` 缓存（见 `RichEditorState.cache`）；只重排改动块。
//! 字体/字号/行高/亮暗变化时由渲染入口清空缓存。

use std::ops::Range;

use cpui::{Color, Font, FontSystem, FontWeight};
use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use unicode_segmentation::UnicodeSegmentation;

use crate::preview::document_theme::{DocumentColors, ReadingStyle, Typography};

use super::RichEditorState;
use super::display::{DisplayBlock, DisplayKind};

const BREAKS: icu_segmenter::LineSegmenterBorrowed<'static> =
    LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default());

#[derive(Clone)]
pub(crate) struct StyleSpan {
    pub(crate) range: Range<usize>,
    pub(crate) font: Font,
    pub(crate) color: Color,
    pub(crate) code_bg: bool,
    pub(crate) highlight: bool,
    pub(crate) strike: bool,
    pub(crate) link: bool,
}

#[derive(Clone)]
pub(crate) struct Line {
    pub(crate) range: Range<usize>,
    pub(crate) top: f32,
}

#[derive(Clone)]
pub(crate) struct BlockLayout {
    /// 含块间间距的总高。
    pub(crate) height: f32,
    /// 内容顶相对块顶（标题上间距/代码卡内边距）。
    pub(crate) top_pad: f32,
    /// 文本左缘相对正文列左（引用/列表缩进 + 卡片内边距）。
    pub(crate) text_x: f32,
    /// 文本内容总高（不含 top_pad/间距）。
    pub(crate) content_h: f32,
    pub(crate) font_size: f32,
    pub(crate) line_h: f32,
    pub(crate) spans: Vec<StyleSpan>,
    pub(crate) lines: Vec<Line>,
    pub(crate) card: bool,
    pub(crate) card_x: f32,
    pub(crate) card_w: f32,
    pub(crate) card_pad_y: f32,
}

pub(crate) struct CachedLayout {
    pub(crate) rev: u64,
    pub(crate) width: f32,
    pub(crate) layout: BlockLayout,
}

/// 确保每个展示项的布局已缓存，并累计各块顶坐标（`ys`）与内容总高。
pub(crate) fn ensure_layout(
    state: &mut RichEditorState,
    fonts: &FontSystem,
    style: &ReadingStyle,
    width: f32,
) {
    let count = state.blocks.len();
    for index in 0..count {
        let block = &state.blocks[index];
        let fresh = state
            .cache
            .get(&block.key)
            .is_some_and(|cached| cached.rev == block.rev && (cached.width - width).abs() < 0.01);
        if fresh {
            continue;
        }
        let layout = layout_block(block, index == 0, fonts, style, width);
        state.cache.insert(
            block.key,
            CachedLayout {
                rev: block.rev,
                width,
                layout,
            },
        );
    }
    state.ys.clear();
    state.ys.reserve(count);
    let mut y = 0.0;
    for block in &state.blocks {
        state.ys.push(y);
        y += state
            .cache
            .get(&block.key)
            .map_or(0.0, |cached| cached.layout.height);
    }
    state.content_h = y;
}

fn layout_block(
    block: &DisplayBlock,
    first: bool,
    fonts: &FontSystem,
    style: &ReadingStyle,
    width: f32,
) -> BlockLayout {
    let typo = style.typo;
    let colors = style.colors;
    let quote_indent = block.quote_depth as f32 * (typo.quote.bar_width + typo.quote.gap);
    let list_indent = block.list_depth as f32 * typo.list.indent;
    let base_x = quote_indent + list_indent;
    let gap = typo.block_gap;
    match block.kind {
        DisplayKind::Paragraph => {
            let size = typo.body.size;
            let line_h = typo.body.line_height;
            let base_color = if block.quote_depth > 0 {
                colors.caption
            } else {
                colors.text
            };
            let spans = text_spans(block, Font::ui(size), size, base_color, &typo, &colors);
            let inner_w = (width - base_x).max(40.0);
            let lines = wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            BlockLayout {
                height: content_h + gap,
                top_pad: 0.0,
                text_x: base_x,
                content_h,
                font_size: size,
                line_h,
                spans,
                lines,
                card: false,
                card_x: 0.0,
                card_w: 0.0,
                card_pad_y: 0.0,
            }
        }
        DisplayKind::Heading(level) => {
            let spec = typo.heading_at(level.clamp(1, 6), first);
            let size = spec.size;
            let line_h = spec.line_height;
            let base_color = if block.quote_depth > 0 {
                colors.caption
            } else {
                colors.text
            };
            let base_font = Font::ui(size).weight(FontWeight(typo.heading_weight));
            let spans = text_spans(block, base_font, size, base_color, &typo, &colors);
            let inner_w = (width - base_x).max(40.0);
            let lines = wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            BlockLayout {
                height: spec.top + content_h + spec.bottom,
                top_pad: spec.top,
                text_x: base_x,
                content_h,
                font_size: size,
                line_h,
                spans,
                lines,
                card: false,
                card_x: 0.0,
                card_w: 0.0,
                card_pad_y: 0.0,
            }
        }
        DisplayKind::Code => {
            let z = (typo.body.size / 16.0).max(0.75);
            let size = typo.code.size;
            let line_h = typo.code.line_height;
            let pad_x = 14.0 * z;
            let pad_y = 12.0 * z;
            let card_x = base_x;
            let card_w = (width - base_x).max(40.0);
            let text_x = base_x + pad_x;
            let spans = vec![StyleSpan {
                range: 0..block.text.len(),
                font: Font::mono(size),
                color: colors.code_text,
                code_bg: false,
                highlight: false,
                strike: false,
                link: false,
            }];
            let inner_w = (width - text_x - pad_x).max(40.0);
            let lines = wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            BlockLayout {
                height: pad_y * 2.0 + content_h + gap,
                top_pad: pad_y,
                text_x,
                content_h,
                font_size: size,
                line_h,
                spans,
                lines,
                card: true,
                card_x,
                card_w,
                card_pad_y: pad_y,
            }
        }
        DisplayKind::Raw => {
            let size = typo.code.size * 0.95;
            let line_h = typo.code.line_height;
            let spans = if block.text.is_empty() {
                Vec::new()
            } else {
                vec![StyleSpan {
                    range: 0..block.text.len(),
                    font: Font::mono(size),
                    color: colors.caption,
                    code_bg: false,
                    highlight: false,
                    strike: false,
                    link: false,
                }]
            };
            let text_x = base_x + 2.0;
            let inner_w = (width - text_x - 4.0).max(40.0);
            let lines = wrap_text(fonts, &block.text, &spans, inner_w, line_h);
            let content_h = lines.len().max(1) as f32 * line_h;
            BlockLayout {
                height: content_h + gap,
                top_pad: 2.0,
                text_x,
                content_h,
                font_size: size,
                line_h,
                spans,
                lines,
                card: false,
                card_x: 0.0,
                card_w: 0.0,
                card_pad_y: 0.0,
            }
        }
        DisplayKind::ThematicBreak => BlockLayout {
            height: 24.0 + gap,
            top_pad: 12.0,
            text_x: base_x,
            content_h: 0.0,
            font_size: typo.body.size,
            line_h: 24.0,
            spans: Vec::new(),
            lines: Vec::new(),
            card: false,
            card_x: 0.0,
            card_w: 0.0,
            card_pad_y: 0.0,
        },
    }
}

fn text_spans(
    block: &DisplayBlock,
    base_font: Font,
    size: f32,
    base_color: Color,
    typo: &Typography,
    colors: &DocumentColors,
) -> Vec<StyleSpan> {
    let len = block.text.len();
    let mut spans: Vec<StyleSpan> = Vec::new();
    if len == 0 {
        return spans;
    }
    let plain = |range: Range<usize>| StyleSpan {
        range,
        font: base_font,
        color: base_color,
        code_bg: false,
        highlight: false,
        strike: false,
        link: false,
    };
    if block.runs.is_empty() {
        spans.push(plain(0..len));
        return spans;
    }
    let mut cursor = 0usize;
    for run in &block.runs {
        let start = run.range.start.min(len).max(cursor);
        let end = run.range.end.min(len).max(start);
        if start > cursor {
            spans.push(plain(cursor..start));
        }
        if end > start {
            let marks = &run.marks;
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
            } else if marks.delete {
                colors.caption
            } else {
                base_color
            };
            spans.push(StyleSpan {
                range: start..end,
                font,
                color,
                code_bg: marks.code,
                highlight: marks.highlight && !marks.code,
                strike: marks.delete,
                link: marks.link.is_some(),
            });
        }
        cursor = end.max(cursor);
    }
    if cursor < len {
        spans.push(plain(cursor..len));
    }
    spans
}

fn trim_ws(text: &str, range: Range<usize>) -> Range<usize> {
    let slice = &text[range.clone()];
    let trimmed = slice.trim_end_matches([' ', '\t', '\r']);
    range.start..range.start + trimmed.len()
}

/// 贪心折行（UAX#14 断行单元；超宽单元按字素拆分）；按 `\n` 硬分行。
fn wrap_text(
    fonts: &FontSystem,
    text: &str,
    spans: &[StyleSpan],
    width: f32,
    line_h: f32,
) -> Vec<Line> {
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    let width = width.max(1.0);
    let mut lines: Vec<Line> = Vec::new();
    let mut base = 0usize;
    for para in text.split('\n') {
        let end = base + para.len();
        let mut line_start = base;
        let mut row_cursor = lines.len();
        let mut unit_start = 0usize;
        let mut x = 0.0f32;
        let mut has_ink = false;
        for at in BREAKS.segment_str(para).filter(|&at| at > 0) {
            let unit = unit_start..at.min(para.len());
            let abs = base + unit.start..base + unit.end;
            let w = measure_range(&measure, spans, text, abs.clone());
            let ink = !text[abs.clone()].trim().is_empty();
            if !has_ink && w > width && unit.len() > 1 {
                let mut at_abs = base + unit.start;
                for g in para[unit.clone()].graphemes(true) {
                    let g_range = at_abs..at_abs + g.len();
                    let gw = measure_range(&measure, spans, text, g_range.clone());
                    let visible = !g.trim().is_empty();
                    if has_ink && visible && x + gw > width {
                        lines.push(Line {
                            range: trim_ws(text, line_start..at_abs),
                            top: row_cursor as f32 * line_h,
                        });
                        row_cursor += 1;
                        line_start = at_abs;
                        x = 0.0;
                        has_ink = false;
                    }
                    x += gw;
                    has_ink |= visible;
                    at_abs += g.len();
                }
                unit_start = at;
                continue;
            }
            if has_ink && x + w > width {
                lines.push(Line {
                    range: trim_ws(text, line_start..base + unit.start),
                    top: row_cursor as f32 * line_h,
                });
                row_cursor += 1;
                line_start = base + unit.start;
                x = 0.0;
                has_ink = false;
            }
            x += w;
            has_ink |= ink;
            unit_start = at;
        }
        lines.push(Line {
            range: trim_ws(text, line_start..end),
            top: row_cursor as f32 * line_h,
        });
        base = end + 1;
    }
    if lines.is_empty() {
        lines.push(Line {
            range: 0..0,
            top: 0.0,
        });
    }
    lines
}

pub(crate) fn measure_range(
    measure: &dyn Fn(Font, &str) -> f32,
    spans: &[StyleSpan],
    text: &str,
    range: Range<usize>,
) -> f32 {
    let start = range.start.min(text.len());
    let end = range.end.min(text.len()).max(start);
    let mut width = 0.0;
    for span in spans {
        let lo = start.max(span.range.start);
        let hi = end.min(span.range.end);
        if lo < hi && text.is_char_boundary(lo) && text.is_char_boundary(hi) {
            width += measure(span.font, &text[lo..hi]);
        }
    }
    width
}

pub(crate) fn font_at(spans: &[StyleSpan], offset: usize, fallback: Font) -> Font {
    spans
        .iter()
        .find(|span| span.range.contains(&offset))
        .or_else(|| spans.last())
        .map_or(fallback, |span| span.font)
}

pub(crate) fn line_for_offset(lines: &[Line], offset: usize) -> (usize, &Line) {
    for (index, line) in lines.iter().enumerate() {
        if offset <= line.range.end {
            return (index, line);
        }
    }
    let last = lines.len().saturating_sub(1);
    (last, &lines[last])
}

/// 命中一条行内位置：`x` 为相对文本左缘的局部坐标 → 字节偏移。
pub(crate) fn hit_line(
    fonts: &FontSystem,
    text: &str,
    spans: &[StyleSpan],
    line: &Line,
    x: f32,
) -> usize {
    let fallback = Font::ui(14.0);
    let mut acc = 0.0f32;
    let mut offset = line.range.start.min(text.len());
    let end = line.range.end.min(text.len());
    for ch in text[offset..end].chars() {
        let font = font_at(spans, offset, fallback);
        let mut buf = [0u8; 4];
        let w = fonts.measure(font, ch.encode_utf8(&mut buf));
        if x < acc + w / 2.0 {
            break;
        }
        acc += w;
        offset += ch.len_utf8();
    }
    offset.clamp(line.range.start.min(text.len()), end)
}
