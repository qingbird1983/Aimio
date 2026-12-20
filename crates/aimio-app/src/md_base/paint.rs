//! 统一基座绘制（app 适配）：只依据核心 `LaidDoc` 的绘制项，逐项映射到 cpui 画布；
//! 覆盖层仅叠加光标/选区/图片层等覆盖物。零排版/几何逻辑。

use aimio_markdown::scene::{
    Color as CoreColor, Corners as CoreCorners, FontSpec, IconName as CoreIcon, Rect as CoreRect,
};
use cpui::{FontSystem, Painter, Path, Rect, StrokeStyle};

use crate::preview::document_theme::to_cpui;
use crate::preview::math::MathBox;
use crate::preview::mermaid::DiagramLayout;

use super::cache::cpui_font;
use super::types::{Item, LaidDoc};

fn cpui_rect(rect: &CoreRect) -> Rect {
    Rect::new(rect.x, rect.y, rect.width, rect.height)
}

fn cpui_color(color: &CoreColor) -> cpui::Color {
    to_cpui(*color)
}

fn cpui_corners(corners: &CoreCorners) -> cpui::Corners {
    cpui::Corners {
        top_left: corners.top_left,
        top_right: corners.top_right,
        bottom_right: corners.bottom_right,
        bottom_left: corners.bottom_left,
    }
}

fn cpui_icon(name: CoreIcon) -> cpui::IconName {
    match name {
        CoreIcon::ChevronDown => cpui::IconName::ChevronDown,
        CoreIcon::ChevronRight => cpui::IconName::ChevronRight,
        CoreIcon::Check => cpui::IconName::Check,
        CoreIcon::Copy => cpui::IconName::Copy,
        CoreIcon::ArrowLeftRight => cpui::IconName::ArrowLeftRight,
        CoreIcon::Text => cpui::IconName::Text,
        CoreIcon::Info => cpui::IconName::Info,
        CoreIcon::Lightbulb => cpui::IconName::Lightbulb,
        CoreIcon::Alert => cpui::IconName::Alert,
        CoreIcon::Warning => cpui::IconName::Warning,
        CoreIcon::Stop => cpui::IconName::Stop,
    }
}

/// 字形自身基线偏移（题注/基线换算；与核心 `baseline_in` 同口径）。
fn font_box(fonts: &FontSystem, font: &FontSpec) -> (f32, f32) {
    let metrics = fonts.metrics(cpui_font(font));
    let own = match metrics.cap_height > 0.0 {
        true => (metrics.ascent + metrics.descent + metrics.cap_height) / 2.0,
        false => metrics.ascent,
    };
    (own, metrics.x_height)
}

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
                    if y + rect.height < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let rect = Rect::new(origin.0 + rect.x, origin.1 + y, rect.width, rect.height);
                    if *radius <= 0.0 {
                        p.rect(rect, cpui_color(color));
                    } else {
                        p.rounded(rect, *radius, cpui_color(color));
                    }
                }
                Item::FillCorners {
                    rect,
                    color,
                    corners,
                } => {
                    let y = top + rect.y;
                    if y + rect.height < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let rect = Rect::new(origin.0 + rect.x, origin.1 + y, rect.width, rect.height);
                    let corners = cpui_corners(corners);
                    if corners.max() <= 0.0 {
                        p.rect(rect, cpui_color(color));
                    } else {
                        p.rounded(rect, corners, cpui_color(color));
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
                    let (own, _) = font_box(fonts, font);
                    p.text(
                        cpui_font(font),
                        (origin.0 + x, origin.1 + baseline - own),
                        text,
                        cpui_color(color),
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
                    let Some(math_box) = math.handle.downcast::<MathBox>() else {
                        continue;
                    };
                    crate::preview::math::draw_box(
                        p,
                        &math_box,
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
                    let Some(layout) = layout.handle.downcast::<DiagramLayout>() else {
                        continue;
                    };
                    crate::preview::mermaid::draw_layout_at(
                        p,
                        &layout,
                        origin.0 + x,
                        origin.1 + top_y,
                        fonts,
                    );
                }
                // 位图内容随 `Item::Image` 进入基座；覆盖层按该矩形做图片层绘制。
                Item::Image { .. } => {}
                Item::Task { .. }
                | Item::Label { .. }
                | Item::A11yImage { .. }
                | Item::Action { .. } => {}
                Item::Icon { name, rect, color } => {
                    let y = top + rect.y;
                    if y + rect.height < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let abs = Rect::new(origin.0 + rect.x, origin.1 + y, rect.width, rect.height);
                    crate::ui::icons::paint_doc(p, cpui_icon(*name), abs, cpui_color(color), 1.0);
                }
                Item::Border {
                    rect,
                    color,
                    width,
                    radius,
                    inside,
                } => {
                    let y = top + rect.y;
                    if y + rect.height < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let base = Rect::new(origin.0 + rect.x, origin.1 + y, rect.width, rect.height);
                    let mut path = Path::new();
                    if *inside {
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
                    p.stroke_path(&path, StrokeStyle::new(*width), cpui_color(color));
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
                    p.circle(
                        (origin.0 + center.0, origin.1 + y),
                        *radius,
                        *width,
                        cpui_color(color),
                    );
                }
                Item::NativeIcon { name, rect, color } => {
                    let y = top + rect.y;
                    if y + rect.height < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let abs = Rect::new(origin.0 + rect.x, origin.1 + y, rect.width, rect.height);
                    p.icon(cpui_icon(*name), abs, cpui_color(color));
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
                    if y + rect.height < viewport.0 || y > viewport.1 {
                        continue;
                    }
                    let abs = Rect::new(origin.0 + rect.x, origin.1 + y, rect.width, rect.height);
                    if *checked {
                        p.rounded(abs, *radius, cpui_color(checked_fill));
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
                            cpui_color(border),
                        );
                    }
                }
            }
        }
    }
}

#[allow(dead_code)]
fn _keep_rect(rect: &CoreRect) -> Rect {
    cpui_rect(rect)
}
