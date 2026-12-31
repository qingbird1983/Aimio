//! Phase-29 M2 后端查询：源字节命中/光标/选区与双击展开路由。

use aimio_markdown::document::{BlockKind, SourceSelection, import};
use aimio_markdown::query::{self, SourceExpandKind};
use aimio_markdown::scene::Point;
use aimio_markdown::typeset::UiState;

mod common;

use common::MockText;

#[test]
fn source_selection_text_and_rects_follow_source_bytes() {
    let markdown = "Alpha **beta** gamma\n\nTail\n";
    let doc = import(markdown).expect("import");
    let laid = common::lay(&doc, 700.0, true, &UiState::default());
    let a = markdown.find("Alpha").unwrap();
    let b = markdown.find(" gamma").unwrap() + " gamma".len();
    let selection = SourceSelection::new(b, a);
    assert_eq!(
        query::selection_text_source(&doc, &laid, selection),
        "Alpha **beta** gamma"
    );
    let rects = query::selection_rects_for_source(&doc, &laid, &MockText, selection);
    assert!(!rects.is_empty(), "cross-style source selection has rects");
    assert!(
        rects
            .iter()
            .all(|rect| rect.x.is_finite() && rect.y.is_finite())
    );

    let end = query::selection_text_source(&doc, &laid, SourceSelection::new(0, 999));
    assert_eq!(end, markdown);

    let cjk = import("你好\n").expect("import cjk");
    let cjk_laid = common::lay(&cjk, 700.0, true, &UiState::default());
    let snapped = query::selection_text_source(&cjk, &cjk_laid, SourceSelection::new(2, 5));
    assert_eq!(snapped, "你", "non-boundary endpoints snap left");
}

#[test]
fn hit_source_and_caret_rect_round_trip_on_paragraph() {
    let markdown = "Alpha **beta** gamma\n\nTail\n";
    let doc = import(markdown).expect("import");
    let laid = common::lay(&doc, 700.0, true, &UiState::default());
    let tail = markdown.find("Tail").unwrap();
    for byte in [tail, tail + 1, tail + 3] {
        let rect = query::caret_rect_for_source(&doc, &laid, &MockText, byte)
            .unwrap_or_else(|| panic!("caret rect for source byte {byte}"));
        let point = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        let hit =
            query::hit_source(&doc, &laid, &MockText, point).expect("hit inside tail paragraph");
        assert!(
            (tail..tail + 4).contains(&hit),
            "hit {hit} should land inside Taill source range"
        );
    }

    let table = "| A | B |\n| --- | --- |\n| 1 | 2 |\n";
    let doc = import(table).expect("import table");
    let laid = common::lay(&doc, 700.0, true, &UiState::default());
    for needle in ["A", "B", "1", "2"] {
        let byte = table.find(needle).expect("cell text");
        let rect = query::caret_rect_for_source(&doc, &laid, &MockText, byte)
            .unwrap_or_else(|| panic!("caret rect for table cell {needle}"));
        let point = Point::new(rect.x + 1.0, rect.y + rect.height * 0.5);
        let hit = query::hit_source(&doc, &laid, &MockText, point)
            .unwrap_or_else(|| panic!("table cell hit for {needle}"));
        assert!(
            (byte..byte + 1).contains(&hit),
            "table hit {hit} should map near cell {needle} at {byte}"
        );
    }
}

#[test]
fn double_click_expand_target_routes_by_block_kind_gate() {
    let markdown = "Body text.\n\n```rust\nfn main() {}\n```\n";
    let doc = import(markdown).expect("import");
    let laid = common::lay(&doc, 700.0, true, &UiState::default());
    let body = markdown.find("Body").unwrap();
    let code = markdown.find("fn main").unwrap();
    let body_rect = query::caret_rect_for_source(&doc, &laid, &MockText, body).expect("body caret");
    let code_rect = query::caret_rect_for_source(&doc, &laid, &MockText, code).expect("code caret");
    let point_of =
        |rect: aimio_markdown::scene::Rect| Point::new(rect.x + 2.0, rect.y + rect.height * 0.5);
    let body_id = doc.blocks[0].id;
    let code_id = doc.blocks[1].id;

    assert_eq!(
        query::double_click_expand_target(&doc, &laid, point_of(body_rect), |_| true),
        Some(body_id)
    );
    assert_eq!(
        query::double_click_expand_target(&doc, &laid, point_of(code_rect), |kind| {
            kind == SourceExpandKind::Code
        }),
        Some(code_id)
    );
    assert_eq!(
        query::double_click_expand_target(&doc, &laid, point_of(body_rect), |kind| {
            kind == SourceExpandKind::Code
        }),
        None
    );
    assert_eq!(
        query::double_click_expand_target(&doc, &laid, Point::new(2.0, 99_999.0), |_| true),
        None
    );
}

#[test]
fn expand_kind_covers_every_block_family() {
    let cases = [
        (BlockKind::Paragraph, SourceExpandKind::ParagraphHeading),
        (
            BlockKind::Heading { level: 2 },
            SourceExpandKind::ParagraphHeading,
        ),
        (
            BlockKind::Blockquote { callout: None },
            SourceExpandKind::QuoteCallout,
        ),
        (
            BlockKind::List {
                ordered: false,
                start: None,
            },
            SourceExpandKind::List,
        ),
        (BlockKind::CodeBlock { lang: None }, SourceExpandKind::Code),
        (
            BlockKind::Table {
                align: Vec::new(),
                header: Vec::new(),
                rows: Vec::new(),
            },
            SourceExpandKind::Table,
        ),
        (
            BlockKind::MathBlock {
                tex: "x^2".to_owned(),
            },
            SourceExpandKind::MathDiagram,
        ),
        (
            BlockKind::Image {
                source: "![a](b.png)".to_owned(),
            },
            SourceExpandKind::Image,
        ),
        (
            BlockKind::HtmlBlock {
                raw: "<div></div>".to_owned(),
            },
            SourceExpandKind::Html,
        ),
        (
            BlockKind::Frontmatter {
                raw: "---\na: 1\n---".to_owned(),
            },
            SourceExpandKind::Frontmatter,
        ),
        (
            BlockKind::FootnoteDefinition {
                identifier: "1".to_owned(),
                label: None,
            },
            SourceExpandKind::Footnote,
        ),
        (
            BlockKind::Raw {
                raw: "raw".to_owned(),
            },
            SourceExpandKind::Html,
        ),
    ];
    for (kind, expected) in cases {
        assert_eq!(query::source_expand_kind(&kind), expected, "kind={kind:?}");
    }
    assert_eq!(SourceExpandKind::ALL.len(), 10);
}
