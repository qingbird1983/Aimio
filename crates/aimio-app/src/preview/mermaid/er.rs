//! erDiagram 布局与绘制项：实体框（实体名/属性区）、关系连线、基数标记与标签。

use cpui::FontSystem;

use super::graph::{
    compute_ranks, edge_points, layered, points_center, push_edge_line, push_label, push_line,
};
use super::layout::{DrawItem, TextBlock, push_centered_block, single_line};
use super::parse::ErDiagram;
use crate::preview::document_theme::ReadingStyle;

struct EntityContent {
    name: TextBlock,
    attrs: Vec<TextBlock>,
}

struct Metrics {
    header_h: f32,
    attr_h: f32,
    w: f32,
}

pub(super) fn layout_er(
    diagram: &ErDiagram,
    colors: &ReadingStyle,
    system: &FontSystem,
    page_bg: cpui::Color,
) -> (Vec<DrawItem>, f32, f32) {
    let spec = &colors.typo.diagram;
    let dc = &colors.diagram;
    if diagram.entities.is_empty() {
        return (Vec::new(), 1.0, 1.0);
    }
    let contents: Vec<EntityContent> = diagram
        .entities
        .iter()
        .map(|entity| EntityContent {
            name: single_line(&entity.name, spec.font_size, system),
            attrs: entity
                .attributes
                .iter()
                .map(|attr| single_line(&attr.text(), spec.edge_label_size, system))
                .collect(),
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
            let mut inner_w = content.name.width;
            for block in &content.attrs {
                inner_w = inner_w.max(block.width);
            }
            let w = (inner_w + spec.node_pad_x * 2.0).max(spec.font_size * 5.0);
            Metrics {
                header_h,
                attr_h,
                w,
            }
        })
        .collect();
    let sizes: Vec<(f32, f32)> = metrics
        .iter()
        .map(|m| (m.w, m.header_h + m.attr_h))
        .collect();
    let edges: Vec<(usize, usize)> = diagram
        .relations
        .iter()
        .map(|relation| (relation.from, relation.to))
        .collect();
    let ranks = compute_ranks(diagram.entities.len(), &edges);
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
        if let Some((x, y)) = cardinality_pos(&points, true, spec.font_size * 0.65) {
            push_label(
                &mut labels,
                relation.from_cardinality.text(),
                x,
                y,
                spec.edge_label_size,
                colors.caption,
                Some(page_bg),
                system,
            );
        }
        if let Some((x, y)) = cardinality_pos(&points, false, spec.font_size * 0.65) {
            push_label(
                &mut labels,
                relation.to_cardinality.text(),
                x,
                y,
                spec.edge_label_size,
                colors.caption,
                Some(page_bg),
                system,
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
        if !content.attrs.is_empty() {
            let y = rect.y + m.header_h;
            items.push(DrawItem::Lines {
                lines: vec![((rect.x, y), (rect.x + rect.w, y))],
                width: spec.edge_width * 0.75,
                color: dc.node_border,
            });
            let mut cursor = y + section_ver / 2.0;
            for block in &content.attrs {
                push_line(
                    &mut items,
                    block,
                    rect.x + spec.node_pad_x,
                    cursor,
                    colors.text,
                    false,
                    system,
                );
                cursor += block.height;
            }
        }
    }
    items.extend(labels);
    (items, grid.width, grid.height)
}

/// 基数标签位置：靠近端点、沿连线向内 18% 并向法线偏移。
fn cardinality_pos(points: &[(f32, f32)], at_start: bool, offset: f32) -> Option<(f32, f32)> {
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
