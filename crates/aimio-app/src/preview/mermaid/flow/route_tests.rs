//! Flowchart 路由测试（二）：回边、自环、平行边、线型、确定性、缩略与子图让位。

use cpui::{Color, Rect};

use super::super::layout::{DrawItem, layout as diagram_layout};
use super::super::parse::{Diagram, parse};
use super::graph::EdgeKind;
use super::layout_flow;
use super::tests::{
    assert_all_finite, assert_anchor_clear, assert_clear_of_nodes, assert_orthogonal, fixture,
    system,
};
use crate::preview::document_theme::ReadingStyle;
#[test]
fn back_edge_uses_outer_corridor() {
    let f = fixture("flowchart TD\nA --> B\nB -->|回| A\n");
    let ei = f
        .flow
        .edges
        .iter()
        .position(|e| e.label == "回")
        .expect("back edge");
    assert_eq!(f.graph.edges[ei].kind, EdgeKind::Back);
    let pts = f.points(ei);
    assert_orthogonal(&pts);
    assert_clear_of_nodes(&pts, &f.node_rects());
    // 外侧 corridor：至少一侧越过所有节点 + 20。
    let min_cross = f
        .graph
        .nodes
        .iter()
        .map(|n| (n.cross - n.cross_size / 2.0).min(n.cross + n.cross_size / 2.0))
        .fold(f32::INFINITY, f32::min);
    let max_cross = f
        .graph
        .nodes
        .iter()
        .map(|n| (n.cross - n.cross_size / 2.0).max(n.cross + n.cross_size / 2.0))
        .fold(f32::NEG_INFINITY, f32::max);
    let canonical: Vec<(f32, f32)> = f.routes[ei].points.clone();
    assert!(
        canonical
            .iter()
            .any(|p| p.0 < min_cross - 20.0 || p.0 > max_cross + 20.0),
        "back edge must detour outside the node cross bounds"
    );
    assert_anchor_clear(&f, ei);
}

#[test]
fn self_loops_expand_without_overlap() {
    let f = fixture("flowchart TD\nA --> A\nA -->|循环| A\n");
    assert!(f.graph.edges.iter().all(|e| e.kind == EdgeKind::SelfLoop));
    for ei in 0..2 {
        let pts = f.points(ei);
        assert_orthogonal(&pts);
        assert_clear_of_nodes(&pts, &f.node_rects());
        assert_anchor_clear(&f, ei);
    }
    let outer0 = f.routes[0]
        .points
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max);
    let outer1 = f.routes[1]
        .points
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        outer1 > outer0 + 1.0,
        "second self loop must expand outward"
    );
}

#[test]
fn parallel_labeled_edges_separate_paths_and_labels() {
    let f = fixture("flowchart TD\nA -->|第一次| B\nA -->|第二次| B\n");
    assert_eq!(f.routes.len(), 2);
    let p0 = f.points(0);
    let p1 = f.points(1);
    assert_orthogonal(&p0);
    assert_orthogonal(&p1);
    assert_ne!(p0, p1, "parallel edges must not overlap");
    for ei in 0..2 {
        assert_clear_of_nodes(&f.points(ei), &f.node_rects());
        assert_anchor_clear(&f, ei);
    }
    let a0 = f.anchor(0);
    let a1 = f.anchor(1);
    assert!((a0.0 - a1.0).abs() + (a0.1 - a1.1).abs() > 1.0);
    let boxes: Vec<Rect> = (0..2)
        .map(|ei| {
            let block = f.blocks[ei].as_ref().expect("label block");
            let a = f.anchor(ei);
            let (w, h) = (block.width + 12.0, block.height + 6.0);
            Rect::new(a.0 - w / 2.0, a.1 - h / 2.0, w, h)
        })
        .collect();
    let (r0, r1) = (boxes[0], boxes[1]);
    let disjoint =
        r0.x + r0.w <= r1.x || r1.x + r1.w <= r0.x || r0.y + r0.h <= r1.y || r1.y + r1.h <= r0.y;
    assert!(
        disjoint,
        "parallel labels must not overlap: {r0:?} vs {r1:?}"
    );
}

#[test]
fn line_styles_and_heads_are_preserved() {
    let source = "flowchart LR\n\
         A -.-> B\n\
         B ==> C\n\
         C <--> D\n\
         D o--o E\n\
         E x--x F\n\
         A ~~~ G\n";
    let f = fixture(source);
    assert_eq!(f.flow.edges.len(), 6);
    let system = system();
    let colors = ReadingStyle::with_defaults(false);
    let diagram = parse(source).expect("parses");
    let out = diagram_layout(&diagram, &colors, 600.0, Color::hex(0xffffff), &system);
    let polylines: Vec<(bool, f32)> = out
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Polyline { dash, width, .. } => Some((dash.is_some(), *width)),
            _ => None,
        })
        .collect();
    assert_eq!(polylines.len(), 5, "hidden edge is not drawn");
    assert!(polylines[0].0, "dotted edge keeps dash");
    assert!((polylines[1].1 - f.spec.edge_width * 2.0).abs() < 0.01);
    assert!(!polylines[2].0 && !polylines[3].0 && !polylines[4].0);
    let arrow_polygons = out
        .items
        .iter()
        .filter(|item| matches!(item, DrawItem::Polygon { points, .. } if points.len() == 3))
        .count();
    // A-.->B、B==>C 各 1，C<-->D 双向 2。
    assert_eq!(arrow_polygons, 4);
    for ei in 0..f.routes.len() {
        if f.flow.edges[ei].line != super::super::parse::Line::Hidden {
            assert_orthogonal(&f.points(ei));
        }
    }
}

#[test]
fn layout_is_deterministic_and_bounded_for_large_graph() {
    let mut source = String::from("flowchart TD\nsubgraph 组\nN0\nN1\nN2\nend\n");
    for i in 0..20 {
        source.push_str(&format!("N{} --> N{}\n", i, (i + 1) % 20));
    }
    for k in 2..6 {
        for i in 0..5 {
            source.push_str(&format!("N{} --> N{}\n", i * 3, (i * 3 + k) % 20));
        }
    }
    let f1 = fixture(&source);
    let f2 = fixture(&source);
    assert!(f1.flow.nodes.len() >= 20);
    for (r1, r2) in f1.routes.iter().zip(&f2.routes) {
        assert_eq!(r1.points, r2.points);
        assert!(r1.label_anchor.0 == r2.label_anchor.0 && r1.label_anchor.1 == r2.label_anchor.1);
    }
    for ei in 0..f1.routes.len() {
        let pts = f1.points(ei);
        assert_orthogonal(&pts);
    }
    let system = system();
    let colors = ReadingStyle::with_defaults(false);
    let d1 = parse(&source).expect("parses");
    let d2 = parse(&source).expect("parses");
    let o1 = diagram_layout(&d1, &colors, 800.0, Color::hex(0xffffff), &system);
    let o2 = diagram_layout(&d2, &colors, 800.0, Color::hex(0xffffff), &system);
    assert_eq!(format!("{:?}", o1.items), format!("{:?}", o2.items));
    assert!(
        o1.items.len() < 4000,
        "bounded draw items: {}",
        o1.items.len()
    );
    assert_all_finite(&o1.items);
}

#[test]
fn still_thumb_scale_keeps_flowchart_finite() {
    let system = system();
    let base = ReadingStyle::with_defaults(true);
    let colors = ReadingStyle {
        typo: base.typo.scaled(0.25),
        ..base
    };
    let diagram =
        parse("flowchart LR\nA[开始] -->|完成| B{判断}\nB --> C((结束))\n").expect("parses");
    let (items, width, height) = layout_flow(
        match &diagram {
            Diagram::Flow(flow) => flow,
            _ => panic!("expected flow"),
        },
        &colors,
        &system,
        Color::hex(0x000000),
    );
    assert!(width.is_finite() && height.is_finite());
    assert_all_finite(&items);
}

#[test]
fn subgraph_box_keeps_non_members_outside() {
    let f = fixture(
        "flowchart LR\n\
         subgraph 处理组\n\
         S[开始] --> P(处理)\n\
         P --> J{判断}\n\
         end\n\
         J -->|完成| D([胶囊形])\n\
         J -.-> E((结束))\n\
         P ==> H{{六边形}}\n\
         H --> C[(存储)]\n",
    );
    assert_eq!(f.flow.groups.len(), 1);
    let members = &f.flow.groups[0].members;
    let rects = f.node_rects();
    let pad = f.spec.cluster_pad;
    let first = rects[members[0]];
    let (mut left, mut right) = (first.x, first.x + first.w);
    let (mut top, mut bottom) = (first.y, first.y + first.h);
    for &mi in members.iter().skip(1) {
        let r = rects[mi];
        left = left.min(r.x);
        right = right.max(r.x + r.w);
        top = top.min(r.y);
        bottom = bottom.max(r.y + r.h);
    }
    let group_box = Rect::new(
        left - pad,
        top - pad - 24.0,
        right - left + pad * 2.0,
        bottom - top + pad * 2.0 + 24.0,
    );
    for (i, r) in rects.iter().enumerate() {
        if members.contains(&i) {
            continue;
        }
        let overlaps = r.x + 0.5 < group_box.x + group_box.w
            && r.x + r.w - 0.5 > group_box.x
            && r.y + 0.5 < group_box.y + group_box.h
            && r.y + r.h - 0.5 > group_box.y;
        assert!(
            !overlaps,
            "non-member node {i} {:?} overlaps subgraph box {:?}",
            r, group_box
        );
    }
}
