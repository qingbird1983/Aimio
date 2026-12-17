//! Flowchart 路由几何测试：正交性、圆角、端口、避让、标签、方向与确定性（Q-151）。

use cpui::{Color, FontSystem, Rect};

use super::super::layout::{DrawItem, TextBlock, layout as diagram_layout, wrap_text};
use super::super::parse::{Diagram, Flow, Shape, parse};
use super::BASE_EDGE_LABEL_SIZE;
use super::graph::{EdgeKind, Graph, build};
use super::node::node_size;
use super::route::{Route, route_edges};
use crate::preview::document_theme::{DiagramSpec, ReadingStyle};
use crate::preview::fonts::document_fonts;

pub(super) fn system() -> FontSystem {
    FontSystem::new(&document_fonts()).expect("fonts")
}

pub(super) struct Fixture {
    pub(super) flow: Flow,
    pub(super) spec: DiagramSpec,
    pub(super) sizes: Vec<(f32, f32)>,
    pub(super) blocks: Vec<Option<TextBlock>>,
    pub(super) graph: Graph,
    pub(super) routes: Vec<Route>,
}

pub(super) fn fixture(source: &str) -> Fixture {
    let system = system();
    let colors = ReadingStyle::with_defaults(false);
    let spec = colors.typo.diagram;
    let Diagram::Flow(flow) = parse(source).expect("parses") else {
        panic!("expected flow");
    };
    let labels: Vec<TextBlock> = flow
        .nodes
        .iter()
        .map(|n| wrap_text(&n.label, spec.font_size, spec.node_label_max, &system))
        .collect();
    let sizes: Vec<(f32, f32)> = flow
        .nodes
        .iter()
        .zip(&labels)
        .map(|(n, l)| node_size(n.shape, l, &spec))
        .collect();
    let edge_max = 120.0 * spec.edge_label_size / BASE_EDGE_LABEL_SIZE;
    let blocks: Vec<Option<TextBlock>> = flow
        .edges
        .iter()
        .map(|e| {
            if e.label.is_empty() {
                None
            } else {
                let b = wrap_text(&e.label, spec.edge_label_size, edge_max, &system);
                if b.lines.is_empty() { None } else { Some(b) }
            }
        })
        .collect();
    let edge_labels: Vec<Option<(f32, f32)>> = blocks
        .iter()
        .map(|b| b.as_ref().map(|x| (x.width + 12.0, x.height + 6.0)))
        .collect();
    let graph = build(&flow, &sizes, &edge_labels, &spec);
    let routes = route_edges(&graph);
    Fixture {
        flow,
        spec,
        sizes,
        blocks,
        graph,
        routes,
    }
}

impl Fixture {
    pub(super) fn points(&self, ei: usize) -> Vec<(f32, f32)> {
        self.routes[ei]
            .points
            .iter()
            .map(|&(c, p)| self.graph.map(c, p))
            .collect()
    }

    pub(super) fn node_rects(&self) -> Vec<Rect> {
        self.graph
            .nodes
            .iter()
            .zip(&self.sizes)
            .map(|(node, &(w, h))| {
                let (cx, cy) = self.graph.map(node.cross, node.primary);
                Rect::new(cx - w / 2.0, cy - h / 2.0, w, h)
            })
            .collect()
    }

    pub(super) fn anchor(&self, ei: usize) -> (f32, f32) {
        let a = self.routes[ei].label_anchor;
        self.graph.map(a.0, a.1)
    }
}

pub(super) fn assert_orthogonal(points: &[(f32, f32)]) {
    assert!(points.len() >= 2, "route needs at least two points");
    for pair in points.windows(2) {
        let dx = (pair[1].0 - pair[0].0).abs();
        let dy = (pair[1].1 - pair[0].1).abs();
        assert!(
            dx < 0.01 || dy < 0.01,
            "non-orthogonal segment {:?} -> {:?}",
            pair[0],
            pair[1]
        );
        assert!(
            dx > 0.01 || dy > 0.01,
            "zero-length segment at {:?}",
            pair[0]
        );
    }
}

fn segment_hits_rect(a: (f32, f32), b: (f32, f32), r: Rect) -> bool {
    let eps = 0.5;
    let x0 = r.x + eps;
    let x1 = r.x + r.w - eps;
    let y0 = r.y + eps;
    let y1 = r.y + r.h - eps;
    let lo_x = a.0.min(b.0);
    let hi_x = a.0.max(b.0);
    let lo_y = a.1.min(b.1);
    let hi_y = a.1.max(b.1);
    hi_x > x0 && lo_x < x1 && hi_y > y0 && lo_y < y1
}

pub(super) fn assert_clear_of_nodes(points: &[(f32, f32)], rects: &[Rect]) {
    for pair in points.windows(2) {
        for &rect in rects {
            assert!(
                !segment_hits_rect(pair[0], pair[1], rect),
                "segment {:?} -> {:?} crosses node {:?}",
                pair[0],
                pair[1],
                rect
            );
        }
    }
}

pub(super) fn assert_anchor_clear(f: &Fixture, ei: usize) {
    if f.blocks[ei].is_none() {
        return;
    }
    let a = f.anchor(ei);
    for rect in f.node_rects() {
        let inside = a.0 > rect.x + 0.5
            && a.0 < rect.x + rect.w - 0.5
            && a.1 > rect.y + 0.5
            && a.1 < rect.y + rect.h - 0.5;
        assert!(!inside, "label anchor {a:?} inside node {rect:?}");
    }
}

pub(super) fn assert_all_finite(items: &[DrawItem]) {
    let ok = |v: f32| v.is_finite();
    for item in items {
        match item {
            DrawItem::Fill { rect, .. } | DrawItem::Outline { rect, .. } => {
                assert!(ok(rect.x) && ok(rect.y) && ok(rect.w) && ok(rect.h));
            }
            DrawItem::Polygon { points, .. } => {
                assert!(points.iter().all(|p| ok(p.0) && ok(p.1)));
            }
            DrawItem::Lines { lines, .. } => {
                assert!(
                    lines
                        .iter()
                        .all(|(a, b)| ok(a.0) && ok(a.1) && ok(b.0) && ok(b.1))
                );
            }
            DrawItem::Polyline { points, .. } => {
                assert!(points.iter().all(|p| ok(p.0) && ok(p.1)));
            }
            DrawItem::Text {
                x, baseline, size, ..
            } => assert!(ok(*x) && ok(*baseline) && ok(*size)),
        }
    }
}

#[test]
fn flowchart_edges_are_orthogonal_rounded_polylines() {
    let source = "flowchart TD\n\
         A[开始编辑] --> B{预览模式?}\n\
         B -->|是| C[实时渲染 Widget]\n\
         B -->|否| D[源码高亮]\n\
         C --> E[导出 HTML]\n\
         D --> E\n\
         E --> F[结束]\n";
    let f = fixture(source);
    let rects = f.node_rects();
    for ei in 0..f.routes.len() {
        let pts = f.points(ei);
        assert_orthogonal(&pts);
        // 端点落在形状边界上（菱形/圆的边界点在内接矩形内），只检查非端点节点。
        let edge = &f.flow.edges[ei];
        let others: Vec<Rect> = rects
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != edge.from && *i != edge.to)
            .map(|(_, r)| *r)
            .collect();
        assert_clear_of_nodes(&pts, &others);
        assert_anchor_clear(&f, ei);
    }

    let system = system();
    let colors = ReadingStyle::with_defaults(false);
    let diagram = parse(source).expect("parses");
    let out = diagram_layout(&diagram, &colors, 600.0, Color::hex(0xffffff), &system);
    let polylines: Vec<Vec<(f32, f32)>> = out
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Polyline {
                points,
                radius,
                dash,
                ..
            } => {
                assert!(*radius > 0.0);
                assert!(dash.is_none());
                Some(points.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(polylines.len(), f.flow.edges.len(), "one polyline per edge");
    let mut terminal_dirs: Vec<(f32, f32)> = Vec::new();
    for pts in &polylines {
        assert_orthogonal(pts);
        let last = pts.len() - 1;
        for (a, b) in [(pts[0], pts[1]), (pts[last - 1], pts[last])] {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = (dx * dx + dy * dy).sqrt();
            terminal_dirs.push((dx / len, dy / len));
        }
    }
    // 3 点多边形为实心箭头：方向必须等于某条折线的首段/末段方向。
    let mut arrows = 0;
    for item in &out.items {
        if let DrawItem::Polygon { points, .. } = item
            && points.len() == 3
        {
            arrows += 1;
            let base = (
                (points[1].0 + points[2].0) / 2.0,
                (points[1].1 + points[2].1) / 2.0,
            );
            let (dx, dy) = (points[0].0 - base.0, points[0].1 - base.1);
            let len = (dx * dx + dy * dy).sqrt();
            let dir = (dx / len, dy / len);
            assert!(
                terminal_dirs
                    .iter()
                    .any(|t| t.0 * dir.0 + t.1 * dir.1 > 0.98),
                "arrow direction {dir:?} must match a terminal segment"
            );
        }
    }
    assert!(arrows > 0, "expected arrow heads");
    // 标签底色存在（压线遮罩）。
    assert!(out.items.iter().any(
        |item| matches!(item, DrawItem::Text { text, background, .. } if text == "是" && background.is_some())
    ));
    assert_all_finite(&out.items);
}

#[test]
fn flowchart_four_directions_rank_order_and_geometry() {
    for dir in ["TD", "BT", "LR", "RL"] {
        let source = format!("flowchart {dir}\nA --> B\nB --> C\n");
        let f = fixture(&source);
        let centers: Vec<(f32, f32)> = f
            .graph
            .nodes
            .iter()
            .map(|n| f.graph.map(n.cross, n.primary))
            .collect();
        let vertical = dir == "TD" || dir == "BT";
        let forward = dir == "TD" || dir == "LR";
        for i in 0..2 {
            let (a, b) = (centers[i], centers[i + 1]);
            let delta = if vertical { b.1 - a.1 } else { b.0 - a.0 };
            if forward {
                assert!(delta > 0.0, "{dir}: rank must advance positively");
            } else {
                assert!(delta < 0.0, "{dir}: rank must advance negatively");
            }
        }
        for ei in 0..f.routes.len() {
            let pts = f.points(ei);
            assert_orthogonal(&pts);
            assert_anchor_clear(&f, ei);
        }
    }
}

#[test]
fn ports_spread_and_follow_shape_boundaries() {
    let f = fixture(
        "flowchart TD\n\
         A{判断} --> B[甲]\n\
         A --> C((圆))\n\
         B --> C\n",
    );
    let a_out0 = f.routes[0].points[0];
    let a_out1 = f.routes[1].points[0];
    assert!(
        (a_out0.0 - a_out1.0).abs() > 1.0,
        "fan-out ports must spread on the cross axis"
    );
    let diamond = &f.graph.nodes[0];
    for p in [a_out0, a_out1] {
        let dx = (p.0 - diamond.cross).abs() / (diamond.cross_size / 2.0);
        let dy = (p.1 - diamond.primary).abs() / (diamond.primary_size / 2.0);
        assert!(
            (dx + dy - 1.0).abs() < 0.02,
            "diamond port {p:?} must lie on the diamond edge"
        );
    }
    let c_in0 = *f.routes[1].points.last().unwrap();
    let c_in1 = *f.routes[2].points.last().unwrap();
    assert!((c_in0.0 - c_in1.0).abs() > 1.0, "fan-in ports must spread");
    let circle = &f.graph.nodes[2];
    let r = circle.cross_size.min(circle.primary_size) / 2.0;
    for p in [c_in0, c_in1] {
        let d = ((p.0 - circle.cross).powi(2) + (p.1 - circle.primary).powi(2)).sqrt();
        assert!(
            (d - r).abs() < 0.1,
            "circle port {p:?} must lie on the circle"
        );
    }

    // 横向布局：胶囊按半圆端点、六边形按斜边收窄。
    let f = fixture(
        "flowchart LR\n\
         A --> S([胶囊])\n\
         B --> S\n\
         A --> H{{六边形}}\n\
         B --> H\n",
    );
    let stadium = &f.graph.nodes[1];
    assert_eq!(stadium.shape, Shape::Stadium);
    let r = stadium.cross_size / 2.0;
    let cap_primary = stadium.primary - (stadium.primary_size / 2.0 - r);
    for ei in [0, 1] {
        let p = *f.routes[ei].points.last().unwrap();
        let d = ((p.0 - stadium.cross).powi(2) + (p.1 - cap_primary).powi(2)).sqrt();
        assert!(
            (d - r).abs() < 0.1,
            "stadium port {p:?} must lie on the cap arc"
        );
    }
    let hexagon = &f.graph.nodes[3];
    assert_eq!(hexagon.shape, Shape::Hexagon);
    let inset = (hexagon.primary_size * 0.18).min(16.0);
    for ei in [2, 3] {
        let p = *f.routes[ei].points.last().unwrap();
        let t = ((p.0 - hexagon.cross).abs() / (hexagon.cross_size / 2.0)).clamp(0.0, 1.0);
        let expected = hexagon.primary - (hexagon.primary_size / 2.0 - inset * t);
        assert!(
            (p.1 - expected).abs() < 0.1,
            "hexagon port {p:?} must lie on the slanted edge"
        );
    }
}

#[test]
fn long_edge_uses_dummy_and_avoids_middle_node() {
    let f = fixture("flowchart TD\nA --> B\nB --> C\nA --> C\n");
    let ei = f
        .flow
        .edges
        .iter()
        .position(|e| e.from == 0 && e.to == 2)
        .expect("long edge");
    assert_eq!(f.graph.edges[ei].kind, EdgeKind::Forward);
    assert_eq!(
        f.graph.edges[ei].dummies.len(),
        1,
        "one dummy on middle rank"
    );
    let pts = f.points(ei);
    assert_orthogonal(&pts);
    let rects = f.node_rects();
    assert_clear_of_nodes(&pts, &rects[1..2]);
    assert!(!pts.is_empty());
}
