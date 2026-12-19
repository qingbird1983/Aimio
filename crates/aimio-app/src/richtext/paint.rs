//! 富编辑页自绘：可见块裁剪、Callout 卡片/引用竖线/表格网格、行内 runs（与预览
//! `inline_text` 同口径的基线/背景/删除线）、列表标记、代码卡、预览区、光标/IME。
use super::geometry;
use super::image;
use super::layout::{self, BlockLayout, Line, StyleSpan};
use super::layout_inline::font_box;
use super::layout_inline::span_piece;
use super::{RichEditorState, find, paint_code, paint_table};
use crate::preview::document_theme::{DocumentColors, ReadingStyle};
use aimio_richtext::PlacePath;
use cpui::{Color, Corners, Font, FontSystem, LineCap, LineJoin, Painter, Path, Rect, StrokeStyle};
use std::ops::Range;
/// 行盒度量（主文本/preview 文本共用）。
#[derive(Clone, Copy)]
struct LineBox {
    line_h: f32,
    baseline: f32,
    glyph_top: f32,
    glyph_h: f32,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(
    p: &mut Painter<'_>,
    state: &RichEditorState,
    style: &ReadingStyle,
    selection_color: Color,
    ink: Color,
    background: Color,
    caret_visible: bool,
    fonts: &FontSystem,
) {
    let typo = style.typo;
    let colors = style.colors;
    let visible_top = state.view_offset;
    let visible_bottom = state.view_offset + state.view_h.max(1.0);
    let col_x = state.col_x;
    // 1) Callout 卡片底/边框/图标；2) 普通引用竖线；3) 表格网格（均在文本之下）。
    paint_callouts(p, state, style, visible_top, visible_bottom, col_x);
    for bar in &state.quote_bars {
        if bar.y + bar.h < visible_top || bar.y > visible_bottom {
            continue;
        }
        let x = col_x + bar.depth as f32 * (typo.quote.bar_width + typo.quote.gap);
        p.rounded(
            Rect::new(x, bar.y, typo.quote.bar_width, bar.h.max(1.0)),
            typo.quote.bar_width * 0.5,
            colors.quote_border,
        );
    }
    paint_table::paint_tables(p, state, style, visible_top, visible_bottom, col_x);
    // 视口上方块只二分跳过（大文档避免每帧从 0 遍历）；多取一格防高块跨界。
    let start = state
        .ys
        .partition_point(|&top| top < visible_top)
        .saturating_sub(1);
    for (index, block) in state.blocks.iter().enumerate().skip(start) {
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
        if block.kind == super::display::DisplayKind::ThematicBreak {
            let y = origin_y + layout.top_pad;
            p.line(
                (text_left, y),
                (text_left + layout.inner_w, y),
                1.0,
                colors.divider,
            );
            continue;
        }
        if layout.card {
            paint_code::paint_card(p, block, layout, origin_y, col_x, style, fonts);
        }
        if block.kind == super::display::DisplayKind::Frontmatter {
            let z = typo.body.size / 16.0;
            let cx = col_x + layout.text_x - 26.0 * z;
            let cy = content_top + layout.line_h * 0.5;
            p.line(
                (cx - 3.0 * z, cy - 5.0 * z),
                (cx + 2.0 * z, cy),
                1.5 * z,
                colors.caption,
            );
            p.line(
                (cx + 2.0 * z, cy),
                (cx - 3.0 * z, cy + 5.0 * z),
                1.5 * z,
                colors.caption,
            );
        }
        if let Some(marker) = &block.marker {
            paint_marker(
                p,
                marker,
                text_left,
                content_top,
                layout,
                style,
                background,
                fonts,
            );
        }
        let selection = geometry::block_selection(state, index);
        let highlights = find::Highlights {
            marks: state.find.marks_for(block.id, &block.path),
            current: state.find.current,
        };
        if let Some(img) = &layout.image {
            // 可编辑图片源码块：源码文本在上方卡片内，图片预览在下方；旧行内图片独占块只画预览。
            if block.kind == super::display::DisplayKind::Source(super::display::SourceKind::Image)
            {
                let line_box = LineBox {
                    line_h: layout.line_h,
                    baseline: layout.baseline,
                    glyph_top: layout.glyph_top,
                    glyph_h: layout.glyph_h,
                };
                paint_styled(
                    p,
                    &block.text,
                    &layout.spans,
                    &layout.lines,
                    text_left,
                    content_top,
                    line_box,
                    (visible_top, visible_bottom),
                    selection.as_ref(),
                    selection_color,
                    highlights,
                    &colors,
                    fonts,
                );
            }
            image::paint_image(p, state, block, img, origin_y, col_x, style, fonts);
        } else {
            let line_box = LineBox {
                line_h: layout.line_h,
                baseline: layout.baseline,
                glyph_top: layout.glyph_top,
                glyph_h: layout.glyph_h,
            };
            paint_styled(
                p,
                &block.text,
                &layout.spans,
                &layout.lines,
                text_left,
                content_top,
                line_box,
                (visible_top, visible_bottom),
                selection.as_ref(),
                selection_color,
                highlights,
                &colors,
                fonts,
            );
        }
        paint_preview(
            p,
            state,
            block,
            layout,
            origin_y,
            col_x,
            (visible_top, visible_bottom),
            style,
            fonts,
            selection_color,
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
                    let own = font_box(fonts, font).0;
                    let ty = cy + layout.baseline - own;
                    p.text(font, (cx, ty), &preedit, muted);
                    let width = p.measure(font, &preedit);
                    let underline = ty + font.size + 2.0;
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
#[allow(clippy::too_many_arguments)]
fn paint_callouts(
    p: &mut Painter<'_>,
    state: &RichEditorState,
    style: &ReadingStyle,
    visible_top: f32,
    visible_bottom: f32,
    col_x: f32,
) {
    let z = style.typo.body.size / 16.0;
    for callout in &state.callouts {
        if callout.y + callout.h < visible_top || callout.y > visible_bottom {
            continue;
        }
        let tone = crate::preview::document_theme::callout_tone(callout.kind, style.colors.is_dark);
        let x = col_x + callout.x;
        let rect = Rect::new(x, callout.y, callout.w, callout.h);
        let radius = 8.0 * z;
        p.rounded(rect, radius, tone.fill);
        let mut path = Path::new();
        path.rounded_rect(rect, radius);
        p.stroke_path(&path, StrokeStyle::new(1.0), tone.border);
        p.icon(
            crate::preview::callout::icon(callout.kind),
            Rect::new(
                x + 16.0 * z + 3.0 * z,
                callout.y + 16.0 * z + 3.0 * z,
                18.0 * z,
                18.0 * z,
            ),
            tone.ink,
        );
    }
}
#[allow(clippy::too_many_arguments)]
fn paint_preview(
    p: &mut Painter<'_>,
    state: &RichEditorState,
    block: &super::display::DisplayBlock,
    layout: &BlockLayout,
    origin_y: f32,
    col_x: f32,
    visible: (f32, f32),
    style: &ReadingStyle,
    fonts: &FontSystem,
    selection_color: Color,
) {
    use super::display::{DisplayKind, SourceKind};
    let typo = style.typo;
    match block.kind {
        DisplayKind::Source(SourceKind::Math) if layout.preview_h > 0.0 => {
            let spec = typo.math;
            let mut caches = state.preview.borrow_mut();
            if let Some(math) = caches.math.layout(
                &block.text,
                true,
                spec.display_size,
                style.colors.text,
                fonts,
            ) {
                let origin_x = col_x + layout.card_x + ((layout.card_w - math.w).max(0.0)) * 0.5;
                let baseline = origin_y + layout.preview_top + spec.pad_y + math.asc;
                crate::preview::math::draw_box(p, &math, origin_x, baseline, fonts);
            }
        }
        DisplayKind::Source(SourceKind::Html) if !layout.preview_lines.is_empty() => {
            let line_box = LineBox {
                line_h: layout.preview_line_h,
                baseline: layout.preview_baseline,
                glyph_top: layout.preview_glyph_top,
                glyph_h: layout.preview_glyph_h,
            };
            paint_styled(
                p,
                &layout.preview_text,
                &layout.preview_spans,
                &layout.preview_lines,
                col_x + layout.card_x,
                origin_y + layout.preview_top,
                line_box,
                visible,
                None,
                selection_color,
                find::Highlights {
                    marks: &[],
                    current: 0,
                },
                &style.colors,
                fonts,
            );
        }
        DisplayKind::Code if !layout.preview_lines.is_empty() => {
            let line_box = LineBox {
                line_h: layout.preview_line_h,
                baseline: layout.preview_baseline,
                glyph_top: layout.preview_glyph_top,
                glyph_h: layout.preview_glyph_h,
            };
            paint_styled(
                p,
                &layout.preview_text,
                &layout.preview_spans,
                &layout.preview_lines,
                col_x + layout.card_x,
                origin_y + layout.preview_top,
                line_box,
                visible,
                None,
                selection_color,
                find::Highlights {
                    marks: &[],
                    current: 0,
                },
                &style.colors,
                fonts,
            );
        }
        DisplayKind::Code if layout.preview_h > 0.0 && layout.card => {
            let mut caches = state.preview.borrow_mut();
            if let Some(diagram) = crate::preview::mermaid::layout_preview(
                &mut caches.mermaid,
                &block.text,
                style,
                layout.card_w,
                p.theme().background,
                fonts,
            ) {
                let (width, _) = diagram.canvas_size();
                let pad = 18.0 * (typo.body.size / 16.0);
                let origin_x = col_x + layout.card_x + ((layout.card_w - width).max(0.0)) * 0.5;
                let origin_y = origin_y + layout.preview_top + pad;
                crate::preview::mermaid::draw_layout_at(p, &diagram, origin_x, origin_y, fonts);
            }
        }
        _ => {}
    }
}

/// 行内富文本绘制（主文本与 HTML 纯文本预览共用）：对齐预览 `inline_text::paint`：
/// 背景/高亮按字形框（`glyph_top..glyph_h`）、文本按 `baseline - own_baseline`、
/// 删除线在 x-height 中部、链接默认无下划线（预览仅 hover/focus 显示）。
#[allow(clippy::too_many_arguments)]
fn paint_styled(
    p: &mut Painter<'_>,
    text: &str,
    spans: &[StyleSpan],
    lines: &[Line],
    text_left: f32,
    content_top: f32,
    line_box: LineBox,
    visible: (f32, f32),
    selection: Option<&Range<usize>>,
    selection_color: Color,
    highlights: find::Highlights<'_>,
    colors: &DocumentColors,
    fonts: &FontSystem,
) {
    let measure = |font: Font, s: &str| fonts.measure(font, s);
    for line in lines {
        let line_y = content_top + line.top;
        if line_y + line_box.line_h < visible.0 || line_y > visible.1 {
            continue;
        }
        let line_left = text_left + line.x;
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
            );
        }
        if let Some(selected) = selection {
            let lo = selected.start.max(line.range.start).min(line.range.end);
            let hi = selected.end.min(line.range.end).max(line.range.start);
            if lo < hi {
                let x1 = layout::measure_range(&measure, spans, text, line.range.start..lo);
                let x2 = layout::measure_range(&measure, spans, text, line.range.start..hi);
                p.rect(
                    Rect::new(line_left + x1, line_y, (x2 - x1).max(1.0), line_box.line_h),
                    selection_color,
                );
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
            if let Some(text) = &span.object_text {
                let ty = line_y + line_box.baseline - span.own_baseline + span.shift;
                paint_code::paint_slice(p, text, 0, text.len(), span.font, (x, ty), span.color);
                x += fonts.measure(span.font, text);
                continue;
            }
            if let Some(object) = &span.object {
                if object.is_break() {
                    continue;
                }
                let label = layout::object_label(object);
                let width = fonts.measure(span.font, &label) + layout::OBJECT_PAD;
                let chip = Rect::new(x, line_y + 1.0, width, (line_box.line_h - 2.0).max(1.0));
                p.rounded(chip, 4.0, colors.inline_fill);
                let ty = line_y + line_box.baseline - span.own_baseline;
                p.text(
                    span.font,
                    (x + layout::OBJECT_PAD * 0.5, ty),
                    label,
                    colors.inline_text,
                );
                if span.strike {
                    let thickness = (span.font.size / 14.0).max(1.0);
                    let sy = line_y + line_box.baseline - span.x_height * 0.5 - thickness * 0.5;
                    p.rect(Rect::new(x, sy, width, thickness), span.color);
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
                p.rounded(rect, corners, bg);
                if let Some((border, width)) = span.border {
                    let mut path = Path::new();
                    path.rounded_rect(rect, corners);
                    p.stroke_path(&path, StrokeStyle::new(width), border);
                }
            }
            let text_x = x + lead;
            let text_y = line_y + line_box.baseline - span.own_baseline + span.shift;
            paint_code::paint_slice(p, text, lo, hi, span.font, (text_x, text_y), span.color);
            if span.strike {
                let thickness = (span.font.size / 14.0).max(1.0);
                let sy =
                    line_y + line_box.baseline + span.shift - span.x_height * 0.5 - thickness * 0.5;
                p.rect(Rect::new(text_x, sy, w, thickness), span.color);
            }
            x += lead + w + trail;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_marker(
    p: &mut Painter<'_>,
    marker: &super::display::Marker,
    text_left: f32,
    content_top: f32,
    layout: &BlockLayout,
    style: &ReadingStyle,
    background: Color,
    fonts: &FontSystem,
) {
    let typo = style.typo;
    let colors = style.colors;
    match marker {
        super::display::Marker::Bullet { depth } => {
            let size = typo.list.dot_size;
            let cx = text_left - typo.list.marker_offset + size * 0.5;
            let cy = content_top + layout.line_h * 0.5;
            let r = (size * 0.5).max(1.5);
            match depth % 3 {
                1 => p.rounded(
                    Rect::new(cx - r, cy - r, r * 2.0, r * 2.0),
                    r,
                    colors.marker,
                ),
                2 => {
                    let stroke = 1.0f32.max(typo.body.size / 16.0);
                    p.circle(
                        (cx, cy),
                        ((size - stroke) * 0.5).max(0.0),
                        stroke,
                        colors.marker,
                    );
                }
                _ => {
                    let half = typo.list.square_size * 0.5;
                    p.rounded(
                        Rect::new(cx - half, cy - half, half * 2.0, half * 2.0),
                        0.5,
                        colors.marker,
                    );
                }
            }
        }
        super::display::Marker::Number { label, .. } => {
            let font = Font::ui(typo.list.marker_size);
            let width = p.measure(font, label);
            let x = text_left - typo.list.marker_right - width;
            let y = paint_code::line_text_top(fonts, font, content_top, layout.line_h);
            p.text(font, (x, y), label, colors.marker);
        }
        super::display::Marker::Task { checked, .. } => {
            let (x, y, size) = geometry::task_box(
                text_left,
                content_top,
                layout.line_h,
                typo.list.indent,
                typo.body.size,
            );
            let z = (typo.body.size / 16.0).max(0.75);
            let radius = 4.0 * z;
            if *checked {
                p.rounded(Rect::new(x, y, size, size), radius, colors.link);
                let mut check = Path::new();
                check
                    .move_to(x + size * 0.26, y + size * 0.52)
                    .line_to(x + size * 0.43, y + size * 0.68)
                    .line_to(x + size * 0.74, y + size * 0.34);
                p.stroke_path(
                    &check,
                    StrokeStyle::new(1.75 * z)
                        .cap(LineCap::Round)
                        .join(LineJoin::Round),
                    Color::hex(0xffffffff),
                );
            } else {
                let stroke = 1f32.max(z);
                let inset = stroke * 0.5;
                let mut outline = Path::new();
                outline.rounded_rect(
                    Rect::new(
                        x + inset,
                        y + inset,
                        (size - stroke).max(0.0),
                        (size - stroke).max(0.0),
                    ),
                    (radius - inset).max(0.0),
                );
                p.stroke_path(
                    &outline,
                    StrokeStyle::new(stroke).join(LineJoin::Round),
                    colors.task_border,
                );
                let _ = background;
            }
        }
    }
}
