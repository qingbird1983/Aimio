//! 富编辑页自绘：可见块裁剪、文本 runs、选区、引用竖线、列表标记、代码卡片、
//! 光标/IME 预编辑（预编辑画在光标处并 `ime_caret` 定位候选窗）。

use cpui::{Color, Font, FontSystem, Painter, Rect};

use aimio_richtext::{OBJECT_CHAR, PlacePath};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::highlight::{language_label, resolve_fence};

use super::RichEditorState;
use super::display::{DisplayKind, Marker, SourceKind};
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
    fonts: &FontSystem,
) {
    let typo = style.typo;
    let colors = style.colors;
    let visible_top = state.view_offset;
    let visible_bottom = state.view_offset + state.view_h.max(1.0);
    let col_x = state.col_x;
    // 视口上方块只二分跳过（大文档 1MB 时避免每帧从 0 遍历）；多取一格防高块跨界。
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
        if block.kind == DisplayKind::ThematicBreak {
            let y = origin_y + layout.top_pad;
            p.line(
                (col_x + layout.text_x, y),
                (col_x + state.col_w, y),
                1.0,
                colors.divider,
            );
            continue;
        }
        if let Some(meta) = &block.table {
            let x = col_x + layout.card_x;
            let y = origin_y;
            let w = layout.card_w;
            let h = layout.cell_h.max(1.0);
            if meta.header {
                p.rect(Rect::new(x, y, w, h), colors.table_header);
            }
            for (a, b) in [
                ((x, y), (x + w, y)),
                ((x, y + h), (x + w, y + h)),
                ((x, y), (x, y + h)),
                ((x + w, y), (x + w, y + h)),
            ] {
                p.line(a, b, 1.0, colors.table_line);
            }
        }
        if layout.card && block.table.is_none() {
            let header_h = if block.kind == DisplayKind::Code {
                typo.code.header_height
            } else {
                0.0
            };
            let card_top = origin_y + layout.top_pad - layout.card_pad_y - header_h;
            let rect = Rect::new(
                col_x + layout.card_x,
                card_top,
                layout.card_w,
                layout.content_h + layout.card_pad_y * 2.0 + header_h,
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
        if block.kind == DisplayKind::Code {
            let header_h = typo.code.header_height;
            let divider_y = origin_y + header_h;
            p.line(
                (col_x + layout.card_x, divider_y),
                (col_x + layout.card_x + layout.card_w, divider_y),
                1.0,
                colors.code_header_divider,
            );
            let label = if block
                .code_lang
                .as_deref()
                .is_some_and(|lang| lang.trim().eq_ignore_ascii_case("mermaid"))
            {
                "Mermaid".to_owned()
            } else {
                let language = block.code_lang.as_deref().and_then(resolve_fence);
                language_label(block.code_lang.as_deref(), language)
            };
            let header_font = Font::ui(typo.code.header_size);
            p.text(
                header_font,
                (
                    col_x + layout.card_x + 14.0 * (typo.body.size / 16.0).max(0.75),
                    origin_y + (header_h - typo.code.header_size * 1.4).max(0.0) * 0.5,
                ),
                label,
                colors.code_header_ink,
            );
        }
        if let Some(marker) = &block.marker {
            paint_marker(p, marker, text_left, content_top, layout, style, background);
        }
        let selection = geometry::block_selection(state, index);
        if let Some(img) = &layout.image {
            super::image::paint_image(p, state, block, img, origin_y, col_x, style, fonts);
        } else {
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
        }
        if matches!(block.kind, DisplayKind::Source(SourceKind::Html))
            && !layout.preview_lines.is_empty()
        {
            let preview_left = col_x + layout.card_x + 2.0;
            let preview_top = origin_y + layout.preview_top;
            for line in &layout.preview_lines {
                let mut x = preview_left;
                let line_y = preview_top + line.top;
                for span in &layout.preview_spans {
                    let lo = line.range.start.max(span.range.start);
                    let hi = line.range.end.min(span.range.end);
                    if lo >= hi {
                        continue;
                    }
                    let slice = &layout.preview_text[lo..hi];
                    let width = p.measure(span.font, slice);
                    p.text(span.font, (x, line_y), slice, span.color);
                    x += width;
                }
            }
        }
        match block.kind {
            DisplayKind::Source(SourceKind::Math) if layout.preview_h > 0.0 => {
                let spec = style.typo.math;
                let mut caches = state.preview.borrow_mut();
                if let Some(math) = caches.math.layout(
                    &block.text,
                    true,
                    spec.display_size,
                    style.colors.text,
                    fonts,
                ) {
                    let origin_x =
                        col_x + layout.card_x + ((layout.card_w - math.w).max(0.0)) * 0.5;
                    let baseline = origin_y + layout.preview_top + spec.pad_y + math.asc;
                    crate::preview::math::draw_box(p, &math, origin_x, baseline, fonts);
                }
            }
            DisplayKind::Code if layout.preview_h > 0.0 && layout.card => {
                let mut caches = state.preview.borrow_mut();
                if let Some(diagram) = crate::preview::mermaid::layout_preview(
                    &mut caches.mermaid,
                    &block.text,
                    style,
                    layout.card_w,
                    background,
                    fonts,
                ) {
                    let (width, _) = diagram.canvas_size();
                    let origin_x = col_x + layout.card_x + ((layout.card_w - width).max(0.0)) * 0.5;
                    let origin_y = origin_y + layout.preview_top;
                    crate::preview::mermaid::draw_layout_at(p, &diagram, origin_x, origin_y, fonts);
                }
            }
            _ => {}
        }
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
            let (x, y, size) =
                geometry::task_box(text_left, content_top, layout.line_h, typo.body.size);
            let z = (typo.body.size / 16.0).max(0.75);
            let radius = 4.0 * z;
            if *checked {
                // 对齐预览：已勾选 = 实心 link 色圆角框 + 背景色勾。
                p.rounded(Rect::new(x, y, size, size), radius, colors.link);
                p.stroke_path(
                    &{
                        let mut path = cpui::Path::new();
                        path.move_to(x + size * 0.26, y + size * 0.52)
                            .line_to(x + size * 0.43, y + size * 0.68)
                            .line_to(x + size * 0.74, y + size * 0.34);
                        path
                    },
                    cpui::StrokeStyle::new(1.75 * z),
                    background,
                );
            } else {
                let width = 1.5 * z;
                p.rounded(Rect::new(x, y, size, size), radius, colors.task_border);
                let inner = Rect::new(
                    x + width,
                    y + width,
                    (size - width * 2.0).max(0.0),
                    (size - width * 2.0).max(0.0),
                );
                p.rounded(inner, (radius - width).max(0.0), background);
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
        let line_left = text_left + line.x;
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
                    Rect::new(line_left + x1, line_y, (x2 - x1).max(1.0), layout.line_h),
                    selection_color,
                );
            }
        }
        let mut x = line_left;
        for span in &layout.spans {
            let lo = line.range.start.max(span.range.start);
            let hi = line.range.end.min(span.range.end);
            if lo >= hi {
                continue;
            }
            if let Some(object) = &span.object {
                if object.is_break() {
                    continue;
                }
                let label = layout::object_label(object);
                let width = p.measure(span.font, &label) + layout::OBJECT_PAD;
                let chip = Rect::new(x, line_y + 1.0, width, (layout.line_h - 2.0).max(1.0));
                p.rounded(chip, 4.0, colors.inline_fill);
                p.text(
                    span.font,
                    (x + layout::OBJECT_PAD * 0.5, line_y),
                    label,
                    colors.inline_text,
                );
                if span.strike {
                    let mid = line_y + layout.line_h * 0.56;
                    p.line((x, mid), (x + width, mid), 1.0, span.color);
                }
                if span.link {
                    let under = line_y + layout.line_h - 4.0;
                    p.line((x, under), (x + width, under), 1.0, span.color);
                }
                x += width;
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
