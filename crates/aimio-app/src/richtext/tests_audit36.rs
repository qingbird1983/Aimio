//! 审计 36 app 侧回归：只读源码卡收起保持光标、越界 source_media 清理、选区移除链接、
//! 图片右键无死项、读失败文档解锁拦截、失焦清远程观察表。

use aimio_i18n::tr;
use aimio_markdown::document::{BlockKind, EditKind};
use aimio_markdown::scene::{ActionKind, HitPayload};
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use crate::app::{App, Layout};
use crate::workspace::document::Document;

use super::{editor_rect, open_document, paragraph_screen_point, unlock};

fn media_point(harness: &Harness<App>, block_index: usize, media_index: usize) -> (f32, f32) {
    let origin = editor_rect(harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let rect = laid.blocks[block_index].media[media_index].rect;
    (
        origin.x + rect.x + rect.width * 0.25,
        origin.y + laid.tops[block_index] + rect.y + rect.height * 0.5,
    )
}

fn source_toggle_point(harness: &Harness<App>, payload: &str) -> Option<(f32, f32)> {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Action {
                kind: ActionKind::MediaSourceToggle,
                payload: got,
                ..
            } if got == payload => Some((
                origin.x + hit.rect.x + hit.rect.width * 0.5,
                origin.y + hit.rect.y + hit.rect.height * 0.5,
            )),
            _ => None,
        })
}

/// 审计 36 Should 14：收起只读徽标源码卡保持原光标与选区，不把光标弹出当前块。
#[test]
fn closing_readonly_badge_source_keeps_caret_in_block() {
    let (mut harness, root) = open_document(
        "audit36-readonly-card",
        "Before ![B](https://e.com/b.svg) after\n\nNext paragraph\n",
    );
    unlock(&mut harness);
    let (bx, by) = paragraph_screen_point(&harness, "Before");
    harness.click_at((bx, by));
    harness.settle();
    let block_id = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret
        .block;
    let before = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret
        .clone();

    let (mx, my) = media_point(&harness, 0, 0);
    harness.move_to((mx, my));
    harness.settle();
    let toggle = source_toggle_point(&harness, "0").expect("badge source toggle");
    harness.click_at(toggle);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(block_id));
    assert_eq!(
        harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection()
            .caret
            .block,
        block_id,
        "opening read-only card does not move caret"
    );

    harness.move_to((mx, my));
    harness.settle();
    let toggle = source_toggle_point(&harness, "0").expect("badge source toggle to close");
    harness.click_at(toggle);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, None);
    let after = &harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .unwrap()
        .doc_selection()
        .caret;
    assert_eq!(
        after.block, before.block,
        "closing read-only card keeps caret in the same block"
    );
    assert_eq!(after.path, before.path);
    assert_eq!(after.offset, before.offset);
    let _ = std::fs::remove_dir_all(&root);
}

/// 审计 36 Nice：删除 HTML raw 内 `<img>` 后越界 source_media 清理、源码卡结束展开。
#[test]
fn removing_html_image_clears_out_of_range_source_media() {
    let raw = "<table><tr><td><img src=\"a.png\" alt=\"A\"><img src=\"b.png\" alt=\"B\"></td></tr></table>";
    let (mut harness, root) = open_document("audit36-source-range", &format!("{raw}\n"));
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;
    assert!(
        matches!(
            harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].kind,
            BlockKind::HtmlBlock { .. }
        ),
        "fixture is an HTML block"
    );
    let state = &mut harness.app.rich_editor;
    state.source_open = Some(block_id);
    state.source_media.insert(block_id, Some(1));
    harness.app.display.expand(block_id);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(block_id));
    assert_eq!(
        harness.app.rich_editor.source_media.get(&block_id).copied(),
        Some(Some(1)),
        "second image source target is valid before deletion"
    );

    let next = raw.replace("<img src=\"b.png\" alt=\"B\">", "");
    harness
        .app
        .rich_editor
        .editor
        .as_mut()
        .unwrap()
        .edit_source_block(block_id, &next, 0, EditKind::Typing)
        .expect("edit HTML raw");
    harness.frame();
    harness.settle();
    assert_eq!(
        harness.app.rich_editor.source_open, None,
        "stale source card target must close"
    );
    assert!(
        !harness.app.rich_editor.source_media.contains_key(&block_id),
        "out-of-range source_media entry is cleared"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 审计 36 Nice：选中链接文字后右键仍可移除链接。
#[test]
fn selecting_link_text_allows_remove_link_from_context_menu() {
    let (mut harness, root) = open_document("audit36-remove-link", "[link](https://e.test)\n");
    unlock(&mut harness);
    let (x, y) = paragraph_screen_point(&harness, "link");
    harness.click_at((x, y));
    harness.settle();
    harness.key(Key::Home);
    harness.settle();
    harness.shortcut(Shortcut::new(Key::End).shift());
    harness.settle();
    assert!(
        !harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .doc_selection()
            .is_empty(),
        "selection covers link text"
    );
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.get(Role::MenuItem, tr("richtext-link-remove-action"));
    harness.click(Role::MenuItem, tr("richtext-link-remove-action"));
    harness.settle();
    assert_eq!(harness.app.editor, "link\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.editor, "[link](https://e.test)\n");
    let _ = std::fs::remove_dir_all(&root);
}

/// 审计 36 Nice：右键行内图片不再出现无反应的「编辑图片…」死项。
#[test]
fn image_context_menu_has_no_dead_edit_image_item() {
    let (mut harness, root) = open_document("audit36-image-menu", "Before ![Alt](pic.png) after\n");
    unlock(&mut harness);
    let (x, y) = media_point(&harness, 0, 0);
    harness.secondary_click_at((x, y));
    harness.settle();
    harness.get(Role::MenuItem, tr("menu-undo"));
    assert!(
        harness
            .all(Role::MenuItem)
            .into_iter()
            .all(|item| item.name() != Some("编辑图片…")),
        "dead edit-image menu item must be gone"
    );
    assert!(
        harness.app.rich_editor.menu_object.is_none(),
        "image right-click records no inline-edit object context"
    );
    harness.key(Key::Escape);
    harness.settle();
    let _ = std::fs::remove_dir_all(&root);
}

/// 审计 36 Should 17：读取失败/无文档不能解锁成空编辑会话；已读成功仍正常解锁。
#[test]
fn failed_document_cannot_unlock_into_empty_editor() {
    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.layout = Layout::Preview;
    app.document = Document::Failed {
        name: "bad.md".into(),
        error: "read failed".into(),
    };
    app.units_ready = true;
    app.offscreen_unlock = true;
    crate::richtext::poll_offscreen_unlock(&mut app);
    assert!(!app.offscreen_unlock);
    assert!(app.page_locked, "failed document stays locked");
    assert!(
        app.rich_editor.editor.is_none(),
        "no empty editing session is created"
    );
    app.toggle_lock();
    assert!(app.page_locked, "manual unlock click also stays locked");
    assert!(app.rich_editor.editor.is_none());
    assert!(!app.is_editing_page());

    app.document = Document::Loaded {
        name: "ok.md".into(),
    };
    app.set_source_text("body\n");
    app.offscreen_unlock = true;
    crate::richtext::poll_offscreen_unlock(&mut app);
    assert!(!app.page_locked, "loaded document still unlocks");
    assert!(app.rich_editor.editor.is_some());
}

/// 审计 36 Should 16：失焦/离开编辑页清空远程观察表。
#[test]
fn blur_clears_remote_watch() {
    let mut state = crate::richtext::RichEditorState::default();
    state.remote_watch.push(("https://e.com/a.png".into(), 100));
    state.blur();
    assert!(state.remote_watch.is_empty());
}

#[test]
fn shared_source_display_reaches_preview_and_editing_layout_keys() {
    let (mut harness, root) =
        open_document("phase29-shared-display", "# Title\n\nBody paragraph.\n");
    harness.settle();
    let block = harness
        .app
        .base_reading
        .last_layout()
        .expect("preview layout")
        .blocks[0]
        .id;
    let pin = 0..2;
    let display = aimio_markdown::typeset::SourceDisplay {
        expanded: Some(block),
        marker_pins: vec![pin],
    };
    harness.app.display = display.clone();
    harness.frame();
    harness.settle();
    assert_eq!(
        harness
            .app
            .base_reading
            .last_layout()
            .expect("preview layout")
            .key
            .display,
        display
    );

    unlock(&mut harness);
    harness.frame();
    harness.settle();
    assert_eq!(
        harness
            .app
            .rich_editor
            .laid
            .as_ref()
            .expect("editing layout")
            .key
            .display,
        display,
        "editing page consumes the same shared display state as preview"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn layout_switch_keeps_selection_between_preview_and_source() {
    let (mut harness, root) = open_document(
        "phase29-selection-switch",
        "# 标题\n\nAlpha **bold** omega.\n\nTail.\n",
    );
    let source = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .doc
        .source
        .clone();
    let a = source.find("Alpha").unwrap() + 1;
    let b = source.find("omega").unwrap() + 2;
    harness.app.rich_editor.editor.as_mut().unwrap().selection =
        aimio_markdown::document::SourceSelection::new(a, b);
    harness.app.set_layout(Layout::Source);
    harness.frame();
    harness.settle();
    assert_eq!(harness.app.text.selection().anchor, a);
    assert_eq!(harness.app.text.selection().caret, b);

    let c = source.find("bold").unwrap();
    let d = c + "bo".len();
    harness
        .app
        .text
        .set_selection(aimio_markdown::document::SourceSelection::new(c, d));
    harness.app.set_layout(Layout::Preview);
    harness.frame();
    harness.settle();
    let selection = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .selection;
    assert_eq!(
        selection,
        aimio_markdown::document::SourceSelection::new(c, d),
        "source page selection returns to preview unchanged"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 审计 45 附录：预览→源码→预览切换保留滚动锚点（不再被新滚动容器从 0 覆盖回文首）。
#[test]
fn layout_switch_keeps_scroll_anchor_between_preview_and_source() {
    let mut md = String::new();
    for index in 0..120 {
        md.push_str(&format!(
            "## 小节 {index}\n\n第 {index} 段正文内容用于滚动测试。\n\n"
        ));
    }
    let (mut harness, root) = open_document("layout-anchor", &md);
    for _ in 0..6 {
        harness.scroll_at((700., 420.), 0., 900.);
        harness.frame();
    }
    harness.settle();
    let preview_offset = harness.app.viewport.offset;
    assert!(preview_offset > 100.0, "preview scrolls: {preview_offset}");

    harness.app.set_layout(Layout::Source);
    harness.frame();
    harness.settle();
    assert!(
        harness.app.source_scroll_offset > 100.0,
        "source starts at preview position, got {}",
        harness.app.source_scroll_offset
    );

    harness.app.set_layout(Layout::Preview);
    harness.frame();
    harness.settle();
    assert!(
        harness.app.viewport.offset > 100.0,
        "returning to preview stays at the anchor, got {}",
        harness.app.viewport.offset
    );
    let _ = std::fs::remove_dir_all(&root);
}
