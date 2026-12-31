//! 源码编辑器绘制：可见视觉行的当前行底、查找匹配、选区、语法着色文本、行号，以及光标与 IME。
//! 全部按内容坐标（canvas 原点 = 内容顶部）绘制，滚动由外层容器平移与裁剪。

use std::ops::Range;

use aimio_markdown::document::SourceSelection;
use cpui::{Color, Font, Painter, Rect};

use crate::editor::find_replace::FindState;
use crate::editor::layout::{Layout, PAD_TOP, VisualLine};
use crate::editor::model::EditorState;
use crate::editor::view::{GUTTER_GAP, ViewMetrics};
use crate::preview::document_theme::{self, FIND_HIGHLIGHT_CURRENT, SyntaxColors};
use crate::preview::highlight::Token;

/// 与排版共用同一量测口径（Phase-29 D4：`aimio_editor::width_of`）。
fn width_of(p: &Painter<'_>, face: Font, cell: f32, text: &str) -> f32 {
    aimio_editor::width_of(text, cell, &|s| p.measure(face, s))
}

/// 绘制一段文本；Tab 扩为空格，与 `width_of` 的四空格宽度一致。
fn draw_slice(p: &mut Painter<'_>, face: Font, x: f32, y: f32, slice: &str, color: Color) {
    if slice.contains('\t') {
        p.text(face, (x, y), slice.replace('\t', "    "), color);
    } else {
        p.text(face, (x, y), slice, color);
    }
}

/// 光标逻辑锚点（内容坐标，不含预编辑）：与绘制同一测量口径，供视图层在 `Ui` 上推进平滑光标。
pub(crate) fn caret_target(
    layout: &Layout,
    text: &str,
    caret: usize,
    view: &ViewMetrics,
    measure: &dyn Fn(&str) -> f32,
) -> (f32, f32) {
    let (offset_x, row) = layout.caret_x(text, caret, view.cell, measure);
    (
        view.text_left + offset_x,
        PAD_TOP + row as f32 * view.line_h + view.caret_dy,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_editor(
    p: &mut Painter<'_>,
    text: &str,
    state: &EditorState,
    source_selection: SourceSelection,
    find: &FindState,
    view: &ViewMetrics,
    is_dark: bool,
    caret: Option<(f32, f32)>,
) {
    let Some(layout) = state.layout.as_ref() else {
        return;
    };
    let (canvas_w, _) = p.size();
    if canvas_w <= 0.0 || layout.lines.is_empty() {
        return;
    }
    let colors = document_theme::colors(is_dark);
    let theme = *p.theme();
    let current_logical = layout.lines[layout.row_of(source_selection.caret)].logical;
    let current_line_bg = colors.text.alpha(0.045);
    let match_bg = FIND_HIGHLIGHT_CURRENT.alpha(0.22);
    let selection = source_selection.range();
    let has_selection = !source_selection.is_empty();
    let visible = layout.visible(view.offset, view.view_h);
    for row in visible {
        let line = &layout.lines[row];
        let y = PAD_TOP + row as f32 * view.line_h;
        let text_y = y + view.text_dy;
        if line.logical == current_logical {
            p.rect(Rect::new(0.0, y, canvas_w, view.line_h), current_line_bg);
        }
        if line.end > line.start {
            // 查找匹配：只扫与本视觉行相交的命中（matches 升序）。
            let from = find
                .matches
                .partition_point(|range| range.end <= line.start);
            for (index, range) in find.matches.iter().enumerate().skip(from) {
                if range.start >= line.end {
                    break;
                }
                let color = if index == find.current {
                    FIND_HIGHLIGHT_CURRENT
                } else {
                    match_bg
                };
                paint_range_bg(p, text, line, range, view, y, color);
            }
            if has_selection {
                paint_range_bg(p, text, line, &selection, view, y, theme.selection);
            }
        }
        let tokens = state.highlights.line_tokens(line.logical);
        paint_line_text(
            p,
            text,
            layout,
            line,
            tokens,
            &colors.syntax,
            view,
            text_y,
            colors.text,
        );
        if line.first {
            let number = (line.logical + 1).to_string();
            let x = crate::editor::layout::PAD_X + view.gutter_w
                - GUTTER_GAP
                - width_of(p, view.face, view.cell, &number);
            let color = if line.logical == current_logical {
                colors.text
            } else {
                colors.code_line_number
            };
            p.text(view.face, (x, text_y), number, color);
        }
    }
    paint_caret(
        p,
        text,
        layout,
        source_selection.caret,
        view,
        colors.text,
        colors.caption,
        caret,
    );
}

fn paint_range_bg(
    p: &mut Painter<'_>,
    text: &str,
    line: &VisualLine,
    range: &Range<usize>,
    view: &ViewMetrics,
    y: f32,
    color: Color,
) {
    if line.end <= line.start || range.end <= line.start || range.start >= line.end {
        return;
    }
    let start = range.start.max(line.start);
    let end = range.end.min(line.end);
    if start >= end {
        return;
    }
    let dx = width_of(p, view.face, view.cell, &text[line.start..start]);
    let w = width_of(p, view.face, view.cell, &text[start..end]);
    p.rect(Rect::new(view.text_left + dx, y, w, view.line_h), color);
}

#[allow(clippy::too_many_arguments)]
fn paint_line_text(
    p: &mut Painter<'_>,
    text: &str,
    layout: &Layout,
    line: &VisualLine,
    tokens: &[Token],
    syntax: &SyntaxColors,
    view: &ViewMetrics,
    y: f32,
    base: Color,
) {
    if line.start >= line.end {
        return;
    }
    let line_start = layout.line_start(line.logical);
    let line_end_byte = line.end;
    let mut at = line.start;
    let x_at = |byte: usize, p: &Painter<'_>| {
        let end = byte.clamp(line.start, line_end_byte);
        view.text_left
            + aimio_editor::width_of(&text[line.start..end], view.cell, &|s| {
                p.measure(view.face, s)
            })
    };
    for token in tokens {
        let ts = line_start + token.start;
        let te = line_start + token.end;
        if te <= at || ts >= line.end || te <= line.start {
            continue;
        }
        let s = ts.max(at).min(line.end);
        let e = te.min(line.end).max(s);
        if s > at {
            let x = x_at(at, p);
            draw_slice(p, view.face, x, y, &text[at..s], base);
        }
        if e > s {
            let x = x_at(s, p);
            draw_slice(p, view.face, x, y, &text[s..e], syntax.of(token.kind));
        }
        at = e.max(at);
        if at >= line.end {
            break;
        }
    }
    if at < line.end {
        let x = x_at(at, p);
        draw_slice(p, view.face, x, y, &text[at..line.end], base);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_caret(
    p: &mut Painter<'_>,
    text: &str,
    layout: &Layout,
    caret_byte: usize,
    view: &ViewMetrics,
    caret_color: Color,
    preedit_color: Color,
    smooth: Option<(f32, f32)>,
) {
    // `p.ime()` 仅在画布本帧聚焦时返回 Some；旧的 `state.focused` 在每帧开头重置，
    // 绘制先于输入处理，读它会永远隐藏光标与 IME 定位。
    let Some(ime) = p.ime() else {
        return;
    };
    let measure = |s: &str| p.measure(view.face, s);
    let (cx, cy) = caret_target(layout, text, caret_byte, view, &measure);
    let (mut caret_x, mut caret_y) = smooth.unwrap_or((cx, cy));
    let preedit = ime.preedit();
    let mut ime_x = cx;
    if !preedit.is_empty() {
        let text_y = cy - view.caret_dy + view.text_dy;
        p.text(view.face, (cx, text_y), preedit, preedit_color);
        let w = aimio_editor::width_of(preedit, view.cell, &|s| p.measure(view.face, s));
        let underline_y = text_y + view.caret_h - 1.5;
        p.line((cx, underline_y), (cx + w, underline_y), 1.0, preedit_color);
        caret_x = cx + w;
        caret_y = cy;
        ime_x = cx + w;
    }
    if view.caret_visible {
        p.rect(Rect::new(caret_x, caret_y, 2.0, view.caret_h), caret_color);
    }
    p.ime_caret(Rect::new(ime_x, cy, 2.0, view.caret_h));
}
