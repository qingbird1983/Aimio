//! Flowchart 节点：尺寸测量与形状绘制（从原 flow.rs 迁入）。

use crate::media::diagram::Rect;

use super::super::layout::{DrawItem, TextBlock, segments};
use super::super::parse::Shape;
use crate::render::diagram::{DiagramColors, DiagramSpec};

pub(super) fn node_size(shape: Shape, label: &TextBlock, spec: &DiagramSpec) -> (f32, f32) {
    let bw = label.width + spec.node_pad_x * 2.0;
    let bh = label.height.max(spec.font_size) + spec.node_pad_y * 2.0;
    match shape {
        Shape::Circle => {
            let side = bw.max(bh).max(44.0);
            (side, side)
        }
        Shape::DoubleCircle => {
            let side = bw.max(bh).max(50.0) + 8.0;
            (side, side)
        }
        Shape::Diamond => ((bw * 1.35 + 12.0).max(56.0), (bh * 1.35 + 10.0).max(44.0)),
        Shape::Hexagon => ((bw + 18.0).max(52.0), bh.max(32.0)),
        Shape::Stadium => (bw.max(48.0), bh.max(32.0)),
        Shape::Round => (bw.max(46.0), bh.max(32.0)),
        Shape::Cylinder => (bw.max(48.0), bh.max(38.0)),
        Shape::Lean | Shape::LeanLeft | Shape::Trapezoid | Shape::TrapezoidDown => {
            ((bw + 18.0).max(52.0), bh.max(32.0))
        }
        Shape::Asym => ((bw + 12.0).max(48.0), bh.max(32.0)),
        _ => (bw.max(44.0), bh.max(30.0)),
    }
}

pub(super) fn draw_node(
    items: &mut Vec<DrawItem>,
    shape: Shape,
    rect: Rect,
    dc: &DiagramColors,
    spec: &DiagramSpec,
) {
    let radius = match shape {
        Shape::Stadium => rect.h / 2.0,
        Shape::Round => spec.radius * 1.5,
        Shape::Rect => 2.0,
        Shape::Subroutine => 2.0,
        Shape::Cylinder => 4.0,
        _ => spec.radius,
    };
    let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
    let (left, right, top, bottom) = (rect.x, rect.x + rect.w, rect.y, rect.y + rect.h);
    let mut polygon = |points: Vec<(f32, f32)>| {
        items.push(DrawItem::Polygon {
            points: points.clone(),
            color: dc.node_fill,
        });
        items.push(DrawItem::Lines {
            lines: segments(&points, true),
            width: 1.25,
            color: dc.node_border,
        });
    };
    match shape {
        Shape::Circle | Shape::DoubleCircle => {
            let r = rect.w.min(rect.h) / 2.0;
            let circle = |radius: f32| -> Vec<(f32, f32)> {
                (0..32)
                    .map(|i| {
                        let angle = std::f32::consts::TAU * i as f32 / 32.0;
                        (cx + radius * angle.cos(), cy + radius * angle.sin())
                    })
                    .collect()
            };
            polygon(circle(r));
            if shape == Shape::DoubleCircle {
                items.push(DrawItem::Lines {
                    lines: segments(&circle((r - 4.0).max(4.0)), true),
                    width: 1.0,
                    color: dc.node_border,
                });
            }
        }
        Shape::Diamond => polygon(vec![(cx, top), (right, cy), (cx, bottom), (left, cy)]),
        Shape::Hexagon => {
            let inset = (rect.w * 0.18).min(16.0);
            polygon(vec![
                (left + inset, top),
                (right - inset, top),
                (right, cy),
                (right - inset, bottom),
                (left + inset, bottom),
                (left, cy),
            ]);
        }
        Shape::Lean => {
            let skew = (rect.w * 0.16).min(14.0);
            polygon(vec![
                (left + skew, top),
                (right, top),
                (right - skew, bottom),
                (left, bottom),
            ]);
        }
        Shape::LeanLeft => {
            let skew = (rect.w * 0.16).min(14.0);
            polygon(vec![
                (left, top),
                (right - skew, top),
                (right, bottom),
                (left + skew, bottom),
            ]);
        }
        Shape::Trapezoid => {
            let skew = (rect.w * 0.16).min(14.0);
            polygon(vec![
                (left + skew, top),
                (right - skew, top),
                (right, bottom),
                (left, bottom),
            ]);
        }
        Shape::TrapezoidDown => {
            let skew = (rect.w * 0.16).min(14.0);
            polygon(vec![
                (left, top),
                (right, top),
                (right - skew, bottom),
                (left + skew, bottom),
            ]);
        }
        Shape::Asym => {
            let tip = 14.0;
            polygon(vec![
                (left, top),
                (right - tip, top),
                (right, cy),
                (right - tip, bottom),
                (left, bottom),
            ]);
        }
        _ => {
            items.push(DrawItem::Fill {
                rect,
                radius,
                color: dc.node_fill,
            });
            items.push(DrawItem::Outline {
                rect,
                radius,
                width: 1.25,
                color: dc.node_border,
            });
            if shape == Shape::Subroutine {
                let inset = 6.0;
                items.push(DrawItem::Lines {
                    lines: vec![
                        ((left + inset, top), (left + inset, bottom)),
                        ((right - inset, top), (right - inset, bottom)),
                    ],
                    width: 1.0,
                    color: dc.node_border,
                });
            } else if shape == Shape::Cylinder {
                let ry = (rect.h * 0.12).min(8.0);
                let top_arc: Vec<(f32, f32)> = (0..17)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        let x = left + rect.w * t;
                        let y = top + ry - (t * std::f32::consts::PI).sin() * ry;
                        (x, y)
                    })
                    .collect();
                // 顶部椭圆下缘弧线（近似）。
                let lower: Vec<(f32, f32)> = (0..17)
                    .map(|i| {
                        let t = i as f32 / 16.0;
                        let x = left + rect.w * t;
                        let y = top + ry + (t * std::f32::consts::PI).sin() * ry * 0.5;
                        (x, y)
                    })
                    .collect();
                items.push(DrawItem::Lines {
                    lines: segments(&top_arc, false),
                    width: 1.0,
                    color: dc.node_border,
                });
                items.push(DrawItem::Lines {
                    lines: segments(&lower, false),
                    width: 1.0,
                    color: dc.node_border,
                });
            }
        }
    }
}
