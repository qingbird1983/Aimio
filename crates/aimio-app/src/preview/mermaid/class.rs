//! classDiagram 布局与绘制项：类框（类名/属性/方法区）、关系连线、标记与多重性。

use cpui::{Color, FontSystem};

use super::graph::{
    compute_ranks, direction, edge_points, layered, points_center, push_edge_line, push_label,
    push_line,
};
use super::layout::{DrawItem, TextBlock, push_centered_block, segments, single_line};
use super::parse::{ClassDiagram, ClassMarker};
use crate::preview::document_theme::{DiagramSpec, ReadingStyle};

struct Content {
    name: TextBlock,
    attrs: Vec<TextBlock>,
    methods: Vec<TextBlock>,
}

struct Metrics {
    header_h: f32,
    attr_h: f32,
    method_h: f32,
    w: f32,
}

pub(super) fn layout_class(
    diagram: &ClassDiagram,
    colors: &ReadingStyle,
    system: &FontSystem,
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
    let metrics: Vec<Metrics> = contents
        .iter()
        .map(|content| {
            let header_h = content.name.height.max(spec.font_size * 1.4) + spec.node_pad_y * 0.8;
            let attr_rows: f32 = content.attrs.iter().map(|block| block.height).sum();
            let attr_h = if content.attrs.is_empty() {
                0.0
            } else {
                attr_rows + section_ver
            };
            let method_rows: f32 = content.methods.iter().map(|block| block.height).sum();
            let method_h = if content.methods.is_empty() {
                0.0
            } else {
                method_rows + section_ver
            };
            let mut inner_w = content.name.width;
            for block in content.attrs.iter().chain(&content.methods) {
                inner_w = inner_w.max(block.width);
            }
            let w = (inner_w + spec.node_pad_x * 2.0).max(spec.font_size * 5.0);
            Metrics {
                header_h,
                attr_h,
                method_h,
                w,
            }
        })
        .collect();
    let sizes: Vec<(f32, f32)> = metrics
        .iter()
        .map(|m| (m.w, m.header_h + m.attr_h + m.method_h))
        .collect();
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
            && let Some((x, y)) = multiplicity_pos(&points, true, spec.font_size * 0.75)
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
            && let Some((x, y)) = multiplicity_pos(&points, false, spec.font_size * 0.75)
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
        let sep_width = spec.edge_width * 0.75;
        if !content.attrs.is_empty() {
            items.push(DrawItem::Lines {
                lines: vec![((rect.x, y), (rect.x + rect.w, y))],
                width: sep_width,
                color: dc.node_border,
            });
            y += section_ver / 2.0;
            for block in &content.attrs {
                push_line(
                    &mut items,
                    block,
                    rect.x + spec.node_pad_x,
                    y,
                    colors.text,
                    false,
                    system,
                );
                y += block.height;
            }
            y += section_ver / 2.0;
        }
        if !content.methods.is_empty() {
            items.push(DrawItem::Lines {
                lines: vec![((rect.x, y), (rect.x + rect.w, y))],
                width: sep_width,
                color: dc.node_border,
            });
            y += section_ver / 2.0;
            for block in &content.methods {
                push_line(
                    &mut items,
                    block,
                    rect.x + spec.node_pad_x,
                    y,
                    colors.text,
                    false,
                    system,
                );
                y += block.height;
            }
            y += section_ver / 2.0;
        }
        let _ = y;
    }
    items.extend(labels);
    (items, grid.width, grid.height)
}

/// 多重性标签位置：靠近端点、沿连线向内 18% 并向法线偏移。
fn multiplicity_pos(points: &[(f32, f32)], at_start: bool, offset: f32) -> Option<(f32, f32)> {
    if points.len() < 2 {
        return None;
    }
    let (p0, p1) = if at_start {
        (points[0], points[1])
    } else {
        (points[points.len() - 1], points[points.len() - 2])
    };
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len <= f32::EPSILON {
        return None;
    }
    let (ux, uy) = (dx / len, dy / len);
    Some((
        p0.0 + dx * 0.18 - uy * offset,
        p0.1 + dy * 0.18 + ux * offset,
    ))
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
