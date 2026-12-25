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

    // 统一媒体槽：三张 HTML 图都登记；只有 http(s) 外层链接进 link 槽。
    let laid = layout(&doc);
    let block = &laid.blocks[0];
    assert_eq!(block.media.len(), 3, "all HTML images become media slots");
    assert!(block.media[0].link.is_none(), "bare image has no link");
    assert!(
        block.media[1].link.is_none(),
        "relative href not link-editable"
    );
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
fn html_images_and_tables_have_no_source_card_in_editing() {
    let markdown = "<p align=\"center\"><img src=\"https://e.com/logo.png\" alt=\"logo\"></p>\n\n\
                    <table><tr><td><img src=\"https://e.com/cell.png\"></td></tr></table>\n\n\
                    | 场景 | 值 |\n| --- | --- |\n| a | 1 |\n\n\
                    <a href=\"https://e.com/x\"><img src=\"https://e.com/x.png\" alt=\"x\"></a>\n\n\
                    ![独占图](https://e.com/m.png)\n";
    let doc = import(markdown).unwrap();
    let mut ui = UiState::default();
    for block in &doc.blocks {
        ui.block_mut(block.id).source_reveal = 1000;
    }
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
    let laid = LayoutCache::default().layout(&doc, &env, None, &ui);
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
        let block = &laid.blocks[index];
        if matches!(doc_block.kind, BlockKind::Image { .. }) {
            exclusive_image_has_source = block.media.iter().any(|slot| slot.source.is_some());
            continue;
        }
        assert!(
            block.media.iter().all(|slot| slot.source.is_none()),
            "HTML image / table block {index} must not expose source slots"
        );
        assert!(
            block.chrome.iter().all(|chrome| !matches!(
                chrome.kind,
                ActionKind::MediaSourceCopy | ActionKind::MediaSourceClose
            )),
            "HTML image / table block {index} must not render a source card"
        );
        assert!(
            block.media.iter().all(|slot| slot
                .buttons
                .iter()
                .all(|button| button.kind != ActionKind::MediaSourceToggle)),
            "HTML image / table block {index} must not expose a source toggle"
        );
    }
    assert!(
        exclusive_image_has_source,
        "Markdown exclusive image keeps its editable source"
    );
}
