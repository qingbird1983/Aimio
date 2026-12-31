//! Phase-22 统一媒体域：HTML 图片源码槽与 HTML 表格单元格图片源码卡。

use aimio_markdown::document::{BlockKind, DocPos, PlacePath, import};
use aimio_markdown::query;
use aimio_markdown::scene::ActionKind;
use aimio_markdown::typeset::{
    DisplayOptions, LayoutCache, LayoutEnv, MarkerTransient, RenderStyle, SourceDisplay, UiState,
};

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
    let style = RenderStyle::new(
        false,
        16,
        1.625,
        aimio_markdown::scene::Color::hex(0x1f2329),
    );
    let env = LayoutEnv {
        style: &style,
        text: &MockText,
        codec: &common::EmptyCodec,
        localizer: &common::KeyLocalizer,
        width: 400.0,
        options: DisplayOptions {
            editing: true,
            ..DisplayOptions::default()
        },
        display: SourceDisplay::empty(),
        transient: MarkerTransient::empty(),
        base_path: None,
        scale_factor: 1.0,
    };
    let folded = LayoutCache::default().layout(&doc, &env, None, &UiState::default());
    let mut open = UiState::default();
    for block in &doc.blocks {
        open.block_mut(block.id).source_reveal = 1000;
    }
    let opened = LayoutCache::default().layout(&doc, &env, None, &open);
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
                            "HTML media source is the img tag only: {source:?}"
                        );
                        assert!(slot.source_editable, "HTML img tag source is editable");
                        assert!(
                            slot.buttons
                                .iter()
                                .any(|button| button.kind == ActionKind::MediaSourceToggle)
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

    // HTML 图片块的图片级源码卡：只显示解析后的 `<img>` 标签。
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
    let mut open_tag = UiState::default();
    open_tag.block_mut(logo_id).source_reveal = 1000;
    open_tag.block_mut(logo_id).source_media = Some(0);
    let tag_laid = LayoutCache::default().layout(&doc, &env, None, &open_tag);
    assert!(tag_laid.blocks[logo].chrome.iter().any(|chrome| {
        chrome.kind == ActionKind::MediaSourceCopy
            && chrome.payload == "<img src=\"https://e.com/logo.png\" alt=\"logo\">"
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
        cell_slot
            .buttons
            .iter()
            .any(|button| button.kind == ActionKind::MediaSourceToggle),
        "table image hover exposes the source toggle"
    );
    let mut open_cell = UiState::default();
    open_cell.block_mut(doc.blocks[html_table].id).source_reveal = 1000;
    open_cell.block_mut(doc.blocks[html_table].id).source_media = Some(0);
    let cell_opened = LayoutCache::default().layout(&doc, &env, None, &open_cell);
    let vb = &cell_opened.blocks[html_table];
    assert!(
        vb.chrome
            .iter()
            .any(|chrome| { chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == tag }),
        "table image source card copies only the img tag"
    );
    assert!(vb.text.contains(tag), "table img tag card is editable raw");
    let tag_pos = DocPos {
        block: doc.blocks[html_table].id,
        path: PlacePath::Text,
        offset: tag_offset,
    };
    let tag_caret = query::caret_rect(&cell_opened, &MockText, &tag_pos)
        .expect("table img tag caret maps into raw");
    assert!(tag_caret.height > 0.0);
}
