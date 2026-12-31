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
fn expanded_blocks_expose_source_card_map_for_all_kinds() {
    let markdown = "---\ntitle: Demo\n---\n\nPara **bold**\n\n```mermaid\ngraph TD\nA-->B\n```\n\n$$\nx^2\n$$\n\n![Alt](data:image/png;base64,iVBORw0KGgo=)\n\n<div>hi</div>\n";
    let doc = import(markdown).expect("import");
    for block in &doc.blocks {
        let mut display = SourceDisplay::EMPTY;
        display.expand(block.id);
        let laid = common::lay_with_display(&doc, 400.0, true, &UiState::default(), &display);
        let index = laid
            .blocks
            .iter()
            .position(|item| item.id == block.id)
            .expect("laid block");
        let laid_block = &laid.blocks[index];
        let map = laid_block
            .source_card
            .as_ref()
            .unwrap_or_else(|| panic!("missing source card map for {:?}", block.kind));
        assert_eq!(map.source_range, block.source);
        assert_eq!(
            &laid_block.text[map.text_range.clone()],
            &markdown[map.source_range.clone()],
            "card text matches source slice for {:?}",
            block.kind
        );
    }
}

#[test]
fn reparse_preserving_ids_keeps_block_identity_across_source_card_edits() {
    let old = import("# Title\n\nPara one\n\nTail\n").expect("import");
    let ids: Vec<u64> = old.blocks.iter().map(|block| block.id).collect();
    let edited = "## Title\n\nPara one edited\n\nTail\n";
    let fresh = aimio_markdown::document::reparse_preserving_ids(edited, &old).expect("reparse");
    assert_eq!(
        fresh
            .blocks
            .iter()
            .map(|block| block.id)
            .collect::<Vec<_>>(),
        ids,
        "same block count keeps every top-level id"
    );
    assert_eq!(
        &fresh.source[fresh.blocks[1].source.clone()],
        "Para one edited"
    );
    assert_eq!(
        &fresh.source[fresh.blocks[0].source.clone()],
        "## Title",
        "block source ranges track the edited source"
    );

    let split = "# Title\n\nPara one\n\nNew para\n\nTail\n";
    let split_doc = aimio_markdown::document::reparse_preserving_ids(split, &old).expect("reparse");
    assert_eq!(split_doc.blocks.len(), 4);
    assert_eq!(split_doc.blocks[0].id, ids[0]);
    assert_eq!(split_doc.blocks[1].id, ids[1], "edited block keeps its id");
    assert_eq!(
        split_doc.blocks.last().unwrap().id,
        *ids.last().unwrap(),
        "following blocks keep their ids"
    );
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
