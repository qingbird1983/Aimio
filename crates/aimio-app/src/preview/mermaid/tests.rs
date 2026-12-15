//! Mermaid 解析/布局/缓存测试（W3）。

use std::rc::Rc;

use cpui::FontSystem;

use super::MermaidCache;
use super::layout::{DiagramLayout, DrawItem, layout};
use super::parse::{Diagram, Event, MermaidError, Shape, parse};
use crate::preview::document_theme::ReadingStyle;
use crate::preview::fonts::document_fonts;

fn system() -> FontSystem {
    FontSystem::new(&document_fonts()).expect("fonts")
}

fn layout_ok(source: &str) -> DiagramLayout {
    let system = system();
    let palette = ReadingStyle::with_defaults(false);
    let diagram = parse(source).expect("parses");
    layout(
        &diagram,
        &palette,
        600.0,
        cpui::Color::hex(0xffffff),
        &system,
    )
}

fn has_text(layout: &DiagramLayout, needle: &str) -> bool {
    layout
        .items
        .iter()
        .any(|item| matches!(item, DrawItem::Text { text, .. } if text.contains(needle)))
}

#[test]
fn flowchart_parses_shapes_edges_labels_and_groups() {
    let Diagram::Flow(flow) = parse(
        "flowchart LR\n\
         A[开始] --> B(处理)\n\
         B -->|完成| C{判断}\n\
         C -.-> D((结束))\n\
         subgraph 子图\n\
         B\n\
         end\n\
         X & Y --> Z",
    )
    .expect("parses") else {
        panic!("expected flow");
    };
    assert_eq!(flow.nodes.len(), 7);
    let shapes: Vec<Shape> = flow.nodes.iter().map(|node| node.shape).collect();
    assert!(shapes.contains(&Shape::Round));
    assert!(shapes.contains(&Shape::Diamond));
    assert!(shapes.contains(&Shape::Circle));
    assert!(
        flow.edges
            .iter()
            .any(|edge| edge.label == "完成" && edge.line == super::parse::Line::Solid)
    );
    assert!(
        flow.edges
            .iter()
            .any(|edge| edge.line == super::parse::Line::Dotted)
    );
    assert_eq!(flow.groups.len(), 1);
    assert_eq!(flow.groups[0].title, "子图");
    assert_eq!(flow.groups[0].members, vec![1]);
    // `X & Y --> Z` 展开为两条边。
    assert!(
        flow.edges
            .iter()
            .filter(|edge| flow.nodes[edge.to].id == "Z")
            .count()
            >= 2
    );
}

#[test]
fn sequence_parses_actors_messages_notes_frames() {
    let Diagram::Sequence(seq) = parse(
        "sequenceDiagram\n\
         participant A as Alice\n\
         actor B as Bob\n\
         autonumber\n\
         A->>+B: Hello\n\
         B-->>A: Hi\n\
         Note over A,B: 思考\n\
         loop 重试\n\
         A->>A: 自己\n\
         end\n\
         B--x-A: 失败",
    )
    .expect("parses") else {
        panic!("expected sequence");
    };
    assert_eq!(seq.actors.len(), 2);
    assert!(seq.actors[1].person);
    assert_eq!(seq.actors[0].label, "Alice");
    assert!(seq.numbered);
    let messages = seq
        .events
        .iter()
        .filter(|event| matches!(event, Event::Message { .. }))
        .count();
    assert_eq!(messages, 4);
    assert!(
        seq.events
            .iter()
            .any(|event| matches!(event, Event::Note { .. }))
    );
    assert!(
        seq.events
            .iter()
            .any(|event| matches!(event, Event::Begin(kind, _) if kind == "loop"))
    );
}

#[test]
fn pie_parses_slices_and_errors_are_reported() {
    let Diagram::Pie(pie) = parse("pie showData\n\"甲\" : 30\n\"乙\" : 70\n").expect("parses")
    else {
        panic!("expected pie");
    };
    assert!(pie.show_data);
    assert_eq!(pie.slices.len(), 2);
    assert!(matches!(
        parse("graph TD\n"),
        Err(MermaidError::ParseFailed(_))
    ));
    assert!(matches!(
        parse("   \n%% only comment\n"),
        Err(MermaidError::Empty)
    ));
    assert!(matches!(
        parse("classDiagram\nA <|-- B"),
        Err(MermaidError::UnsupportedDiagram(kind)) if kind == "classDiagram"
    ));
    let huge = format!("graph TD\n{}", "A --> B\n".repeat(2000));
    assert!(matches!(
        parse(&huge),
        Err(MermaidError::TooLong) | Err(MermaidError::TooManyEdges)
    ));
    let too_many_edges = format!("graph TD\n{}", "A --> B\n".repeat(501));
    assert!(matches!(
        parse(&too_many_edges),
        Err(MermaidError::TooManyEdges)
    ));
}

#[test]
fn layouts_draw_items_for_all_three_diagram_types() {
    let flow = layout_ok("graph TD\nA[开始] --> B{判断}\nB -->|是| C[结束]\nB --> D[结束]\n");
    assert!(flow.width > 40.0 && flow.height > 40.0);
    assert!(has_text(&flow, "开始") && has_text(&flow, "判断"));
    assert!(flow.items.len() > 10);

    let sequence = layout_ok(
        "sequenceDiagram\nparticipant A\nparticipant B\nA->>B: 请求\nNote over A,B: 备注\nB-->>A: 响应\n",
    );
    assert!(sequence.height > 80.0 && sequence.width > 80.0);
    assert!(has_text(&sequence, "请求") && has_text(&sequence, "备注"));
    // 时序图底部重复参与者框：2 参与者 × (顶/底) = 4 个宽 >= 70 的填充框。
    let actor_boxes: Vec<cpui::Rect> = sequence
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Fill { rect, .. } if rect.w >= 70.0 => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(actor_boxes.len(), 4, "top and footer actor boxes");
    assert!(
        actor_boxes
            .iter()
            .filter(|rect| rect.y > sequence.height * 0.5)
            .count()
            >= 2,
        "footer boxes sit at the bottom: {actor_boxes:?}"
    );
    let longer = layout_ok(
        "sequenceDiagram\nparticipant A\nparticipant B\nA->>B: 请求\nB-->>A: 响应\nA->>B: 再请求\nB-->>A: 再响应\n",
    );
    assert!(
        longer.height > sequence.height,
        "more events make it taller"
    );

    let pie = layout_ok("pie title 占比\n\"甲\" : 1\n\"乙\" : 2\n\"丙\" : 3\n");
    assert!(pie.width > 100.0 && pie.height > 60.0);
    let polygons = pie
        .items
        .iter()
        .filter(|item| matches!(item, DrawItem::Polygon { .. }))
        .count();
    assert_eq!(polygons, 3);
    assert!(has_text(&pie, "占比"));
}

#[test]
fn cache_hits_and_keys_on_source_dark_width_and_caches_failures() {
    let system = system();
    let light = ReadingStyle::with_defaults(false);
    let dark = ReadingStyle::with_defaults(true);
    let bg = cpui::Color::hex(0xffffff);
    let mut cache = MermaidCache::default();
    let source = "graph LR\nA --> B\n";
    let first = cache
        .layout(source, &light, 600.0, bg, &system)
        .expect("ok");
    let second = cache
        .layout(source, &light, 600.0, bg, &system)
        .expect("ok");
    assert!(Rc::ptr_eq(&first, &second));
    assert_eq!(cache.len(), 1);
    let _ = cache
        .layout(source, &dark, 600.0, bg, &system)
        .expect("dark key");
    let _ = cache
        .layout(source, &light, 480.0, bg, &system)
        .expect("width key");
    assert_eq!(cache.len(), 3);
    let long = layout_ok(&format!("graph TD\n{}", "A --> B\n".repeat(100)));
    let _ = long;
    // 失败也缓存。
    assert!(
        cache
            .layout("classDiagram\nA <|-- B", &light, 600.0, bg, &system)
            .is_err()
    );
    assert!(
        cache
            .layout("classDiagram\nA <|-- B", &light, 600.0, bg, &system)
            .is_err()
    );
    assert_eq!(cache.len(), 4);
    // 上限 64。
    for i in 0..100 {
        let source = format!("graph LR\nA{i} --> B{i}\n");
        let _ = cache.layout(&source, &light, 600.0, bg, &system);
    }
    assert_eq!(cache.len(), super::CACHE_LIMIT);
    assert_eq!(light.typo.diagram.font_size, 14.0);
}
