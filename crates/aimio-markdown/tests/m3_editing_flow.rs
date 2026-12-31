//! Phase-13 M3：空段落编辑态锚点行与代码块单行快路径布局/查询回归。

use aimio_markdown::document::{DocPos, EditPlanner, PlacePath, import};
use aimio_markdown::query;
use aimio_markdown::scene::Point;
use aimio_markdown::typeset::{Item, LaidDoc, UiState};

mod common;

use common::MockText;

/// 本文件口径：700px 宽阅读列（转发共享桩）。
fn lay(doc: &aimio_markdown::document::RichDoc, editing: bool, ui: &UiState) -> LaidDoc {
    common::lay(doc, 700.0, editing, ui)
}

#[test]
fn empty_paragraph_keeps_caret_hit_and_editing_anchor() {
    let doc = import("First\n").unwrap();
    let first_end = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 5,
    };
    let mut editor = EditPlanner::new(doc.clone());
    editor.select_caret(first_end);
    editor.enter(false).expect("split creates empty paragraph");
    let caret = editor.doc_selection().caret.clone();
    assert_ne!(caret.block, doc.blocks[0].id);
    assert_eq!(caret.offset, 0);

    let laid = lay(&editor.doc, true, &UiState::default());
    assert_eq!(
        query::caret::normalize_caret(&laid, &editor.doc, &caret),
        caret,
        "empty paragraph caret must not normalize back to the first block"
    );
    let rect = query::caret_rect(&laid, &MockText, &caret).expect("caret rect in empty paragraph");
    assert!(rect.height > 1.0);
    let hit = query::caret::hit_editable_pos(
        &laid,
        &editor.doc,
        &MockText,
        Point::new(rect.x + 1.0, rect.y + rect.height * 0.5),
    )
    .expect("empty paragraph is clickable");
    assert_eq!(hit.block, caret.block);
    assert_eq!(hit.offset, 0);

    // 阅读态不生成编辑锚点行（保持阅读排版语义）。
    let reading = lay(&editor.doc, false, &UiState::default());
    assert!(query::caret_rect(&reading, &MockText, &caret).is_none());
}

#[test]
fn caret_font_size_follows_the_text_at_the_caret() {
    let doc = import("# 标题\n\n正文段落\n").expect("import");
    assert!(doc.blocks.len() >= 2, "heading and body blocks");
    let laid = lay(&doc, true, &UiState::default());
    let heading = DocPos {
        block: doc.blocks[0].id,
        path: PlacePath::Text,
        offset: 0,
    };
    let body = DocPos {
        block: doc.blocks[1].id,
        path: PlacePath::Text,
        offset: 0,
    };
    let heading_size = query::caret_font_size(&laid, &heading).expect("heading font size");
    let body_size = query::caret_font_size(&laid, &body).expect("body font size");
    assert!(
        heading_size > body_size,
        "caret font size follows heading ({heading_size}) vs body ({body_size})"
    );
    let heading_rect = query::caret_rect(&laid, &MockText, &heading).expect("heading caret");
    let body_rect = query::caret_rect(&laid, &MockText, &body).expect("body caret");
    assert!(
        heading_rect.height > body_rect.height,
        "heading line box is taller than body"
    );
}

#[test]
fn code_block_fast_path_lays_lines_items_and_leaves() {
    let doc = import("```rust\nfn a() {}\nfn b() {}\n```\n").unwrap();
    let laid = lay(&doc, true, &UiState::default());
    let block = &laid.blocks[0];
    assert_eq!(block.lines.len(), 2);
    assert_eq!(block.leaves.len(), 2);
    assert!(block.lines.iter().all(|line| line.line_h > 1.0));
    let texts: String = block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains("fn a() {}"), "texts={texts:?}");
    assert!(texts.contains("fn b() {}"), "texts={texts:?}");

    // 超宽长行走通用折行回退：产生多个行盒。
    let long = format!("```rust\n{}\n```\n", "let x = 1; ".repeat(40));
    let wide = import(&long).unwrap();
    let wide_laid = lay(&wide, true, &UiState::default());
    assert!(
        wide_laid.blocks[0].lines.len() > 1,
        "wrapped long code line uses generic wrapping"
    );
}
