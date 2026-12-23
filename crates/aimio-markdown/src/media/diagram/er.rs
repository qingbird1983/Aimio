//! erDiagram 布局与绘制项：实体框（实体名/属性区）、关系连线、基数标记与标签。

use crate::ports::TextEngine;
use crate::render::diagram::DiagramStyle;

use super::graph::{
    BoxMetrics, compute_ranks, edge_label_pos, edge_points, layered, measure_box, points_center,
    push_edge_line, push_label, push_member_section,
};
use super::layout::{DrawItem, TextBlock, push_centered_block, single_line};
use super::parse::ErDiagram;

struct EntityContent {
    name: TextBlock,
    attrs: Vec<TextBlock>,
}

pub(super) fn layout_er(
    diagram: &ErDiagram,
    colors: &DiagramStyle,
    system: &dyn TextEngine,
    page_bg: crate::scene::Color,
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
    let metrics: Vec<BoxMetrics> = contents
        .iter()
        .map(|content| measure_box(&content.name, &[&content.attrs], spec, section_ver))
        .collect();
    let sizes: Vec<(f32, f32)> = metrics.iter().map(|m| (m.w, m.total_h())).collect();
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
        if let Some((x, y)) = edge_label_pos(&points, true, spec.font_size * 0.65) {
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
        if let Some((x, y)) = edge_label_pos(&points, false, spec.font_size * 0.65) {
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
            push_member_section(
                &mut items,
                rect,
                rect.y + m.header_h,
                &content.attrs,
                spec,
                section_ver,
                dc.node_border,
                colors.text,
                system,
            );
        }
    }
    items.extend(labels);
    (items, grid.width, grid.height)
}
