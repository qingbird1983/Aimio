//! Mermaid 图表绘制：把 [`super::layout::DiagramLayout`] 画到 cpui `canvas` 的 `Painter`。

use cpui::{FillRule, Font, FontSystem, Painter, Path, Rect, StrokeStyle};

use super::layout::{DiagramLayout, DrawItem};

/// 在画布原点绘制整张图（按布局的 `scale` 缩放坐标、字号与线宽）。
pub(crate) fn draw(painter: &mut Painter<'_>, layout: &DiagramLayout, system: &FontSystem) {
    let s = layout.scale;
    for item in &layout.items {
        match item {
            DrawItem::Fill {
                rect,
                radius,
                color,
            } => {
                let scaled = Rect::new(rect.x * s, rect.y * s, rect.w * s, rect.h * s);
                painter.rounded(scaled, radius * s, *color);
            }
            DrawItem::Outline {
                rect,
                radius,
                width,
                color,
            } => {
                let scaled = Rect::new(rect.x * s, rect.y * s, rect.w * s, rect.h * s);
                let mut path = Path::new();
                path.rounded_rect(scaled, radius * s);
                painter.stroke_path(&path, StrokeStyle::new((width * s).max(0.5)), *color);
            }
            DrawItem::Polygon { points, color } => {
                if points.len() < 3 {
                    continue;
                }
                let mut path = Path::new();
                path.move_to(points[0].0 * s, points[0].1 * s);
                for point in &points[1..] {
                    path.line_to(point.0 * s, point.1 * s);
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
                    path.move_to(a.0 * s, a.1 * s).line_to(b.0 * s, b.1 * s);
                }
                painter.stroke_path(&path, StrokeStyle::new((width * s).max(0.5)), *color);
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
                let left = x * s;
                let top = baseline * s - metrics.ascent;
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
