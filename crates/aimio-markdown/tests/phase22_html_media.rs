//! Phase-22 统一媒体域：HTML 图片源码槽与 HTML 表格单元格图片源码卡。

use aimio_markdown::document::{BlockKind, import};
use aimio_markdown::query;
use aimio_markdown::scene::ActionKind;
use aimio_markdown::typeset::{SourceDisplay, UiState};

mod common;

use common::MockText;

#[test]
fn html_image_blocks_expose_folded_sources_including_table_cell_images() {
    let markdown = "<p align=\"center\"><img src=\"https://e.com/logo.png\" alt=\"logo\"></p>\n\n\
                    <table><tr><td><img src=\"https://e.com/cell.png\"></td></tr></table>\n\n\
                    | 场景 | 值 |\n| --- | --- |\n| a | 1 |\n\n\
                    <a href=\"https://e.com/x\"><img src=\"https://e.com/x.png\" alt=\"x\"></a>\n\n\
                    ![独占图](https://e.com/m.png)\n";
    let doc = import(markdown).unwrap();
    let folded = common::lay_with_display(
        &doc,
        400.0,
        true,
        &UiState::default(),
        SourceDisplay::empty(),
    );
    let mut open = UiState::default();
    for block in &doc.blocks {
        open.block_mut(block.id).source_reveal = 1000;
    }
    assert!(
        doc.blocks
            .iter()
            .any(|block| matches!(block.kind, BlockKind::HtmlBlock { .. }))
    );
    assert!(
        doc.blocks
            .iter()
            .any(|block| matches!(block.kind, BlockKind::Table { .. }))
    );
    let mut exclusive_image_has_source = false;
    for (index, doc_block) in doc.blocks.iter().enumerate() {
        let block = &folded.blocks[index];
        let display = SourceDisplay {
            expanded: Some(doc_block.id),
            ..Default::default()
        };
        let opened = common::lay_with_display(&doc, 400.0, true, &open, &display);
        let opened_block = &opened.blocks[index];
        match &doc_block.kind {
            BlockKind::HtmlBlock { raw } => {
                assert!(block.block_source, "HTML block {index} has block source");
                assert!(
                    block
                        .chrome
                        .iter()
                        .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle),
                    "HTML block {index} has a block source button"
                );
                assert!(
                    block.chrome.iter().all(|chrome| !matches!(
                        chrome.kind,
                        ActionKind::MediaSourceCopy | ActionKind::MediaSourceClose
                    )) && !block.text.contains(raw.as_str()),
                    "HTML source card {index} starts folded"
                );
                assert!(
                    opened_block.chrome.iter().any(|chrome| {
                        chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == *raw
                    }),
                    "expanded HTML block {index} copies full raw"
                );
                assert!(
                    opened_block.text.contains(raw.as_str()),
                    "HTML block source card {index} raw is editable caret text"
                );
                for slot in &block.media {
                    if let Some(source) = &slot.source {
                        assert!(
                            source.starts_with("<img"),
                            "media slot keeps the img tag source metadata: {source:?}"
                        );
                        assert!(slot.source_editable, "HTML img tag source is editable");
                        assert!(
                            !slot
                                .buttons
                                .iter()
                                .any(|button| button.kind == ActionKind::MediaSourceToggle),
                            "HTML block uses the single block-level source toggle"
                        );
                    }
                }
            }
            BlockKind::Table { .. } => {
                assert!(!block.block_source, "GFM table has no HTML block source");
                assert!(block.media.is_empty(), "GFM table has no media slots");
                assert!(block.chrome.iter().all(|chrome| !matches!(
                    chrome.kind,
                    ActionKind::MediaSourceCopy
                        | ActionKind::MediaSourceClose
                        | ActionKind::MediaSourceToggle
                )));
            }
            BlockKind::Image { .. } => {
                assert!(!block.block_source);
                exclusive_image_has_source = block
                    .media
                    .iter()
                    .any(|slot| slot.source.is_some() && slot.source_editable);
            }
            _ => {}
        }
    }
    assert!(
        exclusive_image_has_source,
        "Markdown exclusive image keeps its editable source"
    );

    // HTML 图片块展开只出现一张统一块级源码卡：复制整块 raw，不再有独立的 `<img>` 标签卡。
    let logo = doc
        .blocks
        .iter()
        .position(
            |block| matches!(&block.kind, BlockKind::HtmlBlock { raw } if raw.contains("logo.png")),
        )
        .expect("logo block");
    let logo_id = doc.blocks[logo].id;
    assert_eq!(
        folded.blocks[logo].media[0].source.as_deref(),
        Some("<img src=\"https://e.com/logo.png\" alt=\"logo\">")
    );
    let BlockKind::HtmlBlock { raw: logo_raw } = &doc.blocks[logo].kind else {
        unreachable!();
    };
    let logo_display = SourceDisplay {
        expanded: Some(logo_id),
        ..Default::default()
    };
    let tag_laid = common::lay_with_display(&doc, 400.0, true, &UiState::default(), &logo_display);
    let logo_block = &tag_laid.blocks[logo];
    assert!(logo_block.source_card.is_some());
    assert!(logo_block.text.contains(logo_raw.as_str()));
    assert!(logo_block.chrome.iter().any(|chrome| {
        chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == *logo_raw
    }));

    // HTML 表格块：表格内图片也带 raw `<img>` 标签源码与源码按钮，展开卡用整表宽落在表下。
    let html_table = doc
        .blocks
        .iter()
        .position(|block| {
            matches!(&block.kind, BlockKind::HtmlBlock { raw } if raw.starts_with("<table>"))
        })
        .expect("html table block");
    let BlockKind::HtmlBlock { raw } = &doc.blocks[html_table].kind else {
        unreachable!();
    };
    let tag = "<img src=\"https://e.com/cell.png\">";
    let tag_offset = raw.find(tag).expect("cell img raw offset");
    let cell_slot = &folded.blocks[html_table].media[0];
    assert_eq!(cell_slot.source.as_deref(), Some(tag));
    assert!(
        cell_slot.source_editable,
        "table img tag source is editable"
    );
    assert_eq!(cell_slot.source_offset, tag_offset);
    assert_eq!(cell_slot.source_x, 0.0);
    assert_eq!(
        cell_slot.source_width, 400.0,
        "table img card spans table width"
    );
    assert!(
        !cell_slot
            .buttons
            .iter()
            .any(|button| button.kind == ActionKind::MediaSourceToggle),
        "table image has no per-image source toggle"
    );
    assert!(
        folded.blocks[html_table]
            .chrome
            .iter()
            .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle),
        "HTML table block has the single block-level source toggle"
    );
    let table_display = SourceDisplay {
        expanded: Some(doc.blocks[html_table].id),
        ..Default::default()
    };
    let cell_opened =
        common::lay_with_display(&doc, 400.0, true, &UiState::default(), &table_display);
    let vb = &cell_opened.blocks[html_table];
    assert!(
        vb.chrome
            .iter()
            .any(|chrome| { chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == *raw }),
        "unified table source card copies the whole block raw"
    );
    assert!(
        vb.text.contains(tag),
        "table raw source card contains the img tag"
    );
    let source_byte = doc.blocks[html_table].source.start + tag_offset;
    let tag_caret = query::source_card_caret_rect(
        &cell_opened,
        &MockText,
        doc.blocks[html_table].id,
        source_byte,
    )
    .expect("table img tag caret maps into unified source card");
    assert!(tag_caret.height > 0.0);
    let hit = query::source_card_hit(
        &cell_opened,
        &MockText,
        aimio_markdown::scene::Point::new(tag_caret.x + 2.0, tag_caret.y + tag_caret.height * 0.5),
    )
    .expect("table source card hit maps back to source bytes");
    assert_eq!(hit.block, doc.blocks[html_table].id);
    assert!(hit.source >= source_byte);
}
