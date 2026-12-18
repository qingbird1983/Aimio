//! Mermaid 图表绘制：把 [`super::layout::DiagramLayout`] 画到 cpui `canvas` 的 `Painter`。

use cpui::{FillRule, Font, FontSystem, Painter, Path, Rect, StrokeStyle};

use super::layout::{DiagramLayout, DrawItem};

/// 在画布原点绘制整张图（按布局的 `scale` 缩放坐标、字号与线宽）。
/// 从 `a` 到 `b` 的单位方向与距离。
fn unit(a: (f32, f32), b: (f32, f32)) -> (f32, (f32, f32)) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        (0.0, (0.0, 0.0))
    } else {
        (len, (dx / len, dy / len))
    }
}

pub(crate) fn draw(painter: &mut Painter<'_>, layout: &DiagramLayout, system: &FontSystem) {
    draw_at(painter, layout, 0.0, 0.0, system);
}

pub(crate) fn draw_at(
    painter: &mut Painter<'_>,
    layout: &DiagramLayout,
    origin_x: f32,
    origin_y: f32,
    system: &FontSystem,
) {
    let s = layout.scale;
    let (ox, oy) = (origin_x, origin_y);
    for item in &layout.items {
        match item {
            DrawItem::Fill {
                rect,
                radius,
                color,
            } => {
                let scaled = Rect::new(ox + rect.x * s, oy + rect.y * s, rect.w * s, rect.h * s);
                painter.rounded(scaled, radius * s, *color);
            }
            DrawItem::Outline {
                rect,
                radius,
                width,
                color,
            } => {
                let scaled = Rect::new(ox + rect.x * s, oy + rect.y * s, rect.w * s, rect.h * s);
                let mut path = Path::new();
                path.rounded_rect(scaled, radius * s);
                painter.stroke_path(&path, StrokeStyle::new((width * s).max(0.5)), *color);
            }
            DrawItem::Polygon { points, color } => {
                if points.len() < 3 {
                    continue;
                }
                let mut path = Path::new();
                path.move_to(ox + points[0].0 * s, oy + points[0].1 * s);
                for point in &points[1..] {
                    path.line_to(ox + point.0 * s, oy + point.1 * s);
                }
                path.close();
                painter.fill_path(&path, FillRule::NonZero, *color);
            }
            DrawItem::Lines {
                lines,
                width,
                color,
            } => {
                if lines.is_empty() {
                    continue;
                }
                let mut path = Path::new();
                for &(a, b) in lines {
                    path.move_to(ox + a.0 * s, oy + a.1 * s)
                        .line_to(ox + b.0 * s, oy + b.1 * s);
                }
                painter.stroke_path(&path, StrokeStyle::new((width * s).max(0.5)), *color);
            }
            DrawItem::Polyline {
                points,
                radius,
                width,
                color,
                dash,
            } => {
                if points.len() < 2 {
                    continue;
                }
                let mut path = Path::new();
                path.move_to(ox + points[0].0 * s, oy + points[0].1 * s);
                for i in 1..points.len() - 1 {
                    let (p, cur, n) = (points[i - 1], points[i], points[i + 1]);
                    let (d1, u1) = unit(p, cur);
                    let (d2, u2) = unit(cur, n);
                    if d1 >= 2.0 && d2 >= 2.0 && *radius > 0.0 {
                        let r = radius.min(d1.min(d2) * 0.35);
                        path.line_to(ox + (cur.0 - u1.0 * r) * s, oy + (cur.1 - u1.1 * r) * s);
                        path.quad_to(
                            ox + cur.0 * s,
                            oy + cur.1 * s,
                            ox + (cur.0 + u2.0 * r) * s,
                            oy + (cur.1 + u2.1 * r) * s,
                        );
                    } else {
                        path.line_to(ox + cur.0 * s, oy + cur.1 * s);
                    }
                }
                let last = points[points.len() - 1];
                path.line_to(ox + last.0 * s, oy + last.1 * s);
                let stroke = StrokeStyle::new((width * s).max(0.5));
                match dash {
                    Some((d, g)) => {
                        let dashes = [*d * s, *g * s];
                        painter.stroke_path(&path, stroke.dash(&dashes, 0.0), *color);
                    }
                    None => painter.stroke_path(&path, stroke, *color),
                }
            }
            DrawItem::Text {
                x,
                baseline,
                text,
                size,
                color,
                bold,
                background,
            } => {
                let mut font = Font::ui((size * s).max(1.0));
                if *bold {
                    font = font.bold();
                }
                let metrics = system.metrics(font);
                let width = system.measure(font, text);
                let left = ox + x * s;
                let top = oy + baseline * s - metrics.ascent;
                if let Some(bg) = background {
                    let pad_x = 4.0 * s;
                    painter.rounded(
                        Rect::new(
                            left - pad_x,
                            top - 1.0 * s,
                            width + pad_x * 2.0,
                            metrics.ascent + metrics.descent + 2.0 * s,
                        ),
                        3.0 * s,
                        *bg,
                    );
                }
                painter.text(font, (left, top), text.as_str(), *color);
            }
        }
    }
}
