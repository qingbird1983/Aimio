//! Phase-29 统一块级源码展开层：任意顶层块在共享 `SourceDisplay.expanded` 下展开同源源码卡与全文行号。

use aimio_markdown::document::import;
use aimio_markdown::typeset::{Item, SourceDisplay, UiState};

mod common;

#[test]
fn expanded_paragraph_shows_unified_source_card_and_absolute_line_numbers() {
    let markdown = "# Title\n\nPara **bold** text\n\nTail\n";
    let doc = import(markdown).expect("import");
    let paragraph = doc.blocks[1].id;
    let collapsed = common::lay(&doc, 400.0, false, &UiState::default());
    let mut display = SourceDisplay::EMPTY;
    display.expand(paragraph);
    let expanded = common::lay_with_display(&doc, 400.0, false, &UiState::default(), &display);
    assert!(
        expanded.blocks[1].height > collapsed.blocks[1].height + 10.0,
        "expanding a paragraph adds a source card below it"
    );
    let texts: Vec<&str> = expanded.blocks[1]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        texts.contains(&"3"),
        "paragraph starts at absolute document line 3: {texts:?}"
    );
    assert!(
        texts.iter().any(|text| text.contains("Para")) || texts.iter().any(|t| t.contains("bold")),
        "source card shows the block markdown: {texts:?}"
    );

    let editing = common::lay_with_display(&doc, 400.0, true, &UiState::default(), &display);
    assert!((editing.blocks[1].height - expanded.blocks[1].height).abs() < 0.01);
    assert!((editing.tops[1] - expanded.tops[1]).abs() < 0.01);
}

#[test]
fn frontmatter_expansion_uses_unified_source_card_with_line_numbers() {
    let markdown = "---\ntitle: Demo\n---\n\nBody\n";
    let doc = import(markdown).expect("import");
    let frontmatter = doc.blocks[0].id;
    let collapsed = common::lay(&doc, 400.0, false, &UiState::default());
    let mut display = SourceDisplay::EMPTY;
    display.expand(frontmatter);
    let expanded = common::lay_with_display(&doc, 400.0, false, &UiState::default(), &display);
    assert!(expanded.blocks[0].height > collapsed.blocks[0].height + 10.0);
    let text: String = expanded.blocks[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        text.contains("title: Demo"),
        "source card shows raw YAML: {text:?}"
    );
    assert!(
        text.contains('1') && text.contains('3'),
        "line numbers shown: {text:?}"
    );
}
