//! Phase-22 编辑态媒体块：折叠源码卡展开 / 复制 / Esc 收起、图表放大、图片源码编辑、
//! 多徽标逐项链接按钮与链接浮层面板（写回只改目标徽标）。

use aimio_i18n::tr;
use aimio_markdown::document::PlacePath;
use aimio_markdown::scene::{ActionKind, HitPayload};
use aimio_markdown::typeset::Item;
use cpui::{Key, Shortcut};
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

fn link_hit_point(harness: &Harness<App>, name: &str) -> Option<(f32, f32)> {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::ImageLinkEdit { name: n, .. } if n == name => Some((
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
    assert!(!harness.app.rich_editor.source_open.contains(&block_id));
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
    assert!(harness.app.rich_editor.source_open.contains(&block_id));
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
    assert!(!harness.app.rich_editor.source_open.contains(&block_id));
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
    harness.app.rich_editor.scroll_to = Some(1200.0);
    harness.settle();
    let before = harness.app.rich_editor.view_offset;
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
            "frame {i}: offset={} scroll_to={:?} follow={} source_open={:?} focused={}",
            harness.app.rich_editor.view_offset,
            harness.app.rich_editor.scroll_to,
            harness.app.rich_editor.follow,
            harness.app.rich_editor.source_open,
            harness.app.rich_editor.focused,
        );
        harness.frame();
    }
    let after = harness.app.rich_editor.view_offset;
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
    assert!(harness.app.rich_editor.source_open.contains(&math_id));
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
    assert!(harness.app.rich_editor.source_open.contains(&math_id));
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
        harness.app.rich_editor.cache.last_misses, 0,
        "media hover must not re-layout"
    );
    harness.settle();
    let zoom = action_point(&harness, ActionKind::MediaZoom).expect("zoom button");
    assert!(action_point(&harness, ActionKind::MediaSourceToggle).is_some());
    harness.click_at(zoom);
    harness.settle();
    assert!(harness.app.lightbox.is_open());
    harness.key(Key::Escape);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());

    // 重新悬停媒体（指针仍在原位）→ 点源码按钮展开。
    harness.move_to(media[0]);
    harness.settle();
    let toggle = action_point(&harness, ActionKind::MediaSourceToggle).expect("source toggle");
    harness.click_at(toggle);
    harness.settle();
    assert!(harness.app.rich_editor.source_open.contains(&block_id));
    let block = &harness.app.rich_editor.laid.as_ref().unwrap().blocks[0];
    assert_eq!(block.text, "graph TD\nA-->B");
    assert!(
        !block
            .items
            .iter()
            .any(|item| matches!(item, Item::Text { text, .. } if text == "Mermaid"))
    );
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
    assert!(harness.app.rich_editor.source_open.contains(&block_id));
    let active_border = source_border_color(&harness);
    // 光标移出源码框：焦点环回到常态边框色（源码卡保持展开）。
    let (tx, ty) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((tx, ty));
    harness.settle();
    assert!(harness.app.rich_editor.source_open.contains(&block_id));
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
fn html_images_and_markdown_tables_have_no_source_card_in_editing() {
    let markdown = "<p align=\"center\"><img src=\"https://e.com/logo.png\" alt=\"logo\"></p>\n\n| 场景 | 值 |\n| --- | --- |\n| a | 1 |\n\nTail\n";
    let (mut harness, root) = open_document("phase22-no-source", markdown);
    unlock(&mut harness);
    let media = media_points(&harness);
    assert_eq!(media.len(), 1, "HTML image is hoverable");
    harness.move_to(media[0]);
    harness.settle();
    assert!(
        action_point(&harness, ActionKind::MediaSourceToggle).is_none(),
        "HTML image must not expose a source toggle"
    );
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
        ActionKind::MediaSourceCopy | ActionKind::MediaSourceClose
    )));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn html_inline_link_panel_edits_html_run_and_removes_link() {
    let markdown = "<a href=\"https://e.com/a\"><img src=\"data:image/png;base64,iVBORw0KGgo=\" alt=\"a\"></a>\n\nTail\n";
    let (mut harness, root) = open_document("phase22-html-link", markdown);
    unlock(&mut harness);
    let media = media_points(&harness);
    assert_eq!(media.len(), 1, "inline html img must become a media slot");
    // move_to 本身是一帧：悬停后同帧就应有 Link 按钮命中（不等动画/重排）。
    harness.move_to(media[0]);
    assert_eq!(
        harness.app.rich_editor.cache.last_misses, 0,
        "media hover must not re-layout"
    );
    let btn = link_hit_point(&harness, "a").expect("one-frame hover link button");
    harness.settle();
    harness.click_at(btn);
    harness.settle();
    let edit = harness
        .app
        .rich_editor
        .image_link_edit
        .as_ref()
        .expect("html link panel");
    assert_eq!(edit.name, "a");
    assert_eq!(edit.url, "https://e.com/a");

    harness.click(Role::TextInput, tr("richtext-link-url-label"));
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("https://e.com/new");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness.app.editor.contains("href=\"https://e.com/new\""),
        "html link updated: {:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.contains("alt=\"a\""));
    assert!(!harness.app.editor.contains("https://e.com/a"));

    // 再次悬停打开面板 → 移除链接只去外层 <a>，图片保留。
    harness.move_to(media[0]);
    harness.settle();
    let btn = link_hit_point(&harness, "a").expect("link button after apply");
    harness.click_at(btn);
    harness.settle();
    harness.click(Role::Button, tr("richtext-link-remove-action"));
    harness.settle();
    assert!(
        !harness.app.editor.contains("<a href"),
        "{:?}",
        harness.app.editor
    );
    assert!(harness.app.editor.contains("alt=\"a\""));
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
    harness.app.rich_editor.scroll_to = Some(1200.0);
    harness.settle();
    let before = harness.app.rich_editor.view_offset;
    assert!(before > 300.0, "scrolled down: {before}");
    let media = media_points(&harness);
    assert_eq!(media.len(), 1);
    harness.move_to(media[0]);
    let zoom = action_point(&harness, ActionKind::MediaZoom).expect("one-frame zoom button");
    harness.settle();
    harness.click_at(zoom);
    harness.settle();
    assert!(harness.app.lightbox.is_open());
    let after = harness.app.rich_editor.view_offset;
    assert!(
        (after - before).abs() < 2.0,
        "zoom keeps scroll: before={before} after={after}"
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(!harness.app.lightbox.is_open());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn badge_link_buttons_and_panel_only_touch_the_target_badge() {
    let markdown = "[![a](pic.png)](https://e.com/a) [![b](pic.png)](https://e.com/b)\n\nTail\n";
    let (mut harness, root) = open_document("phase22-badges", markdown);
    unlock(&mut harness);
    let media = media_points(&harness);
    assert!(media.len() >= 2, "two badge media items: {media:?}");

    // 悬停第一个徽标 → 只有它的 Link 按钮出现（外层 URL 正确）。
    harness.move_to(media[0]);
    harness.settle();
    let first = link_hit_point(&harness, "a").expect("first badge link button");
    assert!(link_hit_point(&harness, "b").is_none());
    harness.click_at(first);
    harness.settle();
    let edit = harness
        .app
        .rich_editor
        .image_link_edit
        .as_ref()
        .expect("image link panel");
    assert_eq!(edit.name, "a");
    assert_eq!(edit.url, "https://e.com/a");
    assert_eq!(harness.all(Role::TextInput).len(), 2, "name + url inputs");

    // 改地址应用：只写目标徽标，另一徽标不动，面板关闭。
    harness.click(Role::TextInput, tr("richtext-link-url-label"));
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.type_text("https://e.com/new");
    harness.settle();
    harness.key(Key::Enter);
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("[![a](pic.png)](https://e.com/new)")
    );
    assert!(
        harness
            .app
            .editor
            .contains("[![b](pic.png)](https://e.com/b)")
    );
    assert!(harness.app.rich_editor.image_link_edit.is_none());

    // 悬停第二个徽标 → 打开它自己的链接，移除只影响它。
    harness.move_to(media[1]);
    harness.settle();
    let second = link_hit_point(&harness, "b").expect("second badge link button");
    assert!(link_hit_point(&harness, "a").is_none());
    harness.click_at(second);
    harness.settle();
    assert_eq!(
        harness
            .app
            .rich_editor
            .image_link_edit
            .as_ref()
            .unwrap()
            .url,
        "https://e.com/b"
    );
    harness.click(Role::Button, tr("richtext-link-remove-action"));
    harness.settle();
    assert!(
        harness
            .app
            .editor
            .contains("[![a](pic.png)](https://e.com/new)")
    );
    assert!(harness.app.editor.contains("![b](pic.png)"));
    assert!(!harness.app.editor.contains("https://e.com/b"));
    assert!(harness.app.rich_editor.image_link_edit.is_none());

    // 移除后该徽标不再出现 Link 按钮；再开第一个徽标，清空名称校验失败保留面板。
    harness.move_to(media[1]);
    harness.settle();
    assert!(link_hit_point(&harness, "b").is_none());
    harness.move_to(media[0]);
    harness.settle();
    let first = link_hit_point(&harness, "a").expect("linked badge still has button");
    harness.click_at(first);
    harness.settle();
    harness.click(Role::TextInput, tr("richtext-media-link-name-label"));
    harness.settle();
    harness.shortcut(Shortcut::command('a'));
    harness.settle();
    harness.key(Key::Backspace);
    harness.settle();
    let apply = harness
        .get(Role::Button, tr("richtext-media-link-apply"))
        .center();
    harness.click_at(apply);
    harness.settle();
    assert_eq!(
        harness.all(Role::TextInput).len(),
        2,
        "validation error keeps panel open"
    );
    assert!(harness.app.rich_editor.image_link_edit.is_some());
    assert!(
        harness
            .app
            .editor
            .contains("[![a](pic.png)](https://e.com/new)")
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.image_link_edit.is_none());
    let _ = std::fs::remove_dir_all(&root);
}
