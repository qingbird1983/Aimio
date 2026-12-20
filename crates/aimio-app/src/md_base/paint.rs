//! 统一基座绘制：只依据 `LaidDoc` 的绘制项，覆盖层仅叠加光标/选区等覆盖物。

use cpui::{FontSystem, Painter, Path, Rect, StrokeStyle};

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
                Item::FillCorners {
                    rect,
                    color,
                    corners,
                } => {
                    let y = top + rect.y;
                    if y + rect.h < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let rect = Rect::new(origin.0 + rect.x, origin.1 + y, rect.w, rect.h);
                    if corners.max() <= 0.0 {
                        p.rect(rect, *color);
                    } else {
                        p.rounded(rect, *corners, *color);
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
                Item::Math {
                    math,
                    x,
                    baseline_y,
                    ..
                } => {
                    let baseline = top + *baseline_y;
                    if baseline + 24.0 < viewport.0 || baseline - 64.0 > viewport.1 {
                        continue;
                    }
                    crate::preview::math::draw_box(
                        p,
                        math,
                        origin.0 + x,
                        origin.1 + baseline,
                        fonts,
                    );
                }
                Item::Mermaid { layout, x, y, .. } => {
                    let top_y = top + *y;
                    if top_y + 24.0 < viewport.0 || top_y > viewport.1 {
                        continue;
                    }
                    crate::preview::mermaid::draw_layout_at(
                        p,
                        layout,
                        origin.0 + x,
                        origin.1 + top_y,
                        fonts,
                    );
                }
                // 位图内容已随 `Item::Image` 进入基座；cpui Painter 无位图绘制入口，
                // W2 阅读/编辑覆盖层按该矩形做图片层绘制（不重算尺寸）。
                Item::Image { .. } => {}
                Item::Task { .. }
                | Item::Label { .. }
                | Item::A11yImage { .. }
                | Item::Action { .. } => {}
                Item::Icon { name, rect, color } => {
                    let y = top + rect.y;
                    if y + rect.h < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let abs = Rect::new(origin.0 + rect.x, origin.1 + y, rect.w, rect.h);
                    crate::ui::icons::paint_doc(p, *name, abs, *color, 1.0);
                }
                Item::Border {
                    rect,
                    color,
                    width,
                    radius,
                    inside,
                } => {
                    let y = top + rect.y;
                    if y + rect.h < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let base = Rect::new(origin.0 + rect.x, origin.1 + y, rect.w, rect.h);
                    let mut path = Path::new();
                    if *inside {
                        // 内描边（cpui 容器 border 口径）：外缘贴 rect 边界向内描 width；
                        // 直边端点取整到逻辑像素，避免非整数块顶把边框摊成两行半透明。
                        let x0 = base.x.round();
                        let y0 = base.y.round();
                        let x1 = (base.x + base.w).round();
                        let y1 = (base.y + base.h).round();
                        let inset = *width / 2.0;
                        let abs = Rect::new(
                            x0 + inset,
                            y0 + inset,
                            (x1 - x0 - *width).max(0.0),
                            (y1 - y0 - *width).max(0.0),
                        );
                        path.rounded_rect(abs, (*radius - inset).max(0.0));
                    } else {
                        path.rounded_rect(base, *radius);
                    }
                    p.stroke_path(&path, StrokeStyle::new(*width), *color);
                }
                Item::Ring {
                    center,
                    radius,
                    width,
                    color,
                } => {
                    let y = top + center.1;
                    if y + radius < viewport.0 || y - radius > viewport.1 {
                        continue;
                    }
                    p.circle((origin.0 + center.0, origin.1 + y), *radius, *width, *color);
                }
                Item::NativeIcon { name, rect, color } => {
                    let y = top + rect.y;
                    if y + rect.h < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let abs = Rect::new(origin.0 + rect.x, origin.1 + y, rect.w, rect.h);
                    p.icon(*name, abs, *color);
                }
                Item::Checkbox {
                    rect,
                    checked,
                    radius,
                    stroke,
                    tick,
                    checked_fill,
                    border,
                } => {
                    let y = top + rect.y;
                    if y + rect.h < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let abs = Rect::new(origin.0 + rect.x, origin.1 + y, rect.w, rect.h);
                    if *checked {
                        p.rounded(abs, *radius, *checked_fill);
                        let mut check = Path::new();
                        check
                            .move_to(abs.x + abs.w * 0.26, abs.y + abs.h * 0.52)
                            .line_to(abs.x + abs.w * 0.43, abs.y + abs.h * 0.68)
                            .line_to(abs.x + abs.w * 0.74, abs.y + abs.h * 0.34);
                        p.stroke_path(
                            &check,
                            StrokeStyle::new(*tick)
                                .cap(cpui::LineCap::Round)
                                .join(cpui::LineJoin::Round),
                            cpui::Color::hex(0xffffffff),
                        );
                    } else {
                        let inset = *stroke / 2.0;
                        let mut outline = Path::new();
                        outline.rounded_rect(
                            Rect::new(
                                abs.x + inset,
                                abs.y + inset,
                                (abs.w - *stroke).max(0.0),
                                (abs.h - *stroke).max(0.0),
                            ),
                            (*radius - inset).max(0.0),
                        );
                        p.stroke_path(
                            &outline,
                            StrokeStyle::new(*stroke).join(cpui::LineJoin::Round),
                            *border,
                        );
                    }
                }
            }
        }
    }
}
