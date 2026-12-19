//! 富编辑页自绘：可见块裁剪、Callout 卡片/引用竖线/表格网格、行内 runs（与预览
//! `inline_text` 同口径的基线/背景/删除线）、列表标记、代码卡、预览区、光标/IME。
use super::geometry;
use super::image;
use super::layout::{self, BlockLayout};
use super::layout_inline::font_box;
use super::paint_inline::{self, LineBox};
use super::{RichEditorState, find, paint_code, paint_table};
use crate::preview::document_theme::ReadingStyle;
use aimio_richtext::PlacePath;
use cpui::{Color, Font, FontSystem, LineCap, LineJoin, Painter, Path, Rect, StrokeStyle};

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
    now_ms: u64,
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
        // 表格单元格：按所属表格视口横向偏移/裁剪；完全在视口外的单元格不绘制。
        let (table_off, clip) = if block.table.is_some() {
            match state.tables.get(&block.own_id) {
                Some(table) => {
                    let view_left = col_x + table.x;
                    let view_right = view_left + table.viewport_w;
                    let off = table.offset_x;
                    let cell_left = col_x + layout.card_x - off;
                    let cell_right = cell_left + layout.card_w;
                    if table.viewport_w <= 1.0 || cell_right <= view_left || cell_left >= view_right
                    {
                        continue;
                    }
                    (off, Some((view_left, view_right)))
                }
                None => (0.0, None),
            }
        } else {
            (0.0, None)
        };
        let text_left = col_x + layout.text_x - table_off;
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
            let copied = state
                .copied_code
                .is_some_and(|(id, until)| id == block.own_id && now_ms < until);
            paint_code::paint_card(p, block, layout, origin_y, col_x, style, fonts, copied);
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
                paint_inline::paint_styled(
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
                    clip,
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
            paint_inline::paint_styled(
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
                clip,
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
                        state.col_x - table_off,
                        origin_y,
                        layout,
                        &block.text,
                        caret.offset,
                        &measure,
                    )
                };
                let (cx, cy, line_h) = geom;
                if clip.is_some_and(|(left, right)| cx < left - 1.0 || cx > right + 1.0) {
                    continue;
                }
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
            paint_inline::paint_styled(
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
                None,
            );
        }
        DisplayKind::Code if !layout.preview_lines.is_empty() => {
            let line_box = LineBox {
                line_h: layout.preview_line_h,
                baseline: layout.preview_baseline,
                glyph_top: layout.preview_glyph_top,
                glyph_h: layout.preview_glyph_h,
            };
            paint_inline::paint_styled(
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
                None,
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
