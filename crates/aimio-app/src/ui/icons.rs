//! 应用层图标绘制（P2 自研，替代 cpui `ui/icon.rs` 的快照补丁）。
//!
//! 用 `cpui_icons` 公开的 [`IconName::shapes`] / [`IconName::placement`] 在 `Painter` 上构造
//! 一条路径（圆头圆角描边）一次描出：≤20px 的界面图标笔画封顶 1.25 逻辑像素（对齐
//! Winc / Plinth 的线重），更大的图标按比例；按物理像素对齐起点与尺寸。

use std::f32::consts::TAU;

use cpui::{Color, IconName, LineCap, LineJoin, Painter, Path, Rect, Response, StrokeStyle, Ui};
use cpui_icons::{GRID, STROKE_WIDTH, Shape};

/// 笔画封顶的尺寸门槛与上限（逻辑像素）。
const SMALL_MAX: f32 = 20.0;
const SMALL_STROKE: f32 = 1.25;

/// 图标的描边宽度（逻辑像素）：小图标封顶，大图标按 24 网格比例。
pub(crate) fn stroke_width(size: f32) -> f32 {
    let scaled = STROKE_WIDTH * size / GRID;
    if size <= SMALL_MAX {
        scaled.min(SMALL_STROKE)
    } else {
        scaled
    }
}

fn valid_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// 在 `p` 上绘制 `name`：`rect` 为逻辑坐标的正方形，`scale` 为 `ui.scale_factor()`。
pub(crate) fn paint(p: &mut Painter<'_>, name: IconName, rect: Rect, color: Color, scale: f32) {
    let scale = valid_scale(scale);
    // 与 cpui 内置图标一致的物理像素对齐（直线落在整像素上）。
    let snap = |v: f32| (v * scale).round() / scale;
    let rect = Rect::new(snap(rect.x), snap(rect.y), rect.w, rect.h);
    paint_inner(p, name, rect, color, scale);
}

/// 文档基座整页画布口径：不按画布局部坐标取整（预览里图标在独立画布节点上按亚像素落位）。
pub(crate) fn paint_doc(p: &mut Painter<'_>, name: IconName, rect: Rect, color: Color, scale: f32) {
    paint_inner(p, name, rect, color, valid_scale(scale));
}

fn paint_inner(p: &mut Painter<'_>, name: IconName, rect: Rect, color: Color, scale: f32) {
    let width = stroke_width(rect.w);
    let place = name.placement(rect.w * scale, width * scale);
    let unit = place.side / scale / GRID;
    let origin = (
        rect.x + place.offset.0 / scale,
        rect.y + place.offset.1 / scale,
    );
    let at = |(x, y): (f32, f32)| (origin.0 + x * unit, origin.1 + y * unit);
    let path = shapes_path(name, &at, unit);
    let style = StrokeStyle::new(width)
        .cap(LineCap::Round)
        .join(LineJoin::Round);
    p.stroke_path(&path, style, color);
}

/// 把所有 shape 拼成一条 Path；每个 shape 前先 `move_to` 起点，避免子路径互相连线。
fn shapes_path(name: IconName, at: &impl Fn((f32, f32)) -> (f32, f32), unit: f32) -> Path {
    let mut path = Path::new();
    for shape in name.shapes().iter() {
        match *shape {
            Shape::Line { from, to } => {
                let (a, b) = (at(from), at(to));
                path.move_to(a.0, a.1).line_to(b.0, b.1);
            }
            Shape::Circle { center, radius } => {
                let (cx, cy) = at(center);
                let r = radius * unit;
                path.move_to(cx + r, cy).arc((cx, cy), r, 0.0, TAU);
            }
            Shape::Arc {
                center,
                radius,
                start,
                end,
            } => {
                let (cx, cy) = at(center);
                let (r, from, to) = (radius * unit, start.to_radians(), end.to_radians());
                path.move_to(cx + r * from.cos(), cy + r * from.sin())
                    .arc((cx, cy), r, from, to);
            }
        }
    }
    path
}

/// 占位绘制一个纯图标（不接收指针；无无障碍角色，等同原 `ui.icon` 装饰）。
pub(crate) fn icon(ui: &mut Ui<'_>, name: IconName, size: f32, color: Color) -> Response {
    let scale = ui.scale_factor();
    ui.canvas(size, size)
        .pointer_events_none()
        .paint(move |p| paint(p, name, Rect::new(0.0, 0.0, size, size), color, scale))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui::Sizing;
    use cpui_test::{Harness, Setup};

    struct AllIcons;

    impl cpui::App for AllIcons {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let scale = ui.scale_factor();
            ui.column().gap(2.).children(|ui| {
                for &name in IconName::ALL.iter() {
                    ui.canvas(Sizing::Fixed(24.), Sizing::Fixed(24.))
                        .paint(|p| {
                            paint(
                                p,
                                name,
                                Rect::new(0.0, 0.0, 24.0, 24.0),
                                p.theme().foreground,
                                scale,
                            );
                        });
                }
            });
        }
    }

    #[test]
    fn stroke_width_caps_small_icons_and_scales_large_ones() {
        assert_eq!(stroke_width(16.0), 1.25);
        assert_eq!(stroke_width(18.0), 1.25);
        assert_eq!(stroke_width(20.0), 1.25);
        assert_eq!(stroke_width(24.0), 2.0);
        assert_eq!(stroke_width(48.0), 4.0);
    }

    #[test]
    fn every_icon_paints_ink_without_panicking() {
        let mut harness = Harness::with(Setup::new().size(200, 600), AllIcons);
        harness.settle();
        let snapshot = harness.snapshot();
        let background = snapshot.pixels[snapshot.pixels.len() - 1] & 0x00ff_ffff;
        let ink = snapshot
            .pixels
            .iter()
            .filter(|&&pixel| (pixel & 0x00ff_ffff) != background)
            .count();
        assert!(ink > 0, "icons leave ink on the canvas");
    }

    #[test]
    fn icon_widget_draws_in_its_box() {
        struct One;
        impl cpui::App for One {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                let color = ui.theme().foreground;
                ui.row().children(|ui| {
                    icon(ui, IconName::Close, 16.0, color);
                });
            }
        }
        let mut harness = Harness::with(Setup::new().size(120, 80), One);
        harness.settle();
        let snapshot = harness.snapshot();
        let background = snapshot.pixels[snapshot.pixels.len() - 1] & 0x00ff_ffff;
        let ink = snapshot
            .pixels
            .iter()
            .filter(|&&pixel| (pixel & 0x00ff_ffff) != background)
            .count();
        assert!(ink > 4, "icon widget paints strokes");
    }
}
