//! 公式绘制：把 [`super::layout::MathBox`] 画到 cpui `canvas` 的 [`Painter`] 上。
//!
//! 公式项坐标以「左端、基线」为原点；这里平移到画布坐标（`origin_x` 为左端，`baseline_y`
//! 为基线）。

use cpui::{Font, FontSystem, Painter, Path, Rect, StrokeStyle};

use super::layout::{MathBox, MathItem};

/// 在画布上绘制 `math`：左端 x = `origin_x`，基线 y = `baseline_y`。
pub(crate) fn draw(
    painter: &mut Painter<'_>,
    math: &MathBox,
    origin_x: f32,
    baseline_y: f32,
    system: &FontSystem,
) {
    for item in &math.items {
        match item {
            MathItem::Text {
                x,
                baseline,
                text,
                font,
                size,
                color,
            } => {
                let font = Font::new(*font, *size);
                // Painter::text 的 at 是文本左上角：按字体 ascent 换算到基线。
                let ascent = system.metrics(font).ascent;
                painter.text(
                    font,
                    (origin_x + x, baseline_y + baseline - ascent),
                    text.as_str(),
                    *color,
                );
            }
            MathItem::Fill {
                rect,
                color,
                radius,
            } => painter.rounded(
                Rect::new(origin_x + rect.x, baseline_y + rect.y, rect.w, rect.h),
                *radius,
                *color,
            ),
            MathItem::Strokes {
                strokes,
                width,
                color,
            } => {
                let mut path = Path::new();
                for line in strokes {
                    path.move_to(origin_x + line.x0, baseline_y + line.y0)
                        .line_to(origin_x + line.x1, baseline_y + line.y1);
                }
                painter.stroke_path(&path, StrokeStyle::new(*width), *color);
            }
        }
    }
}
