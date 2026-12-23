//! Flowchart 布局入口：测量 → 图模型/分层（graph）→ 连线路由（route）→ 组装绘制项。
//!
//! 布局思路参考 ArcMD Mermaid flowchart（只参考算法与视觉参数，不复制代码）；实现自研。

mod graph;
mod graph_algo;
mod graph_layout;
mod node;
mod route;
use crate::media::diagram::Rect;
use crate::ports::TextEngine;
use crate::render::diagram::DiagramStyle;
use crate::scene::Color;

use super::layout::{
    DrawItem, TextBlock, push_centered_block, push_head, shift_to_margin, wrap_text,
};
use super::parse::{Flow, Head, Line};
use node::{draw_node, node_size};

/// 终坐标轴标签折行上限的基准字号（12 为默认字号，随字号缩放）。
const BASE_EDGE_LABEL_SIZE: f32 = 12.0;

pub(crate) fn layout_flow(
    flow: &Flow,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
    page_bg: Color,
) -> (Vec<DrawItem>, f32, f32) {
    let spec = &colors.typo.diagram;
    let dc = &colors.diagram;
    let n = flow.nodes.len();
    if n == 0 {
        return (Vec::new(), 1.0, 1.0);
    }
    let labels: Vec<TextBlock> = flow
        .nodes
        .iter()
        .map(|node| wrap_text(&node.label, spec.font_size, spec.node_label_max, system))
        .collect();
    let sizes: Vec<(f32, f32)> = flow
        .nodes
        .iter()
        .zip(&labels)
        .map(|(node, label)| node_size(node.shape, label, spec))
        .collect();

    let edge_max = 120.0 * spec.edge_label_size / BASE_EDGE_LABEL_SIZE;
    let edge_blocks: Vec<Option<TextBlock>> = flow
        .edges
        .iter()
        .map(|edge| {
            if edge.label.is_empty() {
                return None;
            }
            let block = wrap_text(&edge.label, spec.edge_label_size, edge_max, system);
            if block.lines.is_empty() {
                None
            } else {
                Some(block)
            }
        })
        .collect();
    let edge_labels: Vec<Option<(f32, f32)>> = edge_blocks
        .iter()
        .map(|block| block.as_ref().map(|b| (b.width + 12.0, b.height + 6.0)))
        .collect();

    let g = graph::build(flow, &sizes, &edge_labels, spec);
    let routes = route::route_edges(&g);

    let centers: Vec<(f32, f32)> = g
        .nodes
        .iter()
        .map(|node| g.map(node.cross, node.primary))
        .collect();
    let rects: Vec<Rect> = centers
        .iter()
        .zip(&sizes)
        .map(|(&(cx, cy), &(w, h))| Rect::new(cx - w / 2.0, cy - h / 2.0, w, h))
        .collect();

    let mut items: Vec<DrawItem> = Vec::new();
    // 1. 子图框（先画，在节点/连线下面）。
    for group in &flow.groups {
        let Some(first) = group.members.first() else {
            continue;
        };
        let mut left = rects[*first].x;
        let mut right = rects[*first].x + rects[*first].w;
        let mut top = rects[*first].y;
        let mut bottom = rects[*first].y + rects[*first].h;
        for &member in group.members.iter().skip(1) {
            let rect = rects[member];
            left = left.min(rect.x);
            right = right.max(rect.x + rect.w);
            top = top.min(rect.y);
            bottom = bottom.max(rect.y + rect.h);
        }
        let box_rect = Rect::new(
            left - spec.cluster_pad,
            top - spec.cluster_pad - 24.0,
            right - left + spec.cluster_pad * 2.0,
            bottom - top + spec.cluster_pad * 2.0 + 24.0,
        );
        items.push(DrawItem::Fill {
            rect: box_rect,
            radius: 8.0,
            color: dc.cluster_fill,
        });
        items.push(DrawItem::Outline {
            rect: box_rect,
            radius: 8.0,
            width: 1.0,
            color: dc.cluster_border,
        });
        if !group.title.is_empty() {
            items.push(DrawItem::Text {
                x: box_rect.x + 10.0,
                baseline: box_rect.y + 18.0,
                text: group.title.clone(),
                size: spec.font_size * 0.9,
                color: colors.caption,
                bold: false,
                background: None,
            });
        }
    }
    // 2. 连线（圆角正交折线）、箭头与连线标签。
    for (index, edge) in flow.edges.iter().enumerate() {
        if edge.line == Line::Hidden {
            continue;
        }
        let route = &routes[index];
        let points: Vec<(f32, f32)> = route.points.iter().map(|&(c, p)| g.map(c, p)).collect();
        let width = match edge.line {
            Line::Thick => spec.edge_width * 2.0,
            _ => spec.edge_width,
        };
        let dash = if edge.line == Line::Dotted {
            Some((4.0, 3.0))
        } else {
            None
        };
        items.push(DrawItem::Polyline {
            points: points.clone(),
            radius: spec.edge_corner_radius,
            width,
            color: dc.edge,
            dash,
        });
        if points.len() >= 2 {
            let last = points.len() - 1;
            push_edge_head(
                &mut items,
                edge.head,
                points[last],
                points[last - 1],
                dc.edge,
                width,
            );
            push_edge_head(&mut items, edge.tail, points[0], points[1], dc.edge, width);
        }
        if let Some(block) = &edge_blocks[index] {
            let (ax, ay) = g.map(route.label_anchor.0, route.label_anchor.1);
            push_centered_block(
                &mut items,
                block,
                ax,
                ay,
                colors.caption,
                false,
                Some(page_bg),
                system,
            );
        }
    }
    // 3. 节点（盖在连线上面）。
    for (index, node) in flow.nodes.iter().enumerate() {
        draw_node(&mut items, node.shape, rects[index], dc, spec);
        push_centered_block(
            &mut items,
            &labels[index],
            centers[index].0,
            centers[index].1
                + if node.shape == super::parse::Shape::Cylinder {
                    3.0
                } else {
                    0.0
                },
            colors.text,
            false,
            None,
            system,
        );
    }
    let (width, height) = shift_to_margin(&mut items, spec.margin, system);
    (items, width, height)
}

fn push_edge_head(
    items: &mut Vec<DrawItem>,
    head: Head,
    tip: (f32, f32),
    from: (f32, f32),
    color: Color,
    width: f32,
) {
    if head != Head::None {
        push_head(items, tip, from, 7.0, head, color, width);
    }
}
