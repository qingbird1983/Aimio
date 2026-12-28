//! Phase-22 编辑态媒体块：折叠源码卡展开 / 复制 / Esc 收起、图表放大、图片源码编辑、
//! 多徽标逐项链接按钮与链接浮层面板（写回只改目标徽标）。

use aimio_i18n::tr;
use aimio_markdown::document::{BlockKind, PlacePath};
use aimio_markdown::scene::{ActionKind, HitPayload};
use aimio_markdown::typeset::Item;
use cpui::Key;
use cpui_test::{Harness, Role};

use crate::app::App;

use super::{editor_rect, open_document, unlock};

fn media_points(harness: &Harness<App>) -> Vec<(f32, f32)> {
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let origin = editor_rect(harness);
    let mut points = Vec::new();
    for (bi, block) in laid.blocks.iter().enumerate() {
        let top = laid.tops.get(bi).copied().unwrap_or(0.0);
        for item in &block.items {
            let rect = match item {
                Item::Math { rect, .. } => Some(*rect),
                Item::Mermaid { x, y, vector, .. } => Some(aimio_markdown::scene::Rect::new(
                    *x,
                    *y,
                    vector.width,
                    vector.height,
                )),
                Item::Image { rect, .. } | Item::A11yImage { rect, .. } => Some(*rect),
                _ => None,
            };
            if let Some(rect) = rect {
                points.push((
                    origin.x + rect.x + rect.width * 0.5,
                    origin.y + top + rect.y + rect.height * 0.5,
                ));
            }
        }
    }
    points
}

fn action_point(harness: &Harness<App>, kind: ActionKind) -> Option<(f32, f32)> {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Action { kind: k, .. } if *k == kind => Some((
                origin.x + hit.rect.x + hit.rect.width * 0.5,
                origin.y + hit.rect.y + hit.rect.height * 0.5,
            )),
            _ => None,
        })
}

#[test]
fn math_folds_by_default_and_hover_chrome_toggles_copy_and_escape() {
    let (mut harness, root) = open_document("phase22-math", "$$\nE = mc^2\n$$\n\nTail\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    // 默认折叠：无源码文本；点媒体本体不展开源码、不打开 viewer。
    assert_eq!(
        harness.app.rich_editor.laid.as_ref().unwrap().blocks[0].text,
        ""
    );
    harness.click_at(media[0]);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());
    assert!(harness.app.rich_editor.source_open != Some(block_id));
    let editor = editor_rect(&harness);
    harness.move_to((editor.x + 4.0, editor.y + editor.h - 8.0));
    harness.settle();
    assert!(action_point(&harness, ActionKind::MediaSourceToggle).is_none());

    // 悬停出现源码按钮；点击展开统一源码卡，可复制。
    harness.move_to(media[0]);
    harness.settle();
    let toggle = action_point(&harness, ActionKind::MediaSourceToggle).expect("source toggle");
    harness.click_at(toggle);
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    let block = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
    assert_eq!(block.text, "E = mc^2");
    assert!(
        block
            .items
            .iter()
            .any(|item| matches!(item, Item::Math { .. }))
    );
    let copy = action_point(&harness, ActionKind::MediaSourceCopy).expect("copy action");
    harness.click_at(copy);
    harness.settle();
    assert!(harness.app.rich_editor.copied.contains_key(&block_id));
    assert!(action_point(&harness, ActionKind::MediaSourceClose).is_some());

    // Esc 收起源码卡并把光标移出到下一块。
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.source_open != Some(block_id));
    let tail_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[1].id;
    let caret = &harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .selection
        .caret;
    assert_eq!(caret.block, tail_id);
    assert_eq!(caret.path, PlacePath::Text);
    assert_eq!(caret.offset, 0);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn scrolled_media_hover_and_action_click_keeps_scroll() {
    let mut markdown = String::new();
    for i in 0..40 {
        markdown.push_str(&format!("Paragraph {i} filler line.\n\n"));
    }
    markdown.push_str("$$\nE = mc^2\n$$\n\n");
    for i in 0..40 {
        markdown.push_str(&format!("Tail {i} filler line.\n\n"));
    }
    let (mut harness, root) = open_document("phase22-scrolled", &markdown);
    unlock(&mut harness);
    let math = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::MathBlock { .. }))
        .unwrap()
        .id;
    harness.app.viewport.pending_anchor = Some((math, 0.0));
    harness.settle();
    let before = harness.app.viewport.offset;
    assert!(before > 300.0, "scrolled down: {before}");
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    harness.settle();
    let toggle =
        action_point(&harness, ActionKind::MediaSourceToggle).expect("hover source button");
    let button = harness.find(Role::Button, tr("richtext-media-source-open"));
    eprintln!(
        "media={:?} toggle={toggle:?} button={:?} editor={:?} origin={:?}",
        media[0],
        button.as_ref().map(|b| b.rect()),
        editor_rect(&harness),
        harness.app.rich_editor.last_origin
    );
    harness.click_at(toggle);
    for i in 0..8 {
        eprintln!(
            "frame {i}: offset={} follow={} source_open={:?} focused={}",
            harness.app.viewport.offset,
            harness.app.rich_editor.follow,
            harness.app.rich_editor.source_open,
            harness.app.rich_editor.focused,
        );
        harness.frame();
    }
    let after = harness.app.viewport.offset;
    assert!(
        (after - before).abs() < 2.0,
        "action click keeps scroll: before={before} after={after}"
    );
    let math_id = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| {
            matches!(
                block.kind,
                aimio_markdown::document::BlockKind::MathBlock { .. }
            )
        })
        .unwrap()
        .id;
    assert!(harness.app.rich_editor.source_open == Some(math_id));
    let block = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[harness
        .app
        .rich_editor
        .laid
        .as_ref()
        .unwrap()
        .blocks
        .iter()
        .position(|b| b.id == math_id)
        .unwrap()];
    assert_eq!(block.text, "E = mc^2");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn keyboard_entering_folded_media_auto_expands_and_places_caret_at_source_start() {
    let (mut harness, root) =
        open_document("phase22-keyboard", "Tail\n\n$$\nE = mc^2\n$$\n\nEnd\n");
    unlock(&mut harness);
    let math_id = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| {
            matches!(
                block.kind,
                aimio_markdown::document::BlockKind::MathBlock { .. }
            )
        })
        .unwrap()
        .id;
    let (x, y) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Down);
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(math_id));
    let editor = harness.app.rich_editor.editor.as_ref().unwrap();
    assert_eq!(editor.selection.caret.block, math_id);
    assert_eq!(editor.selection.caret.path, PlacePath::Text);
    assert_eq!(editor.selection.caret.offset, 0);
    let laid = harness.app.rich_editor.laid.as_ref().unwrap();
    let block = laid
        .blocks
        .iter()
        .find(|block| block.id == math_id)
        .unwrap();
    assert_eq!(block.text, "E = mc^2");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mermaid_hover_buttons_open_viewer_and_unified_source_card() {
    let (mut harness, root) =
        open_document("phase22-mermaid", "```mermaid\ngraph TD\nA-->B\n```\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    assert_eq!(
        harness.app.base_reading.cache.last_misses, 0,
        "media hover must not re-layout"
    );
    harness.settle();
    let zoom = action_point(&harness, ActionKind::CodeZoom).expect("zoom button");
    assert!(action_point(&harness, ActionKind::MediaSourceToggle).is_some());
    harness.click_at(zoom);
    harness.settle();
    assert!(harness.app.lightbox.is_open());
    harness.key(Key::Escape);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());

    // 重新悬停媒体（指针仍在原位）→ 点源码按钮展开（同卡下方显示源码）。
    harness.move_to(media[0]);
    harness.settle();
    let toggle = action_point(&harness, ActionKind::MediaSourceToggle).expect("source toggle");
    harness.click_at(toggle);
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    let block = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
    assert_eq!(block.text, "graph TD\nA-->B");
    assert!(
        !block
            .items
            .iter()
            .any(|item| matches!(item, Item::Text { text, .. } if text == "Mermaid"))
    );
    let borders = block
        .items
        .iter()
        .filter(|item| matches!(item, Item::Border { .. }))
        .count();
    assert_eq!(
        borders, 1,
        "expanded Mermaid source shares the single card frame"
    );
    assert!(
        block.items.iter().any(
            |item| matches!(item, Item::Fill { rect, .. } if (rect.height - 1.0).abs() < 0.01)
        )
    );
    let card = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .unwrap();
    assert!((card.height - block.height).abs() < 0.01);
    // 图表在上、源码在下：源码首行 y 低于图表底。
    let diagram_bottom = block
        .items
        .iter()
        .find_map(|item| match item {
            Item::Mermaid { y, vector, .. } => Some(*y + vector.height),
            _ => None,
        })
        .expect("mermaid diagram");
    let source_top = block
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { baseline_y, .. } => Some(*baseline_y),
            _ => None,
        })
        .fold(f32::INFINITY, f32::min);
    assert!(source_top > diagram_bottom, "source sits below the diagram");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mermaid_edit_card_folds_and_keeps_header_buttons() {
    let (mut harness, root) = open_document(
        "q226-mermaid-edit",
        "```mermaid\ngraph TD\nA-->B\n```\n\nTail\n",
    );
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    harness.settle();
    for label in [
        tr("preview-code-wrap"),
        tr("preview-code-copy"),
        tr("preview-code-zoom"),
    ] {
        assert!(
            harness.find(Role::Button, label).is_some(),
            "mermaid header button {label} visible on hover"
        );
    }
    assert!(action_point(&harness, ActionKind::MediaSourceToggle).is_some());
    let fold_label = tr("preview-code-fold");
    harness.click(Role::Button, fold_label);
    harness.settle();
    assert!(harness.app.rich_editor.code_collapsed.contains(&block_id));
    assert!(
        media_points(&harness).is_empty(),
        "collapsed hides mermaid diagram"
    );
    assert!(
        harness
            .app
            .rich_editor
            .laid
            .as_ref()
            .unwrap()
            .blocks
            .iter()
            .flat_map(|block| block.chrome.iter())
            .any(|chrome| { chrome.kind == ActionKind::CodeLanguage && chrome.text == "Mermaid" }),
        "collapsed mermaid keeps its language name in the card header"
    );
    harness.click(Role::Button, tr("preview-code-unfold"));
    harness.settle();
    assert!(!harness.app.rich_editor.code_collapsed.contains(&block_id));
    assert_eq!(media_points(&harness).len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

fn source_border_color(harness: &Harness<App>) -> aimio_markdown::scene::Color {
    harness.app.rich_editor.laid.as_ref().expect("laid").blocks[0]
        .items
        .iter()
        .find_map(|item| match item {
            Item::Border { color, .. } => Some(*color),
            _ => None,
        })
        .expect("source card border")
}

#[test]
fn image_block_source_card_is_editable() {
    let (mut harness, root) = open_document("phase22-image", "![Alt](pic.png)\n\nTail\n");
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    harness.settle();
    let toggle = action_point(&harness, ActionKind::MediaSourceToggle).expect("source toggle");
    harness.click_at(toggle);
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    let active_border = source_border_color(&harness);
    // 光标移出源码框：焦点环回到常态边框色（源码卡保持展开）。
    let (tx, ty) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((tx, ty));
    harness.settle();
    assert!(harness.app.rich_editor.source_open == Some(block_id));
    assert_ne!(
        source_border_color(&harness),
        active_border,
        "clicking outside drops the blue focus ring"
    );
    // 点击源码框：激活编辑并恢复蓝色焦点环。
    let (x, y) = super::paragraph_screen_point(&harness, "![Alt](pic.png)");
    harness.click_at((x, y));
    harness.settle();
    assert_eq!(
        source_border_color(&harness),
        active_border,
        "clicking source card activates the blue focus ring"
    );
    harness.key(Key::End);
    harness.settle();
    harness.type_text("!");
    harness.settle();
    assert!(
        harness.app.editor.starts_with("![Alt](pic.png)!"),
        "image source edits markdown: {:?}",
        harness.app.editor
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn scrolled_media_zoom_keeps_scroll() {
    let mut markdown = String::new();
    for i in 0..40 {
        markdown.push_str(&format!("Paragraph {i} filler line.\n\n"));
    }
    markdown.push_str("```mermaid\ngraph TD\nA-->B\n```\n\n");
    for i in 0..40 {
        markdown.push_str(&format!("Tail {i} filler line.\n\n"));
    }
    let (mut harness, root) = open_document("phase22-scrolled-zoom", &markdown);
    unlock(&mut harness);
    let diagram = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc
        .blocks
        .iter()
        .find(|block| matches!(block.kind, BlockKind::CodeBlock { .. }))
        .unwrap()
        .id;
    harness.app.viewport.pending_anchor = Some((diagram, 0.0));
    harness.settle();
    let before = harness.app.viewport.offset;
    assert!(before > 300.0, "scrolled down: {before}");
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    let zoom = action_point(&harness, ActionKind::CodeZoom).expect("one-frame zoom button");
    harness.settle();
    harness.click_at(zoom);
    harness.settle();
    assert!(harness.app.lightbox.is_open());
    let after = harness.app.viewport.offset;
    assert!(
        (after - before).abs() < 2.0,
        "zoom keeps scroll: before={before} after={after}"
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());
    let _ = std::fs::remove_dir_all(&root);
}
