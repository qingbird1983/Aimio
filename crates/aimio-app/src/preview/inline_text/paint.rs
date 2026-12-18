//! 行内富文本绘制：背景/边框、选区、字形、下划线/删除线、省略号与链接悬停下划线。

use std::ops::Range;

use cpui::{Corners, FontSystem, Painter, Path, Rect, StrokeStyle};

use super::layout::Layout;

/// 选区高亮带（布局局部坐标）。
pub(super) struct Band {
    pub(super) rect: Rect,
}

/// 把选区字节范围映射成选区高亮矩形（每片段每行一组）。
pub(super) fn selection_bands(
    fonts: &FontSystem,
    layout: &Layout,
    selected: Range<usize>,
) -> Vec<Band> {
    let mut bands = Vec::new();
    for piece in &layout.pieces {
        let lo = selected.start.max(piece.text.start);
        let hi = selected.end.min(piece.text.end);
        if lo >= hi {
            continue;
        }
        let Some(span) = layout.spans.get(piece.span as usize) else {
            continue;
        };
        let s = &layout.text[piece.text.clone()];
        let rel = (lo - piece.text.start)..(hi - piece.text.start);
        let dir = if piece.rtl {
            cpui::TextDirection::Rtl
        } else {
            layout
                .line_dirs
                .get(piece.row as usize)
                .copied()
                .unwrap_or(cpui::TextDirection::Ltr)
        };
        let row_top = piece.row as f32 * layout.advance;
        let base = piece.x;
        fonts.selection_spans(span.font, s, dir, rel, |x1, x2| {
            let rect = Rect::new(base + x1, row_top, (x2 - x1).max(0.0), layout.line);
            bands.push(Band { rect });
        });
    }
    bands
}

fn row_top(layout: &Layout, row: u32) -> f32 {
    row as f32 * layout.advance
}

/// 画整个段落内容（局部坐标）。
pub(super) fn body(p: &mut Painter<'_>, layout: &Layout, bands: &[Band]) {
    let selection = p.theme().selection;
    let glyph_top = (layout.line - layout.glyphs) / 2.0;

    // 1) run 背景与边框。
    for piece in &layout.pieces {
        let Some(span) = layout.spans.get(piece.span as usize) else {
            continue;
        };
        let Some(bg) = span.background else {
            continue;
        };
        let top = row_top(layout, piece.row) + glyph_top;
        let rect = Rect::new(
            piece.x - piece.pads.0,
            top,
            piece.w + piece.pads.0 + piece.pads.1,
            layout.glyphs,
        );
        let r = span.radius.min(rect.h / 2.0);
        let corners = Corners {
            top_left: if piece.starts_span { r } else { 0.0 },
            top_right: if piece.ends_span { r } else { 0.0 },
            bottom_right: if piece.ends_span { r } else { 0.0 },
            bottom_left: if piece.starts_span { r } else { 0.0 },
        };
        p.rounded(rect, corners, bg);
        if let Some((border, width)) = span.border {
            let mut path = Path::new();
            path.rounded_rect(rect, corners);
            p.stroke_path(&path, StrokeStyle::new(width), border);
        }
    }

    // 2) 选区高亮（在字下）。
    for band in bands {
        p.rect(band.rect, selection);
    }

    // 3) 字形。
    for piece in &layout.pieces {
        let Some(span) = layout.spans.get(piece.span as usize) else {
            continue;
        };
        let text = &layout.text[piece.text.clone()];
        let top = row_top(layout, piece.row);
        let y = top + layout.para_baseline + span.shift - span.own_baseline;
        p.text(span.font, (piece.x, y), text, span.color);
    }

    // 4) 下划线 / 删除线。
    for piece in &layout.pieces {
        let Some(span) = layout.spans.get(piece.span as usize) else {
            continue;
        };
        let baseline = row_top(layout, piece.row) + layout.para_baseline + span.shift;
        let thickness = (span.font.size / 14.0).max(1.0);
        if span.line_through {
            let y = baseline - span.x_height / 2.0 - thickness / 2.0;
            p.rect(Rect::new(piece.x, y, piece.w, thickness), span.color);
        }
    }

    // 5) 截断省略号（段落后最后一行行尾）。
    if let Some(x) = layout.ellipsis {
        let row = layout.lines.len().saturating_sub(1);
        let y = row_top(layout, row as u32) + layout.para_baseline - layout.para_own_baseline;
        p.text(layout.para_font, (x, y), "…", layout.para_color);
    }
}

/// 链接热点内：悬停或键盘聚焦时画下划线（覆盖在正文之上）。
pub(super) fn link_hot(p: &mut Painter<'_>, underline_y: f32, thickness: f32, color: cpui::Color) {
    let response = p.response();
    if !(response.hovered() || response.focused()) {
        return;
    }
    let (w, _) = p.size();
    p.rect(Rect::new(0.0, underline_y, w, thickness), color);
}
