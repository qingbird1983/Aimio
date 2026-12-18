//! Mermaid 解析/布局/缓存测试（W3）。

use std::rc::Rc;

use cpui::FontSystem;

use super::MermaidCache;
use super::layout::{DiagramLayout, DrawItem, layout};
use super::parse::{
    Cardinality, ClassMarker, Diagram, Event, MermaidError, Shape, StateKind, parse,
};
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
        parse("mindmap\nroot((主题))"),
        Err(MermaidError::UnsupportedDiagram(kind)) if kind == "mindmap"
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
            .layout("unknownDiagram\nA <|-- B", &light, 600.0, bg, &system)
            .is_err()
    );
    assert!(
        cache
            .layout("unknownDiagram\nA <|-- B", &light, 600.0, bg, &system)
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

#[test]
fn class_diagram_parses_members_relations_and_multiplicity() {
    let Diagram::Class(class) = parse(
        "classDiagram\n\
         class Animal {\n\
           +String name\n\
           +eat()\n\
         }\n\
         Animal <|-- Duck : extends\n\
         Animal o-- Wing\n\
         Duck *-- Beak\n\
         Duck --> Pond : swims\n\
         Duck ..> Logger\n\
         Duck ..|> Swimmable\n\
         class List~T~\n\
         List : +int size\n\
         Customer \"1\" --> \"*\" Order : places\n",
    )
    .expect("parses") else {
        panic!("expected class diagram");
    };
    let names: Vec<&str> = class.classes.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"Animal") && names.contains(&"List"));
    assert!(!names.iter().any(|name| name.contains('~')));
    let animal = class.classes.iter().find(|c| c.name == "Animal").unwrap();
    assert!(animal.members.iter().any(|m| m == "+String name"));
    assert!(animal.members.iter().any(|m| m == "+eat()"));
    let list = class.classes.iter().find(|c| c.name == "List").unwrap();
    assert_eq!(list.members, vec!["+int size".to_owned()]);
    let name_of = |idx: usize| class.classes[idx].name.as_str();
    let find = |from: &str, to: &str| {
        class
            .relations
            .iter()
            .find(|r| name_of(r.from) == from && name_of(r.to) == to)
            .unwrap_or_else(|| panic!("missing relation {from} -> {to}"))
    };
    let inherits = find("Animal", "Duck");
    assert_eq!(inherits.marker, ClassMarker::Triangle);
    assert!(inherits.marker_at_from && inherits.label == "extends" && !inherits.dashed);
    assert_eq!(find("Animal", "Wing").marker, ClassMarker::HollowDiamond);
    assert_eq!(find("Duck", "Beak").marker, ClassMarker::FilledDiamond);
    assert_eq!(find("Duck", "Pond").marker, ClassMarker::Arrow);
    assert!(find("Duck", "Logger").dashed);
    let realization = find("Swimmable", "Duck");
    assert!(realization.marker == ClassMarker::Triangle && realization.dashed);
    let multi = find("Customer", "Order");
    assert_eq!(multi.from_multiplicity.as_deref(), Some("1"));
    assert_eq!(multi.to_multiplicity.as_deref(), Some("*"));

    let layout =
        layout_ok("classDiagram\nclass A {\n +int x\n +run()\n}\nclass B\nA <|-- B : label\n");
    assert!(layout.width > 60.0 && layout.height > 60.0);
    assert!(has_text(&layout, "A") && has_text(&layout, "B"));
    assert!(has_text(&layout, "+int x") && has_text(&layout, "+run()"));
    assert!(has_text(&layout, "label"));
    assert!(
        layout
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Outline { .. }))
    );
}

#[test]
fn state_diagram_parses_start_end_labels_and_ignores_compound_body() {
    let Diagram::State(state) = parse(
        "stateDiagram-v2\n\
         state \"空闲\" as Idle\n\
         state Active {\n\
           [*] --> Busy\n\
         }\n\
         [*] --> Idle\n\
         Idle --> Active : 启动\n\
         Active --> [*]\n\
         -- 说明文字\n",
    )
    .expect("parses") else {
        panic!("expected state diagram");
    };
    let idle = state.states.iter().find(|s| s.id == "Idle").unwrap();
    assert_eq!(idle.label, "空闲");
    assert!(!state.states.iter().any(|s| s.id == "Busy"));
    assert!(state.states.iter().any(|s| s.kind == StateKind::Start));
    assert!(state.states.iter().any(|s| s.kind == StateKind::End));
    assert_eq!(state.transitions.len(), 3);
    assert!(state.transitions.iter().any(|t| t.label == "启动"));
    assert!(parse("stateDiagram\n[*] --> A\n").is_ok());

    let layout = layout_ok(
        "stateDiagram-v2\nstate \"空闲\" as Idle\n[*] --> Idle\nIdle --> Done : 完成\nDone --> [*]\n",
    );
    assert!(layout.width > 40.0 && layout.height > 80.0);
    assert!(has_text(&layout, "空闲") && has_text(&layout, "完成"));
    assert!(
        layout
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Polygon { .. }))
    );
    assert!(
        layout
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Outline { radius, .. } if *radius > 2.0))
    );
}

#[test]
fn er_diagram_parses_attributes_cardinality_and_implicit_entities() {
    let Diagram::Er(er) = parse(
        "erDiagram\n\
         CUSTOMER {\n\
           string id PK\n\
           string email UK\n\
           string customer_id FK\n\
         }\n\
         CUSTOMER ||--o{ ORDER : places\n\
         ORDER ||..|{ LINE_ITEM\n",
    )
    .expect("parses") else {
        panic!("expected er diagram");
    };
    let customer = er.entities.iter().find(|e| e.name == "CUSTOMER").unwrap();
    assert_eq!(customer.attributes.len(), 3);
    assert_eq!(customer.attributes[0].text(), "string id PK");
    assert!(customer.attributes[1].keys.contains(&"UK".to_owned()));
    assert!(er.entities.iter().any(|e| e.name == "ORDER"));
    assert!(er.entities.iter().any(|e| e.name == "LINE_ITEM"));
    assert_eq!(er.relations.len(), 2);
    let places = &er.relations[0];
    assert_eq!(places.from_cardinality, Cardinality::One);
    assert_eq!(places.to_cardinality, Cardinality::ZeroOrMany);
    assert_eq!(places.label, "places");
    assert!(!places.dashed);
    let line = &er.relations[1];
    assert_eq!(line.from_cardinality, Cardinality::One);
    assert_eq!(line.to_cardinality, Cardinality::OneOrMany);
    assert!(line.dashed);

    let layout = layout_ok(
        "erDiagram\nCUSTOMER {\n string id PK\n string name\n}\nCUSTOMER ||--o{ ORDER : places\n",
    );
    assert!(layout.width > 60.0 && layout.height > 60.0);
    assert!(has_text(&layout, "CUSTOMER") && has_text(&layout, "ORDER"));
    assert!(has_text(&layout, "string id PK"));
    assert!(has_text(&layout, "places"));
    assert!(has_text(&layout, "0..*"));
    assert!(
        layout
            .items
            .iter()
            .any(|item| matches!(item, DrawItem::Lines { .. }))
    );
}

#[test]
fn new_diagrams_fail_cleanly_on_empty_input_and_node_limit() {
    assert!(matches!(
        parse("classDiagram\n"),
        Err(MermaidError::ParseFailed(_))
    ));
    assert!(matches!(
        parse("stateDiagram-v2\n-- only note\n"),
        Err(MermaidError::ParseFailed(_))
    ));
    assert!(matches!(
        parse("erDiagram\n"),
        Err(MermaidError::ParseFailed(_))
    ));
    let many = format!(
        "classDiagram\n{}",
        (0..301)
            .map(|i| format!("class C{i}\n"))
            .collect::<String>()
    );
    assert!(matches!(parse(&many), Err(MermaidError::TooManyNodes)));
    let too_many_edges = format!("stateDiagram\n{}", "A --> B\n".repeat(501));
    assert!(matches!(
        parse(&too_many_edges),
        Err(MermaidError::TooManyEdges)
    ));
}

#[test]
fn flowchart_rejects_too_many_nodes_without_edges() {
    let many = format!(
        "flowchart TD\n{}",
        (0..301).map(|i| format!("n{i}\n")).collect::<String>()
    );
    assert!(
        matches!(parse(&many), Err(MermaidError::TooManyNodes)),
        "node-only flowcharts must hit the node cap without relying on edges"
    );
    let below = format!(
        "flowchart TD\n{}",
        (0..300).map(|i| format!("n{i}\n")).collect::<String>()
    );
    assert!(parse(&below).is_ok(), "node count at the cap remains valid");
}
