//! 编辑页行内富文本绘制：对齐预览 `inline_text::paint`（背景/高亮按字形框、文本按
//! `baseline - own_baseline`、删除线在 x-height 中部、链接默认无下划线）；表格单元格
//! 传入水平裁剪区间按字形手工截断（cpui Painter 无公开裁剪 API）。

use cpui::{Color, Corners, Font, FontSystem, Painter, Path, Rect, StrokeStyle};

use crate::preview::document_theme::DocumentColors;

use super::find;
use super::layout::{self, Line, StyleSpan};
use super::layout_inline::span_piece;
use super::paint_code;

/// 行盒度量（主文本/preview 文本共用）。
#[derive(Clone, Copy)]
pub(super) struct LineBox {
    pub(super) line_h: f32,
    pub(super) baseline: f32,
    pub(super) glyph_top: f32,
    pub(super) glyph_h: f32,
}

fn clip_rect(rect: Rect, clip: Option<(f32, f32)>) -> Option<Rect> {
    let Some((left, right)) = clip else {
        return Some(rect);
    };
    let x1 = rect.x.max(left);
    let x2 = (rect.x + rect.w).min(right);
    (x2 > x1).then(|| Rect::new(x1, rect.y, x2 - x1, rect.h))
}

/// 绘制一段文字并返回其宽度；有裁剪区间时只画完全落在区间内的字形（不溢出视口）。
#[allow(clippy::too_many_arguments)]
fn paint_text(
    p: &mut Painter<'_>,
    measure: &dyn Fn(Font, &str) -> f32,
    text: &str,
    lo: usize,
    hi: usize,
    font: Font,
    x: f32,
    y: f32,
    color: Color,
    clip: Option<(f32, f32)>,
) -> f32 {
    let slice = &text[lo..hi];
    if slice.is_empty() {
        return 0.0;
    }
    let width = measure(font, slice);
    let Some((cl, cr)) = clip else {
        paint_code::paint_slice(p, text, lo, hi, font, (x, y), color);
        return width;
    };
    if x >= cr || x + width <= cl {
        return width;
    }
    if x >= cl && x + width <= cr {
        paint_code::paint_slice(p, text, lo, hi, font, (x, y), color);
        return width;
    }
    let mut cursor = x;
    for (rel, ch) in slice.char_indices() {
        let end = rel + ch.len_utf8();
        let piece = &slice[rel..end];
        let w = measure(font, piece);
        if cursor >= cl && cursor + w <= cr + 0.01 {
            paint_code::paint_slice(p, piece, 0, piece.len(), font, (cursor, y), color);
        }
        cursor += w;
    }
    width
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_styled(
    p: &mut Painter<'_>,
    text: &str,
    spans: &[StyleSpan],
    lines: &[Line],
    text_left: f32,
    content_top: f32,
    line_box: LineBox,
    visible: (f32, f32),
    selection: Option<&std::ops::Range<usize>>,
    selection_color: Color,
    highlights: find::Highlights<'_>,
    colors: &DocumentColors,
    fonts: &FontSystem,
    clip: Option<(f32, f32)>,
) {
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    for line in lines {
        let line_y = content_top + line.top;
        if line_y + line_box.line_h < visible.0 || line_y > visible.1 {
            continue;
        }
        let line_left = text_left + line.x;
        if let Some((_, cr)) = clip
            && line_left >= cr
        {
            continue;
        }
        if !highlights.marks.is_empty() {
            find::paint_line_highlights(
                p,
                highlights.marks,
                highlights.current,
                &measure,
                spans,
                text,
                line,
                line_left,
                line_y,
                line_box.line_h,
                clip,
            );
        }
        if let Some(selected) = selection {
            let lo = selected.start.max(line.range.start).min(line.range.end);
            let hi = selected.end.min(line.range.end).max(line.range.start);
            if lo < hi {
                let x1 = layout::measure_range(&measure, spans, text, line.range.start..lo);
                let x2 = layout::measure_range(&measure, spans, text, line.range.start..hi);
                let rect = Rect::new(line_left + x1, line_y, (x2 - x1).max(1.0), line_box.line_h);
                if let Some(rect) = clip_rect(rect, clip) {
                    p.rect(rect, selection_color);
                }
            }
        }
        let mut x = line_left;
        for span in layout::spans_in_range(spans, line.range.clone()) {
            if span.hidden {
                continue;
            }
            let lo = line.range.start.max(span.range.start);
            let hi = line.range.end.min(span.range.end);
            if lo >= hi {
                continue;
            }
            if let Some(text_value) = &span.object_text {
                let ty = line_y + line_box.baseline - span.own_baseline + span.shift;
                let w = paint_text(
                    p,
                    &measure,
                    text_value,
                    0,
                    text_value.len(),
                    span.font,
                    x,
                    ty,
                    span.color,
                    clip,
                );
                x += w;
                continue;
            }
            if let Some(object) = &span.object {
                if object.is_break() {
                    continue;
                }
                let label = layout::object_label(object);
                let width = fonts.measure(span.font, &label) + layout::OBJECT_PAD;
                let chip = Rect::new(x, line_y + 1.0, width, (line_box.line_h - 2.0).max(1.0));
                if let Some(chip) = clip_rect(chip, clip) {
                    p.rounded(chip, 4.0, colors.inline_fill);
                }
                let ty = line_y + line_box.baseline - span.own_baseline;
                let _ = paint_text(
                    p,
                    &measure,
                    &label,
                    0,
                    label.len(),
                    span.font,
                    x + layout::OBJECT_PAD * 0.5,
                    ty,
                    colors.inline_text,
                    clip,
                );
                if span.strike {
                    let thickness = (span.font.size / 14.0).max(1.0);
                    let sy = line_y + line_box.baseline - span.x_height * 0.5 - thickness * 0.5;
                    let rect = Rect::new(x, sy, width, thickness);
                    if let Some(rect) = clip_rect(rect, clip) {
                        p.rect(rect, span.color);
                    }
                }
                x += width;
                continue;
            }
            let slice = &text[lo..hi];
            if slice.is_empty() {
                continue;
            }
            let (lead, w, trail) = span_piece(&measure, span, text, lo, hi);
            if let Some(bg) = span.bg {
                let radius = span.bg_radius.min(line_box.glyph_h * 0.5).max(0.0);
                let corners = Corners {
                    top_left: if lo == span.range.start { radius } else { 0.0 },
                    top_right: if hi == span.range.end { radius } else { 0.0 },
                    bottom_right: if hi == span.range.end { radius } else { 0.0 },
                    bottom_left: if lo == span.range.start { radius } else { 0.0 },
                };
                let rect = Rect::new(
                    x,
                    line_y + line_box.glyph_top,
                    lead + w + trail,
                    line_box.glyph_h,
                );
                if let Some(rect) = clip_rect(rect, clip) {
                    p.rounded(rect, corners, bg);
                    if let Some((border, width)) = span.border {
                        let mut path = Path::new();
                        path.rounded_rect(rect, corners);
                        p.stroke_path(&path, StrokeStyle::new(width), border);
                    }
                }
            }
            let text_x = x + lead;
            let text_y = line_y + line_box.baseline - span.own_baseline + span.shift;
            let drawn = paint_text(
                p, &measure, text, lo, hi, span.font, text_x, text_y, span.color, clip,
            );
            let painted_w = if clip.is_none() { drawn } else { w };
            if span.strike {
                let thickness = (span.font.size / 14.0).max(1.0);
                let sy =
                    line_y + line_box.baseline + span.shift - span.x_height * 0.5 - thickness * 0.5;
                let rect = Rect::new(text_x, sy, painted_w, thickness);
                if let Some(rect) = clip_rect(rect, clip) {
                    p.rect(rect, span.color);
                }
            }
            x += lead + w + trail;
        }
    }
}
