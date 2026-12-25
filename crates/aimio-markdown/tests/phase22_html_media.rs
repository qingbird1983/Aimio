//! Phase-22 统一媒体域：HTML 图片（行内 RawHtml `<a><img>` / HTML 块 `<picture>` / 裸 `<img>`）
//! 的槽登记、悬停几何与链接写回。

use aimio_markdown::document::{
    BlockKind, DocPos, InlineObject, PlacePath, export_markdown, image_link_context_at, import,
    remove_image_link_at, set_image_link_at,
};
use aimio_markdown::query;
use aimio_markdown::scene::{ActionKind, Point};
use aimio_markdown::typeset::{DisplayOptions, LayoutCache, LayoutEnv, RenderStyle, UiState};

mod common;

use common::MockText;

fn html_block_pos(doc: &aimio_markdown::document::RichDoc, block_index: usize) -> DocPos {
    let block = &doc.blocks[block_index];
    assert!(matches!(block.kind, BlockKind::HtmlBlock { .. }));
    DocPos {
        block: block.id,
        path: PlacePath::Text,
        offset: 0,
    }
}

fn inline_html_pos(
    doc: &aimio_markdown::document::RichDoc,
    block_index: usize,
    needle: &str,
) -> DocPos {
    let block = &doc.blocks[block_index];
    let run = block
        .text
        .runs
        .iter()
        .find(|run| {
            matches!(
                &run.marks.inline,
                Some(InlineObject::RawHtml { raw }) if raw.contains(needle)
            )
        })
        .expect("raw html run");
    DocPos {
        block: block.id,
        path: PlacePath::Text,
        offset: run.range.start,
    }
}

fn layout(doc: &aimio_markdown::document::RichDoc) -> aimio_markdown::typeset::LaidDoc {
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
        base_path: None,
        scale_factor: 1.0,
    };
    LayoutCache::default().layout(doc, &env, None, &UiState::default())
}

#[test]
fn inline_html_anchor_images_edit_only_the_target_and_roundtrip_entities() {
    let markdown = "<a href=\"https://e.com/a\"><img src=\"https://e.com/a.png\" alt=\"a\"></a>\n\
                    <a href=\"https://e.com/b\"><img src=\"https://e.com/b.png\" alt=\"b\"></a>\n";
    let doc = import(markdown).unwrap();
    let second = inline_html_pos(&doc, 0, "alt=\"b\"");
    let ctx = image_link_context_at(&doc, &second, 0).unwrap();
    assert_eq!(ctx.name, "b");
    assert_eq!(ctx.url, "https://e.com/b");

    let plan = set_image_link_at(&doc, &second, 0, "B2", "https://e.com/new?x=1&y=2").unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(
        out.contains("href=\"https://e.com/new?x=1&amp;y=2\""),
        "href escaped: {out}"
    );
    assert!(out.contains("alt=\"B2\""), "alt updated: {out}");
    assert!(
        out.contains("href=\"https://e.com/a\"") && out.contains("alt=\"a\""),
        "first image untouched: {out}"
    );
    let next_pos = inline_html_pos(&plan.doc_after, 0, "alt=\"B2\"");
    let ctx2 = image_link_context_at(&plan.doc_after, &next_pos, 0).unwrap();
    assert_eq!(ctx2.name, "B2");
    assert_eq!(ctx2.url, "https://e.com/new?x=1&y=2");

    let plan2 = remove_image_link_at(&plan.doc_after, &next_pos, 0).unwrap();
    let out2 = export_markdown(&plan2.doc_after).unwrap();
    assert!(!out2.contains("https://e.com/new"), "{out2}");
    assert!(
        out2.contains("<img src=\"https://e.com/b.png\" alt=\"B2\">"),
        "image stays after unlink: {out2}"
    );
    assert!(out2.contains("href=\"https://e.com/a\""));
    assert!(image_link_context_at(&plan2.doc_after, &next_pos, 0).is_err());
}

#[test]
fn html_picture_block_link_edit_keeps_picture_sources() {
    let markdown = "<a href=\"https://trendshift.io/repositories/347199?utm_source=badge&amp;utm_medium=badge\">\n\
                     <picture>\n\
                       <source media=\"(prefers-color-scheme: dark)\" srcset=\"https://e.com/dark.png\" />\n\
                       <source media=\"(prefers-color-scheme: light)\" srcset=\"https://e.com/light.png\" />\n\
                       <img alt=\"Chart\" src=\"https://e.com/light.png\" />\n\
                     </picture>\n\
                    </a>\n";
    let doc = import(markdown).unwrap();
    let pos = html_block_pos(&doc, 0);
    let ctx = image_link_context_at(&doc, &pos, 0).unwrap();
    assert_eq!(ctx.name, "Chart");
    assert_eq!(
        ctx.url,
        "https://trendshift.io/repositories/347199?utm_source=badge&utm_medium=badge"
    );

    let plan = set_image_link_at(&doc, &pos, 0, "Chart 2", "https://e.com/new?a=1&b=2").unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(out.contains("href=\"https://e.com/new?a=1&amp;b=2\""));
    assert!(out.contains("<picture>"));
    assert!(out.contains("(prefers-color-scheme: dark)"));
    assert!(out.contains("alt=\"Chart 2\""));

    let plan2 = remove_image_link_at(&plan.doc_after, &pos, 0).unwrap();
    let out2 = export_markdown(&plan2.doc_after).unwrap();
    assert!(!out2.contains("<a href"), "{out2}");
    assert!(out2.contains("<picture>") && out2.contains("(prefers-color-scheme: dark)"));
}

#[test]
fn inline_html_bare_image_gains_anchor_and_slots_line_up() {
    let markdown = "<img src=\"https://e.com/1.png\" alt=\"one\">\n\
                    <a href=\"mygo.json\"><img src=\"https://e.com/2.png\" alt=\"two\"></a>\n\
                    <a href=\"https://e.com/three\"><img src=\"https://e.com/3.png\" alt=\"three\"></a>\n";
    let doc = import(markdown).unwrap();
    assert_eq!(doc.blocks.len(), 1);

    // 统一媒体槽：三张 HTML 图都登记；本地相对与网络外层链接都进 link 槽（同一标准）。
    let laid = layout(&doc);
    let block = &laid.blocks[0];
    assert_eq!(block.media.len(), 3, "all HTML images become media slots");
    assert!(block.media[0].link.is_none(), "bare image has no link");
    let second = block.media[1].link.as_ref().expect("relative href link");
    assert_eq!(second.name, "two");
    assert_eq!(second.url, "mygo.json");
    assert_eq!(second.index, 1, "html block ordinal");
    let third = block.media[2].link.as_ref().expect("third slot link");
    assert_eq!(third.name, "three");
    assert_eq!(third.url, "https://e.com/three");
    assert_eq!(third.index, 2, "html block ordinal");

    let top = laid.tops[0];
    let center = Point::new(
        block.media[2].rect.x + block.media[2].rect.width * 0.5,
        top + block.media[2].rect.y + block.media[2].rect.height * 0.5,
    );
    assert_eq!(
        query::media_hover_at(&laid, &doc, center, 400.0),
        Some((block.id, 2))
    );

    // 裸 img 写回链接：外包 <a>；另两张不动。
    let first = html_block_pos(&doc, 0);
    let plan = set_image_link_at(&doc, &first, 0, "one", "https://e.com/one").unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(
        out.contains(
            "<a href=\"https://e.com/one\"><img src=\"https://e.com/1.png\" alt=\"one\"></a>"
        ),
        "{out}"
    );
    assert!(out.contains("href=\"mygo.json\""));
    assert!(out.contains("href=\"https://e.com/three\""));

    // 改已有外层链接：只动目标。
    let plan = set_image_link_at(&doc, &first, 2, "three", "https://e.com/new").unwrap();
    let out = export_markdown(&plan.doc_after).unwrap();
    assert!(out.contains("href=\"https://e.com/new\""));
    assert!(out.contains("href=\"mygo.json\""));
    assert!(!out.contains("href=\"https://e.com/three\""), "{out}");
}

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
