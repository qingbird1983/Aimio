//! stateDiagram / stateDiagram-v2 布局与绘制项：状态圆角框、起止圆点、带箭头转换与标签。

use crate::ports::TextEngine;
use crate::render::diagram::DiagramStyle;
use crate::scene::Color;

use super::graph::{
    compute_ranks, edge_points, layered, points_center, push_edge_line, push_label,
};
use super::layout::{DrawItem, TextBlock, push_centered_block, push_head, wrap_text};
use super::parse::{Head, StateDiagram, StateKind};

pub(super) fn layout_state(
    diagram: &StateDiagram,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
    page_bg: Color,
) -> (Vec<DrawItem>, f32, f32) {
    let spec = &colors.typo.diagram;
    let dc = &colors.diagram;
    if diagram.states.is_empty() {
        return (Vec::new(), 1.0, 1.0);
    }
    let labels: Vec<Option<TextBlock>> = diagram
        .states
        .iter()
        .map(|state| {
            if state.kind == StateKind::Normal {
                Some(wrap_text(
                    &state.label,
                    spec.font_size,
                    spec.node_label_max * 0.9,
                    system,
                ))
            } else {
                None
            }
        })
        .collect();
    let circle_side = spec.font_size * 1.15;
    let sizes: Vec<(f32, f32)> = diagram
        .states
        .iter()
        .zip(&labels)
        .map(|(state, label)| match (state.kind, label) {
            (StateKind::Normal, Some(block)) => (
                (block.width + spec.node_pad_x * 2.0).max(spec.font_size * 3.4),
                (block.height + spec.node_pad_y * 1.6).max(spec.font_size * 2.2),
            ),
            _ => (circle_side, circle_side),
        })
        .collect();
    let edges: Vec<(usize, usize)> = diagram
        .transitions
        .iter()
        .map(|transition| (transition.from, transition.to))
        .collect();
    let ranks = compute_ranks(diagram.states.len(), &edges);
    let grid = layered(&sizes, &ranks, spec);

    let mut items: Vec<DrawItem> = Vec::new();
    let mut labels_to_draw: Vec<DrawItem> = Vec::new();
    let dash = spec.font_size * 0.3;
    let gap = spec.font_size * 0.2;
    for transition in &diagram.transitions {
        let points = edge_points(
            grid.rects[transition.from],
            grid.rects[transition.to],
            grid.centers[transition.from],
            grid.centers[transition.to],
            spec,
        );
        push_edge_line(
            &mut items,
            &points,
            false,
            spec.edge_width,
            dc.edge,
            dash,
            gap,
        );
        if points.len() >= 2 {
            let last = points.len() - 1;
            push_head(
                &mut items,
                points[last],
                points[last - 1],
                spec.font_size * 0.55,
                Head::Arrow,
                dc.edge,
                spec.edge_width,
            );
        }
        if !transition.label.is_empty() {
            let (cx, cy) = points_center(&points);
            push_label(
                &mut labels_to_draw,
                &transition.label,
                cx,
                cy,
                spec.edge_label_size,
                colors.caption,
                Some(page_bg),
                system,
            );
        }
    }
    for (index, state) in diagram.states.iter().enumerate() {
        let rect = grid.rects[index];
        let center = grid.centers[index];
        match state.kind {
            StateKind::Normal => {
                items.push(DrawItem::Fill {
                    rect,
                    radius: spec.radius * 2.0,
                    color: dc.node_fill,
                });
                items.push(DrawItem::Outline {
                    rect,
                    radius: spec.radius * 2.0,
                    width: spec.edge_width,
                    color: dc.node_border,
                });
                if let Some(block) = &labels[index] {
                    push_centered_block(
                        &mut items,
                        block,
                        center.0,
                        center.1,
                        colors.text,
                        false,
                        None,
                        system,
                    );
                }
            }
            StateKind::Start => {
                let radius = rect.w.min(rect.h) / 2.0;
                items.push(DrawItem::Polygon {
                    points: circle_points(center, radius, 20),
                    color: dc.node_border,
                });
            }
            StateKind::End => {
                let radius = rect.w.min(rect.h) / 2.0;
                items.push(DrawItem::Polygon {
                    points: circle_points(center, radius, 20),
                    color: dc.node_fill,
                });
                items.push(DrawItem::Lines {
                    lines: super::layout::segments(&circle_points(center, radius, 20), true),
                    width: spec.edge_width,
                    color: dc.node_border,
                });
                items.push(DrawItem::Polygon {
                    points: circle_points(center, radius * 0.55, 16),
                    color: dc.node_border,
                });
            }
        }
    }
    items.extend(labels_to_draw);
    (items, grid.width, grid.height)
}

fn circle_points(center: (f32, f32), radius: f32, steps: usize) -> Vec<(f32, f32)> {
    (0..steps)
        .map(|i| {
            let angle = std::f32::consts::TAU * i as f32 / steps as f32;
            (
                center.0 + radius * angle.cos(),
                center.1 + radius * angle.sin(),
            )
        })
        .collect()
}
