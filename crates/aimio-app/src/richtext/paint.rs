//! 富编辑页自绘：可见块裁剪、文本 runs、选区、引用竖线、列表标记、代码卡片、
//! 光标/IME 预编辑（预编辑画在光标处并 `ime_caret` 定位候选窗）。

use cpui::{Color, Font, Painter, Rect};

use aimio_richtext::{OBJECT_CHAR, PlacePath};

use crate::preview::document_theme::ReadingStyle;

use super::RichEditorState;
use super::display::{DisplayKind, Marker};
use super::geometry;
use super::layout::{self, BlockLayout};

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(
    p: &mut Painter<'_>,
    state: &RichEditorState,
    style: &ReadingStyle,
    selection_color: Color,
    ink: Color,
    background: Color,
    caret_visible: bool,
) {
    let typo = style.typo;
    let colors = style.colors;
    let visible_top = state.view_offset;
    let visible_bottom = state.view_offset + state.view_h.max(1.0);
    let col_x = state.col_x;
    for (index, block) in state.blocks.iter().enumerate() {
        let Some(cached) = state.cache.get(&block.key) else {
            continue;
        };
        let layout = &cached.layout;
        let Some(&origin_y) = state.ys.get(index) else {
            continue;
        };
        if origin_y + layout.height < visible_top {
            continue;
        }
        if origin_y > visible_bottom {
            break;
        }
        let content_top = origin_y + layout.top_pad;
        let text_left = col_x + layout.text_x;
        // 引用竖线：按引用层数逐层画（列表/嵌套引用同列）。
        for depth in 0..block.quote_depth {
            let x = col_x + depth as f32 * (typo.quote.bar_width + typo.quote.gap);
            let bar_h = (layout.height - typo.block_gap * 0.5).max(layout.line_h);
            p.rounded(
                Rect::new(x, origin_y + 2.0, typo.quote.bar_width, bar_h),
                typo.quote.bar_width / 2.0,
                colors.quote_border,
            );
        }
        match block.kind {
            DisplayKind::ThematicBreak => {
                let y = origin_y + layout.top_pad;
                p.line(
                    (col_x + layout.text_x, y),
                    (col_x + state.col_w, y),
                    1.0,
                    colors.divider,
                );
                continue;
            }
            DisplayKind::Code if layout.card => {
                let card_top = origin_y + layout.top_pad - layout.card_pad_y;
                let rect = Rect::new(
                    col_x + layout.card_x,
                    card_top,
                    layout.card_w,
                    layout.content_h + layout.card_pad_y * 2.0,
                );
                p.rounded(rect, typo.code.radius, colors.code_border);
                let inner = Rect::new(
                    rect.x + 1.0,
                    rect.y + 1.0,
                    (rect.w - 2.0).max(0.0),
                    (rect.h - 2.0).max(0.0),
                );
                p.rounded(inner, (typo.code.radius - 1.0).max(0.0), colors.code_fill);
            }
            _ => {}
        }
        if let Some(marker) = &block.marker {
            paint_marker(p, marker, text_left, content_top, layout, style, background);
        }
        let selection = geometry::block_selection(state, index);
        paint_lines(
            p,
            block,
            layout,
            text_left,
            content_top,
            selection.as_ref(),
            selection_color,
            &colors,
        );
        if let Some(editor) = state.editor.as_ref()
            && state.focused
            && block.editable
        {
            let caret = &editor.selection.caret;
            let empty_doc = editor.doc.blocks.is_empty();
            let owns = (caret.block == block.id && caret.path == block.path)
                || (empty_doc && caret.block == 0 && block.path == PlacePath::Text);
            if owns {
                let fallback = Font::ui(layout.font_size);
                let font = layout::font_at(&layout.spans, caret.offset, fallback);
                let geom = {
                    let measure = |font: Font, text: &str| p.measure(font, text);
                    geometry::caret_geom_in_block(
                        state.col_x,
                        origin_y,
                        layout,
                        &block.text,
                        caret.offset,
                        &measure,
                    )
                };
                let (cx, cy, line_h) = geom;
                let mut caret_x = cx;
                let preedit = p
                    .ime()
                    .map(|ime| ime.preedit().to_owned())
                    .unwrap_or_default();
                if !preedit.is_empty() {
                    let muted = colors.caption;
                    p.text(font, (cx, cy), &preedit, muted);
                    let width = p.measure(font, &preedit);
                    let underline = cy + line_h - 1.5;
                    p.line((cx, underline), (cx + width, underline), 1.0, muted);
                    caret_x = cx + width;
                }
                p.ime_caret(Rect::new(caret_x, cy, 2.0, line_h));
                if caret_visible {
                    p.rect(Rect::new(caret_x, cy, 2.0, line_h), ink);
                }
            }
        }
    }
}

fn paint_marker(
    p: &mut Painter<'_>,
    marker: &Marker,
    text_left: f32,
    content_top: f32,
    layout: &BlockLayout,
    style: &ReadingStyle,
    background: Color,
) {
    let typo = style.typo;
    let colors = style.colors;
    match marker {
        Marker::Bullet { depth } => {
            let cx = text_left - 10.0;
            let cy = content_top + layout.line_h * 0.5;
            let r = (typo.list.dot_size * 0.5).max(1.5);
            if depth.is_multiple_of(3) {
                p.rect(Rect::new(cx - r, cy - r, r * 2.0, r * 2.0), colors.marker);
            } else {
                p.rounded(
                    Rect::new(cx - r, cy - r, r * 2.0, r * 2.0),
                    r,
                    colors.marker,
                );
            }
        }
        Marker::Number { label, .. } => {
            let font = Font::ui(typo.list.marker_size);
            let width = p.measure(font, label);
            p.text(
                font,
                (text_left - typo.list.marker_right - width, content_top),
                label,
                colors.text,
            );
        }
        Marker::Task { checked, .. } => {
            let size = 14.0 * (typo.body.size / 16.0).max(0.75);
            let x = text_left - 20.0;
            let y = content_top + (layout.line_h - size) * 0.5;
            let border = if *checked {
                colors.task_done
            } else {
                colors.task_border
            };
            p.rounded(Rect::new(x, y, size, size), 3.0, border);
            let inner = Rect::new(x + 1.5, y + 1.5, size - 3.0, size - 3.0);
            p.rounded(inner, 1.8, background);
            if *checked {
                let c = colors.text;
                p.line(
                    (x + size * 0.24, y + size * 0.52),
                    (x + size * 0.44, y + size * 0.72),
                    1.6,
                    c,
                );
                p.line(
                    (x + size * 0.44, y + size * 0.72),
                    (x + size * 0.78, y + size * 0.30),
                    1.6,
                    c,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_lines(
    p: &mut Painter<'_>,
    block: &super::display::DisplayBlock,
    layout: &BlockLayout,
    text_left: f32,
    content_top: f32,
    selection: Option<&std::ops::Range<usize>>,
    selection_color: Color,
    colors: &crate::preview::document_theme::DocumentColors,
) {
    for line in &layout.lines {
        let line_y = content_top + line.top;
        if let Some(selected) = selection {
            let lo = selected.start.max(line.range.start).min(line.range.end);
            let hi = selected.end.min(line.range.end).max(line.range.start);
            if lo < hi {
                let (x1, x2) = {
                    let measure = |font: Font, text: &str| p.measure(font, text);
                    (
                        layout::measure_range(
                            &measure,
                            &layout.spans,
                            &block.text,
                            line.range.start..lo,
                        ),
                        layout::measure_range(
                            &measure,
                            &layout.spans,
                            &block.text,
                            line.range.start..hi,
                        ),
                    )
                };
                p.rect(
                    Rect::new(text_left + x1, line_y, (x2 - x1).max(1.0), layout.line_h),
                    selection_color,
                );
            }
        }
        let mut x = text_left;
        for span in &layout.spans {
            let lo = line.range.start.max(span.range.start);
            let hi = line.range.end.min(span.range.end);
            if lo >= hi {
                continue;
            }
            let slice = &block.text[lo..hi];
            let width = p.measure(span.font, slice);
            if span.code_bg {
                let pad = 2.0;
                p.rounded(
                    Rect::new(
                        x - pad,
                        line_y + 1.0,
                        width + pad * 2.0,
                        (layout.line_h - 2.0).max(1.0),
                    ),
                    3.0,
                    colors.inline_fill,
                );
            } else if span.highlight {
                p.rounded(
                    Rect::new(
                        x - 1.0,
                        line_y + 1.0,
                        width + 2.0,
                        (layout.line_h - 2.0).max(1.0),
                    ),
                    2.0,
                    colors.highlight_bg,
                );
            }
            paint_slice(p, &block.text, lo, hi, span.font, (x, line_y), span.color);
            if span.strike {
                let mid = line_y + layout.line_h * 0.56;
                p.line((x, mid), (x + width, mid), 1.0, span.color);
            }
            if span.link {
                let under = line_y + layout.line_h - 4.0;
                p.line((x, under), (x + width, under), 1.0, span.color);
            }
            x += width;
        }
    }
}

/// 绘一段文本；行内对象 `U+FFFC` 画成一个小方块占位（对象编辑顺延 W4）。
fn paint_slice(
    p: &mut Painter<'_>,
    text: &str,
    lo: usize,
    hi: usize,
    font: Font,
    at: (f32, f32),
    color: Color,
) {
    let slice = &text[lo..hi];
    if !slice.contains(OBJECT_CHAR) {
        p.text(font, at, slice, color);
        return;
    }
    let mut x = at.0;
    let mut chunk_start = 0usize;
    for (index, ch) in slice.char_indices() {
        if ch == OBJECT_CHAR {
            if chunk_start < index {
                let chunk = &slice[chunk_start..index];
                p.text(font, (x, at.1), chunk, color);
                x += p.measure(font, chunk);
            }
            let glyph = "■";
            p.text(font, (x, at.1), glyph, color);
            x += p.measure(font, glyph);
            chunk_start = index + ch.len_utf8();
        }
    }
    if chunk_start < slice.len() {
        p.text(font, (x, at.1), &slice[chunk_start..], color);
    }
}
