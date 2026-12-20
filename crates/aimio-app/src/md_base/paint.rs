//! 统一基座绘制：只依据 `LaidDoc` 的绘制项，覆盖层仅叠加光标/选区等覆盖物。

use cpui::{FontSystem, Painter, Rect};

use super::inline::font_box;
use super::types::{Item, LaidDoc};

/// 绘制可见块（`origin` 为内容坐标到窗口坐标的平移；`viewport` 为内容坐标纵向可视范围）。
pub(crate) fn paint_doc(
    p: &mut Painter<'_>,
    fonts: &FontSystem,
    doc: &LaidDoc,
    origin: (f32, f32),
    viewport: (f32, f32),
) {
    for (index, block) in doc.blocks.iter().enumerate() {
        let Some(&top) = doc.tops.get(index) else {
            continue;
        };
        if top + block.height < viewport.0 || top > viewport.1 {
            continue;
        }
        for item in &block.items {
            match item {
                Item::Fill {
                    rect,
                    color,
                    radius,
                } => {
                    let y = top + rect.y;
                    if y + rect.h < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let rect = Rect::new(origin.0 + rect.x, origin.1 + y, rect.w, rect.h);
                    if *radius <= 0.0 {
                        p.rect(rect, *color);
                    } else {
                        p.rounded(rect, *radius, *color);
                    }
                }
                Item::Text {
                    x,
                    baseline_y,
                    text,
                    font,
                    color,
                } => {
                    let baseline = top + *baseline_y;
                    if baseline + 24.0 < viewport.0 || baseline - 48.0 > viewport.1 {
                        continue;
                    }
                    let (own, _) = font_box(fonts, *font);
                    p.text(
                        *font,
                        (origin.0 + x, origin.1 + baseline - own),
                        text,
                        *color,
                    );
                }
                Item::Link { .. } => {}
            }
        }
    }
}
