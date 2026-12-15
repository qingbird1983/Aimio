//! Flowchart 布局与绘制项：分层布局（四方向）、子图框、节点形状、连线与箭头、标签。
//!
//! 布局思路参考 plinth-typeset `diagram`（Apache-2.0，见 licenses/plinth/）；实现自研。

use cpui::{Color, FontSystem, Rect};

use super::layout::{
    DrawItem, TextBlock, dashed_lines, push_centered_block, push_head, segments, wrap_text,
};
use super::parse::{Dir, Flow, Head, Line, Shape};
use crate::preview::document_theme::{DiagramColors, DocumentColors, TYPOGRAPHY};

pub(super) fn layout_flow(
    flow: &Flow,
    colors: &DocumentColors,
    system: &FontSystem,
    page_bg: Color,
) -> (Vec<DrawItem>, f32, f32) {
    let spec = &TYPOGRAPHY.diagram;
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
    let ranks = compute_ranks(flow);
    let max_rank = ranks.iter().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_rank + 1];
    for (index, &rank) in ranks.iter().enumerate() {
        layers[rank].push(index);
    }
    let vertical = matches!(flow.dir, Dir::Down | Dir::Up);
    let layer_along: Vec<f32> = layers
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|&i| if vertical { sizes[i].1 } else { sizes[i].0 })
                .fold(0.0f32, f32::max)
        })
        .collect();
    let layer_cross: Vec<f32> = layers
        .iter()
        .map(|layer| {
            let total: f32 = layer
                .iter()
                .map(|&i| if vertical { sizes[i].0 } else { sizes[i].1 })
                .sum();
            total + spec.node_gap * layer.len().saturating_sub(1) as f32
        })
        .collect();
    let total_cross = layer_cross.iter().copied().fold(0.0f32, f32::max);
    let total_along: f32 =
        layer_along.iter().sum::<f32>() + spec.layer_gap * layers.len().saturating_sub(1) as f32;
    let ox = spec.margin + spec.cluster_pad;
    let oy = spec.margin + spec.cluster_pad + 24.0;
    let (width, height) = if vertical {
        (
            ox + total_cross + spec.cluster_pad + spec.margin,
            oy + total_along + spec.cluster_pad + spec.margin,
        )
    } else {
        (
            ox + total_along + spec.cluster_pad + spec.margin,
            oy + total_cross + spec.cluster_pad + spec.margin,
        )
    };
    // 节点中心坐标。
    let mut centers = vec![(0.0f32, 0.0f32); n];
    let mut along_cursor = 0.0f32;
    for (r, layer) in layers.iter().enumerate() {
        let along_center = oy + along_cursor + layer_along[r] / 2.0;
        let cross_start = ox + (total_cross - layer_cross[r]) / 2.0;
        let mut cross_cursor = cross_start;
        for &i in layer {
            let (w, h) = sizes[i];
            if vertical {
                centers[i] = (cross_cursor + w / 2.0, along_center);
                cross_cursor += w + spec.node_gap;
            } else {
                centers[i] = (along_center, cross_cursor + h / 2.0);
                cross_cursor += h + spec.node_gap;
            }
        }
        along_cursor += layer_along[r] + spec.layer_gap;
    }
    // Up / Left：把坐标沿对应轴镜像。
    let flip_x = matches!(flow.dir, Dir::Left);
    let flip_y = matches!(flow.dir, Dir::Up);
    for center in &mut centers {
        if flip_x {
            center.0 = width - center.0;
        }
        if flip_y {
            center.1 = height - center.1;
        }
    }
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
    // 2. 连线与箭头、连线标签。
    for edge in &flow.edges {
        if edge.line == Line::Hidden {
            continue;
        }
        let points = if edge.from == edge.to {
            self_loop_points(rects[edge.from])
        } else {
            let from_rect = rects[edge.from];
            let to_rect = rects[edge.to];
            let (c1, c2) = (centers[edge.from], centers[edge.to]);
            vec![
                boundary_point(c1, c2, from_rect),
                boundary_point(c2, c1, to_rect),
            ]
        };
        let width = match edge.line {
            Line::Thick => spec.edge_width * 2.0,
            _ => spec.edge_width,
        };
        let lines = if edge.line == Line::Dotted {
            dashed_lines(&points, 4.0, 3.0)
        } else {
            segments(&points, false)
        };
        items.push(DrawItem::Lines {
            lines,
            width,
            color: dc.edge,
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
        if !edge.label.is_empty() {
            let block = wrap_text(&edge.label, spec.edge_label_size, 120.0, system);
            let mut mx = 0.0;
            let mut my = 0.0;
            for point in &points {
                mx += point.0;
                my += point.1;
            }
            let count = points.len() as f32;
            push_centered_block(
                &mut items,
                &block,
                mx / count,
                my / count,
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
                + if node.shape == Shape::Cylinder {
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
    (items, width, height)
}

fn node_size(
    shape: Shape,
    label: &TextBlock,
    spec: &crate::preview::document_theme::DiagramSpec,
) -> (f32, f32) {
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

/// 计算每个节点的层（rank）：DFS 找回边跳过，再按拓扑顺序求最长路径。
fn compute_ranks(flow: &Flow) -> Vec<usize> {
    let n = flow.nodes.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for edge in &flow.edges {
        if edge.from != edge.to {
            adj[edge.from].push(edge.to);
        }
    }
    // 迭代式 DFS 以免深图递归，收集后序。
    let mut state = vec![0u8; n];
    let mut postorder = Vec::with_capacity(n);
    for start in 0..n {
        if state[start] != 0 {
            continue;
        }
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some((node, next)) = stack.last_mut() {
            let node = *node;
            if *next < adj[node].len() {
                let child = adj[node][*next];
                *next += 1;
                if state[child] == 0 {
                    state[child] = 1;
                    stack.push((child, 0));
                }
            } else {
                state[node] = 2;
                postorder.push(node);
                stack.pop();
            }
        }
    }
    let mut topo_pos = vec![0usize; n];
    for (pos, &node) in postorder.iter().rev().enumerate() {
        topo_pos[node] = pos;
    }
    let topo: Vec<usize> = postorder.iter().rev().copied().collect();
    let mut rank = vec![0usize; n];
    for &u in &topo {
        for &v in &adj[u] {
            if topo_pos[u] < topo_pos[v] {
                rank[v] = rank[v].max(rank[u] + 1);
            }
        }
    }
    rank
}

/// 从中心朝 `toward` 方向的线段与矩形边界的交点。
fn boundary_point(center: (f32, f32), toward: (f32, f32), rect: Rect) -> (f32, f32) {
    let (dx, dy) = (toward.0 - center.0, toward.1 - center.1);
    if dx.abs() < f32::EPSILON && dy.abs() < f32::EPSILON {
        return center;
    }
    let tx = if dx.abs() > f32::EPSILON {
        (rect.w / 2.0) / dx.abs()
    } else {
        f32::MAX
    };
    let ty = if dy.abs() > f32::EPSILON {
        (rect.h / 2.0) / dy.abs()
    } else {
        f32::MAX
    };
    let t = tx.min(ty).min(1.0);
    (center.0 + dx * t, center.1 + dy * t)
}

fn self_loop_points(rect: Rect) -> Vec<(f32, f32)> {
    let right = rect.x + rect.w;
    let cy = rect.y + rect.h / 2.0;
    vec![
        (right, cy - 4.0),
        (right + 18.0, cy - 14.0),
        (right + 18.0, cy + 14.0),
        (right, cy + 4.0),
    ]
}

fn push_edge_head(
    items: &mut Vec<DrawItem>,
    head: Head,
    tip: (f32, f32),
    from: (f32, f32),
    color: Color,
    width: f32,
) {
    push_head(items, tip, from, 7.0, head, color, width);
}

fn draw_node(
    items: &mut Vec<DrawItem>,
    shape: Shape,
    rect: Rect,
    dc: &DiagramColors,
    spec: &crate::preview::document_theme::DiagramSpec,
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
