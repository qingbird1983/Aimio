//! Phase-22 HTML 块源码（ArcMD README 前两块）：默认折叠；块行右侧源码按钮展开完整 raw，
//! 图片悬停按钮展开 `<img>` 标签；纯文本 HTML 块的 raw 源码卡可编辑并写回。

use aimio_markdown::document::PlacePath;
use aimio_markdown::scene::{ActionKind, HitPayload};
use aimio_markdown::typeset::Item;
use cpui::{Key, Shortcut};
use cpui_test::Harness;

use crate::app::App;

use super::{editor_rect, open_document, paragraph_screen_point, unlock};

const LOGO_RAW: &str = r#"<p align="center"><img src="docs/images/readme/logo-horizontal.png" alt="ArcMD logo" width="400"></p>"#;
const LOGO_TAG: &str =
    r#"<img src="docs/images/readme/logo-horizontal.png" alt="ArcMD logo" width="400">"#;
const TEXT_RAW: &str = r#"<p align="center"><strong>Arc 风格的本地 Markdown 编辑器 — 纯 Go 原生构建，无 Electron / WebView。</strong></p>"#;

fn hit_center(
    harness: &Harness<App>,
    kind: ActionKind,
    payload: Option<&str>,
) -> Option<(f32, f32)> {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Action {
                kind: found,
                payload: actual,
                ..
            } if *found == kind
                && match payload {
                    Some(want) => want == actual.as_str(),
                    None => true,
                } =>
            {
                Some((
                    origin.x + hit.rect.x + hit.rect.width * 0.5,
                    origin.y + hit.rect.y + hit.rect.height * 0.5,
                ))
            }
            _ => None,
        })
}

/// 指定块的源码按钮中心（区别于当前展开卡所在块的按钮）。
fn toggle_center_for(harness: &Harness<App>, block: u64, payload: Option<&str>) -> (f32, f32) {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Action {
                kind: ActionKind::MediaSourceToggle,
                scope,
                payload: actual,
            } if *scope == block
                && match payload {
                    Some(want) => want == actual.as_str(),
                    None => true,
                } =>
            {
                Some((
                    origin.x + hit.rect.x + hit.rect.width * 0.5,
                    origin.y + hit.rect.y + hit.rect.height * 0.5,
                ))
            }
            _ => None,
        })
        .expect("source toggle for block")
}

/// 块行内、媒体命中盒之外的右侧点（触发块级悬停而非媒体悬停）。
fn block_row_point(harness: &Harness<App>, index: usize) -> (f32, f32) {
    let origin = editor_rect(harness);
    let col_w = harness.app.rich_editor.col_w;
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let block = &laid.blocks[index];
    let x = block.media.first().map_or(col_w - 8.0, |slot| {
        let ring = slot.ring_rect;
        if ring.right() + 24.0 <= col_w {
            ring.right() + 16.0
        } else if ring.x >= 24.0 {
            ring.x - 16.0
        } else {
            col_w - 8.0
        }
    });
    (
        origin.x + x,
        origin.y + laid.tops[index] + block.height * 0.5,
    )
}

fn media_center(harness: &Harness<App>, block_index: usize, media_index: usize) -> (f32, f32) {
    let origin = editor_rect(harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let rect = laid.blocks[block_index].media[media_index].rect;
    let top = laid.tops[block_index];
    (
        origin.x + rect.x + rect.width * 0.5,
        origin.y + top + rect.y + rect.height * 0.5,
    )
}

#[test]
fn arcmd_logo_block_hover_opens_full_raw_and_image_hover_opens_img_tag() {
    let markdown = format!("{LOGO_RAW}\n\nTail\n");
    let (mut harness, root) = open_document("phase22-html-logo", &markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    assert!(harness.app.rich_editor.source_open.is_none());
    {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        assert!(
            !block.text.contains("<p"),
            "source starts collapsed: {:?}",
            block.text
        );
        assert_eq!(block.media.len(), 1);
        assert_eq!(block.media[0].source.as_deref(), Some(LOGO_TAG));
        assert!(!block.media[0].source_editable);
        assert!(
            block.media[0]
                .buttons
                .iter()
                .any(|button| button.kind == ActionKind::MediaSourceToggle)
        );
        assert!(
            block
                .chrome
                .iter()
                .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
        );
    }

    // 悬停块行（图片外）→ 右侧出现块级源码按钮；点击展开完整 raw。
    let row = block_row_point(&harness, 0);
    harness.move_to(row);
    assert_eq!(
        harness.app.rich_editor.cache.last_misses, 0,
        "row hover must not re-layout"
    );
    harness.settle();
    let block_toggle = hit_center(&harness, ActionKind::MediaSourceToggle, Some(""))
        .expect("block source button on row hover");
    harness.click_at(block_toggle);
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    assert_eq!(
        harness
            .app
            .rich_editor
            .source_media
            .get(&block_id)
            .copied()
            .flatten(),
        None,
        "block-level target"
    );
    {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        assert!(
            block.chrome.iter().any(|chrome| {
                chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == LOGO_RAW
            }),
            "block source card copies full raw"
        );
        assert!(
            !block.text.contains("<p"),
            "read-only raw card adds no caret text"
        );
    }

    // 悬停图片本体 → 图片右上角源码按钮（与放大按钮同组）；点击展开解析后的 img 标签。
    let center = media_center(&harness, 0, 0);
    harness.move_to(center);
    harness.settle();
    let img_toggle = hit_center(&harness, ActionKind::MediaSourceToggle, Some("0"))
        .expect("image source toggle next to zoom");
    harness.click_at(img_toggle);
    harness.settle();
    assert_eq!(
        harness
            .app
            .rich_editor
            .source_media
            .get(&block_id)
            .copied()
            .flatten(),
        Some(0),
        "image-level target"
    );
    {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        assert!(
            block.chrome.iter().any(|chrome| {
                chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == LOGO_TAG
            }),
            "image source card copies only the img tag"
        );
        assert!(
            !block
                .chrome
                .iter()
                .any(|chrome| chrome.kind == ActionKind::MediaSourceCopy
                    && chrome.payload.contains("<p"))
        );
    }

    // 切回块级目标（不收起），再点同一按钮收起。
    harness.move_to(block_row_point(&harness, 0));
    harness.settle();
    let block_toggle = hit_center(&harness, ActionKind::MediaSourceToggle, Some(""))
        .expect("block source button after raw expansion");
    harness.click_at(block_toggle);
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    assert_eq!(
        harness
            .app
            .rich_editor
            .source_media
            .get(&block_id)
            .copied()
            .flatten(),
        None
    );
    harness.move_to(block_row_point(&harness, 0));
    harness.settle();
    let block_toggle = hit_center(&harness, ActionKind::MediaSourceToggle, Some(""))
        .expect("block source button on raw card");
    harness.click_at(block_toggle);
    harness.settle();
    assert!(harness.app.rich_editor.source_open != Some(block_id));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn markdown_tables_stay_media_only_without_source_card() {
    let markdown = "| 场景 | 值 |\n| --- | --- |\n| a | 1 |\n\nTail\n";
    let (mut harness, root) = open_document("phase22-html-table", markdown);
    unlock(&mut harness);
    let laid = harness.app.rich_editor.laid.as_ref().unwrap();
    let table = laid
        .blocks
        .iter()
        .find(|block| {
            block
                .chrome
                .iter()
                .any(|chrome| chrome.kind == ActionKind::TableCopy)
        })
        .expect("table block");
    assert!(table.media.is_empty(), "table has no media/source slots");
    assert!(table.chrome.iter().all(|chrome| !matches!(
        chrome.kind,
        ActionKind::MediaSourceCopy | ActionKind::MediaSourceClose | ActionKind::MediaSourceToggle
    )));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn arcmd_text_block_hover_source_button_expands_editable_raw_and_escape_folds() {
    let markdown = format!("{TEXT_RAW}\n\nTail\n");
    let (mut harness, root) = open_document("phase22-html-text", &markdown);
    unlock(&mut harness);
    let editor = harness.app.rich_editor.editor.as_ref().unwrap();
    let block_id = editor.doc.blocks[0].id;
    let tail_id = editor.doc.blocks[1].id;
    {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        assert!(block.text.contains("Arc 风格的本地 Markdown 编辑器"));
        assert!(
            !block.text.contains("<p"),
            "raw starts collapsed: {:?}",
            block.text
        );
        assert!(
            !block
                .items
                .iter()
                .any(|item| matches!(item, Item::Border { .. }))
        );
        assert!(
            block
                .chrome
                .iter()
                .any(|chrome| chrome.kind == ActionKind::MediaSourceToggle)
        );
    }

    // 点渲染文本不展开源码、不落光标到块源码。
    let (rx, ry) = paragraph_screen_point(&harness, "Arc 风格");
    harness.click_at((rx, ry));
    harness.settle();
    assert!(
        harness.app.rich_editor.source_open.is_none(),
        "clicking rendered HTML text keeps source folded"
    );

    // 悬停块行右侧 → 块级源码按钮 → 展开完整 raw（可编辑）。
    let (bx, by) = block_row_point(&harness, 0);
    harness.move_to((bx, by));
    harness.settle();
    assert_eq!(
        harness.app.rich_editor.cache.last_misses, 0,
        "row hover must not re-layout"
    );
    let toggle = hit_center(&harness, ActionKind::MediaSourceToggle, Some(""))
        .expect("block source button on row hover");
    harness.click_at(toggle);
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    {
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        assert!(
            block.text.starts_with("Arc 风格的本地 Markdown 编辑器"),
            "rendered text stays above raw: {:?}",
            block.text
        );
        assert!(
            block.text.contains(TEXT_RAW),
            "expanded raw: {:?}",
            block.text
        );
        let editor = state.editor.as_ref().unwrap();
        assert_eq!(editor.selection.caret.block, block_id);
        assert_eq!(editor.selection.caret.path, PlacePath::Text);
        assert_eq!(editor.selection.caret.offset, 0);
    }

    // 点击源码卡文本行并输入 → 写回 HtmlBlock raw（可撤销）。
    let (sx, sy) = paragraph_screen_point(&harness, "<p align");
    harness.click_at((sx, sy));
    harness.settle();
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .starts_with("<p align=\"center\"><strong>Arc 风格的本地 Markdown 编辑器"),
        "editor={:?}",
        harness.app.editor
    );
    assert_ne!(harness.app.editor, markdown);
    assert!(harness.app.editor.ends_with("\n\nTail\n"));
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // Esc 收起源码卡：光标回下一块，渲染文本恢复折叠。
    let (sx, sy) = paragraph_screen_point(&harness, "<p align");
    harness.click_at((sx, sy));
    harness.settle();
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.source_open != Some(block_id));
    {
        let state = &harness.app.rich_editor;
        let laid = state.laid.as_ref().unwrap();
        assert!(!laid.blocks[0].text.contains("<p"));
        let editor = state.editor.as_ref().unwrap();
        assert_eq!(editor.selection.caret.block, tail_id);
        assert_eq!(editor.selection.caret.offset, 0);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn opening_another_block_source_replaces_the_previous_card_only() {
    let markdown = format!("{LOGO_RAW}\n\n{TEXT_RAW}\n\nTail\n");
    let (mut harness, root) = open_document("phase22-html-single-card", &markdown);
    unlock(&mut harness);
    let (logo_id, text_id) = {
        let doc = &harness.app.rich_editor.editor.as_ref().unwrap().doc;
        (doc.blocks[0].id, doc.blocks[1].id)
    };

    // 展开第 1 块（logo）块级源码。
    let (bx, by) = block_row_point(&harness, 0);
    harness.move_to((bx, by));
    harness.settle();
    let toggle = toggle_center_for(&harness, logo_id, Some(""));
    harness.click_at(toggle);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(logo_id));

    // 点开第 2 块源码：第 1 块当帧收起，全页只剩第 2 块的源码卡。
    let (bx, by) = block_row_point(&harness, 1);
    harness.move_to((bx, by));
    harness.settle();
    let toggle = toggle_center_for(&harness, text_id, Some(""));
    harness.click_at(toggle);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(text_id));
    assert_eq!(
        harness.app.rich_editor.source_fading, None,
        "switching cards must not keep a fading second card"
    );
    assert_eq!(
        harness
            .app
            .rich_editor
            .source_media
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        vec![text_id],
        "only the active card keeps a source target"
    );
    {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        let has_border = |index: usize| {
            laid.blocks[index]
                .items
                .iter()
                .any(|item| matches!(item, Item::Border { .. }))
        };
        assert!(!has_border(0), "old logo source card must be gone");
        assert!(has_border(1), "new text source card is shown");
        assert!(laid.blocks[1].chrome.iter().any(|chrome| {
            chrome.kind == ActionKind::MediaSourceCopy && chrome.payload == TEXT_RAW
        }));
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn image_block_source_cards_are_read_only_and_reject_caret_entry() {
    let markdown = format!("{LOGO_RAW}\n\nTail\n");
    let (mut harness, root) = open_document("phase22-html-readonly", &markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;

    // 展开块级源码（含外层 <p>）：只读卡不产生可编辑文本、点击后无源码编辑上下文。
    let (bx, by) = block_row_point(&harness, 0);
    harness.move_to((bx, by));
    harness.settle();
    let toggle = toggle_center_for(&harness, block_id, Some(""));
    harness.click_at(toggle);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(block_id));
    let (origin, card) = {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        let block = &laid.blocks[0];
        assert!(
            !block.text.contains("<p"),
            "read-only card adds no caret text"
        );
        let border = block
            .items
            .iter()
            .find_map(|item| match item {
                Item::Border { rect, .. } => Some(*rect),
                _ => None,
            })
            .expect("logo source card");
        (editor_rect(&harness), border)
    };
    harness.click_at((
        origin.x + card.x + card.width * 0.5,
        origin.y + card.y + 12.0,
    ));
    harness.settle();
    let caret_block = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret
        .block;
    assert_ne!(
        caret_block, block_id,
        "caret never enters the read-only source card"
    );
    assert!(
        aimio_editor::source_context(harness.app.rich_editor.editor.as_ref().unwrap()).is_none(),
        "read-only HTML image source has no source editing context"
    );
    harness.type_text("!");
    harness.settle();
    assert!(
        harness.app.editor.starts_with(LOGO_RAW),
        "typing cannot edit the read-only card: {:?}",
        harness.app.editor
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, markdown);

    // 切到图片级 `<img>` 源码卡同样只读。
    let center = media_center(&harness, 0, 0);
    harness.move_to(center);
    harness.settle();
    let img_toggle = toggle_center_for(&harness, block_id, Some("0"));
    harness.click_at(img_toggle);
    harness.settle();
    assert_eq!(
        harness
            .app
            .rich_editor
            .source_media
            .get(&block_id)
            .copied()
            .flatten(),
        Some(0)
    );
    let tag_card = {
        let laid = harness.app.rich_editor.laid.as_ref().unwrap();
        laid.blocks[0]
            .items
            .iter()
            .find_map(|item| match item {
                Item::Border { rect, .. } => Some(*rect),
                _ => None,
            })
            .expect("img tag source card")
    };
    harness.click_at((
        origin.x + tag_card.x + tag_card.width * 0.5,
        origin.y + tag_card.y + 12.0,
    ));
    harness.settle();
    let caret_block = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret
        .block;
    assert_ne!(caret_block, block_id);
    assert!(
        aimio_editor::source_context(harness.app.rich_editor.editor.as_ref().unwrap()).is_none()
    );
    harness.type_text("!");
    harness.settle();
    assert!(
        harness.app.editor.starts_with(LOGO_RAW),
        "typing cannot edit the `<img>` card: {:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}
