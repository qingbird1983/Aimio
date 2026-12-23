//! classDiagram 布局与绘制项：类框（类名/属性/方法区）、关系连线、标记与多重性。

use crate::ports::TextEngine;
use crate::render::diagram::DiagramStyle;
use crate::scene::Color;

use super::graph::{
    BoxMetrics, compute_ranks, direction, edge_label_pos, edge_points, layered, measure_box,
    points_center, push_edge_line, push_label, push_member_section,
};
use super::layout::{DrawItem, TextBlock, push_centered_block, segments, single_line};
use super::parse::{ClassDiagram, ClassMarker};
use crate::render::diagram::DiagramSpec;

struct Content {
    name: TextBlock,
    attrs: Vec<TextBlock>,
    methods: Vec<TextBlock>,
}

pub(super) fn layout_class(
    diagram: &ClassDiagram,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
    page_bg: Color,
) -> (Vec<DrawItem>, f32, f32) {
    let spec = &colors.typo.diagram;
    let dc = &colors.diagram;
    if diagram.classes.is_empty() {
        return (Vec::new(), 1.0, 1.0);
    }
    let member_size = spec.font_size * 0.9;
    let contents: Vec<Content> = diagram
        .classes
        .iter()
        .map(|class| {
            let name = single_line(&class.name, spec.font_size, system);
            let mut attrs = Vec::new();
            let mut methods = Vec::new();
            for member in &class.members {
                let block = single_line(member, member_size, system);
                if member.contains('(') {
                    methods.push(block);
                } else {
                    attrs.push(block);
                }
            }
            Content {
                name,
                attrs,
                methods,
            }
        })
        .collect();
    let section_ver = spec.node_pad_y * 0.6;
    let metrics: Vec<BoxMetrics> = contents
        .iter()
        .map(|content| {
            measure_box(
                &content.name,
                &[&content.attrs, &content.methods],
                spec,
                section_ver,
            )
        })
        .collect();
    let sizes: Vec<(f32, f32)> = metrics.iter().map(|m| (m.w, m.total_h())).collect();
    let edges: Vec<(usize, usize)> = diagram
        .relations
        .iter()
        .map(|relation| (relation.from, relation.to))
        .collect();
    let ranks = compute_ranks(diagram.classes.len(), &edges);
    let grid = layered(&sizes, &ranks, spec);

    let mut items: Vec<DrawItem> = Vec::new();
    let mut labels: Vec<DrawItem> = Vec::new();
    let dash = spec.font_size * 0.3;
    let gap = spec.font_size * 0.2;
    for relation in &diagram.relations {
        let points = edge_points(
            grid.rects[relation.from],
            grid.rects[relation.to],
            grid.centers[relation.from],
            grid.centers[relation.to],
            spec,
        );
        push_edge_line(
            &mut items,
            &points,
            relation.dashed,
            spec.edge_width,
            dc.edge,
            dash,
            gap,
        );
        if relation.marker != ClassMarker::None && points.len() >= 2 {
            let last = points.len() - 1;
            let (tip, from) = if relation.marker_at_from {
                (points[0], points[1])
            } else {
                (points[last], points[last - 1])
            };
            draw_marker(
                &mut items,
                relation.marker,
                tip,
                from,
                spec,
                dc.edge,
                page_bg,
            );
        }
        if !relation.label.is_empty() {
            let (cx, cy) = points_center(&points);
            push_label(
                &mut labels,
                &relation.label,
                cx,
                cy,
                spec.edge_label_size,
                colors.caption,
                Some(page_bg),
                system,
            );
        }
        if let Some(multiplicity) = &relation.from_multiplicity
            && let Some((x, y)) = edge_label_pos(&points, true, spec.font_size * 0.75)
        {
            push_label(
                &mut labels,
                multiplicity,
                x,
                y,
                spec.edge_label_size,
                colors.caption,
                Some(page_bg),
                system,
            );
        }
        if let Some(multiplicity) = &relation.to_multiplicity
            && let Some((x, y)) = edge_label_pos(&points, false, spec.font_size * 0.75)
        {
            push_label(
                &mut labels,
                multiplicity,
                x,
                y,
                spec.edge_label_size,
                colors.caption,
                Some(page_bg),
                system,
            );
        }
    }

    for (index, content) in contents.iter().enumerate() {
        let rect = grid.rects[index];
        let m = &metrics[index];
        items.push(DrawItem::Fill {
            rect,
            radius: spec.radius,
            color: dc.node_fill,
        });
        items.push(DrawItem::Outline {
            rect,
            radius: spec.radius,
            width: spec.edge_width,
            color: dc.node_border,
        });
        let cx = rect.x + rect.w / 2.0;
        push_centered_block(
            &mut items,
            &content.name,
            cx,
            rect.y + m.header_h / 2.0,
            colors.text,
            true,
            None,
            system,
        );
        let mut y = rect.y + m.header_h;
        if !content.attrs.is_empty() {
            y = push_member_section(
                &mut items,
                rect,
                y,
                &content.attrs,
                spec,
                section_ver,
                dc.node_border,
                colors.text,
                system,
            );
        }
        if !content.methods.is_empty() {
            y = push_member_section(
                &mut items,
                rect,
                y,
                &content.methods,
                spec,
                section_ver,
                dc.node_border,
                colors.text,
                system,
            );
        }
        let _ = y;
    }
    items.extend(labels);
    (items, grid.width, grid.height)
}

fn draw_marker(
    items: &mut Vec<DrawItem>,
    marker: ClassMarker,
    tip: (f32, f32),
    from: (f32, f32),
    spec: &DiagramSpec,
    color: Color,
    page_bg: Color,
) {
    let Some((ux, uy, px, py)) = direction(tip, from) else {
        return;
    };
    let size = spec.font_size * 0.62;
    match marker {
        ClassMarker::None => {}
        ClassMarker::Arrow => {
            let base = (tip.0 - ux * size, tip.1 - uy * size);
            let half = size * 0.45;
            items.push(DrawItem::Lines {
                lines: vec![
                    (tip, (base.0 + px * half, base.1 + py * half)),
                    (tip, (base.0 - px * half, base.1 - py * half)),
                ],
                width: spec.edge_width,
                color,
            });
        }
        ClassMarker::Triangle => {
            let base = (tip.0 - ux * size, tip.1 - uy * size);
            let half = size * 0.45;
            let points = vec![
                tip,
                (base.0 + px * half, base.1 + py * half),
                (base.0 - px * half, base.1 - py * half),
            ];
            items.push(DrawItem::Polygon {
                points: points.clone(),
                color: page_bg,
            });
            items.push(DrawItem::Lines {
                lines: segments(&points, true),
                width: spec.edge_width,
                color,
            });
        }
        ClassMarker::FilledDiamond | ClassMarker::HollowDiamond => {
            let len = size * 1.25;
            let half = size * 0.4;
            let back = (tip.0 - ux * len, tip.1 - uy * len);
            let mid = (tip.0 - ux * len / 2.0, tip.1 - uy * len / 2.0);
            let points = vec![
                tip,
                (mid.0 + px * half, mid.1 + py * half),
                back,
                (mid.0 - px * half, mid.1 - py * half),
            ];
            if marker == ClassMarker::FilledDiamond {
                items.push(DrawItem::Polygon { points, color });
            } else {
                items.push(DrawItem::Polygon {
                    points: points.clone(),
                    color: page_bg,
                });
                items.push(DrawItem::Lines {
                    lines: segments(&points, true),
                    width: spec.edge_width,
                    color,
                });
            }
        }
    }
}
