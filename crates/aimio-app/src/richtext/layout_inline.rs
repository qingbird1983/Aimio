//! 行内布局基础：样式 spans、UAX#14 折行、行内对象占位宽度与命中。
//!
//! 从 `layout.rs` 拆出（单文件 ≤600）：`layout.rs` 负责块布局与缓存，本模块只处理行内。

use std::ops::Range;

use aimio_richtext::{InlineObject, OBJECT_CHAR};
use cpui::{Color, Font, FontSystem};
use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;
use unicode_segmentation::UnicodeSegmentation;

use crate::preview::document_theme::{DocumentColors, Typography};

use super::display::DisplayBlock;

const BREAKS: icu_segmenter::LineSegmenterBorrowed<'static> =
    LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default());

pub(crate) const OBJECT_PAD: f32 = 8.0;

#[derive(Clone)]
pub(crate) struct StyleSpan {
    pub(crate) range: Range<usize>,
    pub(crate) font: Font,
    pub(crate) color: Color,
    pub(crate) code_bg: bool,
    pub(crate) highlight: bool,
    pub(crate) strike: bool,
    pub(crate) link: bool,
    /// 行内对象元数据（仅对象 run；覆盖单个 `U+FFFC`）。
    pub(crate) object: Option<InlineObject>,
}

#[derive(Clone)]
pub(crate) struct Line {
    pub(crate) range: Range<usize>,
    pub(crate) top: f32,
    /// 行左缘相对文本左缘的偏移（表格单元格按列对齐；其余为 0）。
    pub(crate) x: f32,
}

/// 按列对齐把每行在 `inner_w` 内水平偏移（Center/Right；Left/None 保持 0）。
pub(crate) fn align_lines(
    fonts: &FontSystem,
    lines: &mut [Line],
    spans: &[StyleSpan],
    text: &str,
    inner_w: f32,
    align: aimio_richtext::Align,
) {
    if matches!(
        align,
        aimio_richtext::Align::None | aimio_richtext::Align::Left
    ) {
        return;
    }
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    for line in lines {
        let w = measure_range(&measure, spans, text, line.range.clone());
        line.x = match align {
            aimio_richtext::Align::Center => ((inner_w - w) * 0.5).max(0.0),
            aimio_richtext::Align::Right => (inner_w - w).max(0.0),
            _ => 0.0,
        };
    }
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

pub(crate) fn object_width(
    measure: &dyn Fn(Font, &str) -> f32,
    font: Font,
    object: &InlineObject,
) -> f32 {
    if object.is_break() {
        0.0
    } else {
        measure(font, &object_label(object)) + OBJECT_PAD
    }
}

pub(crate) fn text_spans(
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
        object: None,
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
            if let Some(object) = &marks.inline {
                spans.push(StyleSpan {
                    range: start..end,
                    font: base_font,
                    color: base_color,
                    code_bg: false,
                    highlight: false,
                    strike: false,
                    link: false,
                    object: Some(object.clone()),
                });
                cursor = end.max(cursor);
                continue;
            }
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
                object: None,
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

fn text_segments(text: &str, spans: &[StyleSpan]) -> Vec<Range<usize>> {
    let mut breaks: Vec<usize> = spans
        .iter()
        .filter(|span| span.object.as_ref().is_some_and(InlineObject::is_break))
        .map(|span| span.range.start)
        .collect();
    breaks.sort_unstable();
    let mut out = Vec::new();
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        if ch == '\n' || breaks.binary_search(&index).is_ok() {
            out.push(start..index);
            start = index + ch.len_utf8();
        }
    }
    out.push(start..text.len());
    out
}

/// 贪心折行（UAX#14 断行单元；超宽单元按字素拆分）；按 `\n` 与硬换行对象分段。
pub(crate) fn wrap_text(
    fonts: &FontSystem,
    text: &str,
    spans: &[StyleSpan],
    width: f32,
    line_h: f32,
) -> Vec<Line> {
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    let width = width.max(1.0);
    let mut lines: Vec<Line> = Vec::new();
    for segment in text_segments(text, spans) {
        let base = segment.start;
        let para = &text[segment.clone()];
        let end = segment.end;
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
                            x: 0.0,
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
                    x: 0.0,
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
            x: 0.0,
        });
    }
    if lines.is_empty() {
        lines.push(Line {
            range: 0..0,
            top: 0.0,
            x: 0.0,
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
        if lo >= hi {
            continue;
        }
        if let Some(object) = &span.object
            && lo == span.range.start
            && hi == span.range.end
        {
            width += object_width(measure, span.font, object);
            continue;
        }
        if text.is_char_boundary(lo) && text.is_char_boundary(hi) {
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
    if lines.is_empty() {
        // 大文档降级下光标块可能尚未真实排版（空 lines）：返回零行占位，下一帧重排。
        static EMPTY: Line = Line {
            range: 0..0,
            top: 0.0,
            x: 0.0,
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
        let object = spans
            .iter()
            .find(|span| span.range.contains(&offset))
            .and_then(|span| span.object.as_ref());
        let mut buf = [0u8; 4];
        let w = match object {
            Some(object) if ch == OBJECT_CHAR && !object.is_break() => {
                fonts.measure(font, &object_label(object)) + OBJECT_PAD
            }
            _ => fonts.measure(font, ch.encode_utf8(&mut buf)),
        };
        if x < acc + w / 2.0 {
            break;
        }
        acc += w;
        offset += ch.len_utf8();
    }
    offset.clamp(line.range.start.min(text.len()), end)
}
