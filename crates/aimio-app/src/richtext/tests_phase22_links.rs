//! Phase-22 编辑页链接交互（链接浮层已移除）：普通点击链接文字/图片照常落光标可编辑；
//! 悬停链接文字或带链接图片/徽标显示气泡（链接地址 + 按住 Ctrl 键提示）；
//! 按住 Ctrl 悬停变手型，Ctrl+点击打开链接（网络外开 / 本地相对与锚点走文档链接解析）。

use std::time::{Duration, Instant};

use aimio_i18n::tr;
use aimio_markdown::scene::{ActionKind, HitPayload};
use aimio_markdown::typeset::Item;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role, Setup};

use crate::app::{App, Layout};

use super::{editor_rect, open_document, unlock};

fn link_point(harness: &Harness<App>, label: &str) -> (f32, f32) {
    let origin = editor_rect(harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    for (bi, block) in laid.blocks.iter().enumerate() {
        for item in &block.items {
            if let Item::Link { rect, label: l, .. } = item
                && l == label
            {
                return (
                    origin.x + rect.x + rect.width * 0.5,
                    origin.y + laid.tops[bi] + rect.y + rect.height * 0.5,
                );
            }
        }
    }
    panic!("link {label} not found in laid items");
}

fn link_point_in_app(app: &App, label: &str) -> (f32, f32) {
    let origin = app.rich_editor.last_origin.expect("editor canvas origin");
    let laid = app.rich_editor.laid.as_ref().expect("laid");
    for (bi, block) in laid.blocks.iter().enumerate() {
        for item in &block.items {
            if let Item::Link { rect, label: l, .. } = item
                && l == label
            {
                return (
                    origin.0 + rect.x + rect.width * 0.5,
                    origin.1 + laid.tops[bi] + rect.y + rect.height * 0.5,
                );
            }
        }
    }
    panic!("link {label} not found in laid items");
}

fn media_point(harness: &Harness<App>, block_index: usize, media_index: usize) -> (f32, f32) {
    let origin = editor_rect(harness);
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    let rect = laid.blocks[block_index].media[media_index].rect;
    (
        origin.x + rect.x + rect.width * 0.25,
        origin.y + laid.tops[block_index] + rect.y + rect.height * 0.5,
    )
}

fn labels(harness: &Harness<App>) -> Vec<String> {
    harness
        .all(Role::Label)
        .into_iter()
        .filter_map(|element| element.name().map(str::to_owned))
        .collect()
}

fn source_toggle_point(harness: &Harness<App>, slot: u32) -> Option<(f32, f32)> {
    let origin = editor_rect(harness);
    harness
        .app
        .rich_editor
        .scene_hits
        .iter()
        .find_map(|hit| match &hit.payload {
            HitPayload::Action {
                kind: ActionKind::MediaSourceToggle,
                payload,
                ..
            } if payload == &slot.to_string() => Some((
                origin.x + hit.rect.x + hit.rect.width * 0.5,
                origin.y + hit.rect.y + hit.rect.height * 0.5,
            )),
            _ => None,
        })
}

fn card_top(harness: &Harness<App>) -> Option<f32> {
    let laid = harness.app.rich_editor.laid.as_ref()?;
    laid.blocks[0].items.iter().find_map(|item| match item {
        Item::Border { rect, .. } => Some(rect.y),
        _ => None,
    })
}

fn source_text(harness: &Harness<App>) -> String {
    let laid = harness.app.rich_editor.laid.as_ref().expect("laid");
    laid.blocks[0]
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn link_hover_hint_ctrl_click_open_and_plain_click_caret_on_text_badges_and_images() {
    let markdown = "Tail\n\n\
简体中文 · [English](target.md) · [官网](https://arcmd.wl.do/)\n\n\
[![徽标](https://e.com/b.svg)](target.md)\n\n\
<a href=\"target.md\"><img src=\"https://e.com/v.png\" alt=\"版本\"></a>\n";
    let (mut harness, root) = open_document("phase22-links-ctrl", markdown);
    std::fs::write(root.join("target.md"), "Target doc\n").unwrap();
    unlock(&mut harness);
    let hint = tr("richtext-link-ctrl-hint");

    // 文字链接悬停：气泡显示网址 + 按住 Ctrl 键提示；移到普通文本即消失。
    let (web_x, web_y) = link_point(&harness, "官网");
    harness.move_to((web_x, web_y));
    harness.settle();
    let names = labels(&harness);
    assert!(
        names
            .iter()
            .any(|label| label.contains("https://arcmd.wl.do/")),
        "hover shows link url: {names:?}"
    );
    assert!(
        names.iter().any(|label| label.contains(hint)),
        "hover shows ctrl-click hint: {names:?}"
    );
    let (tail_x, tail_y) = super::paragraph_screen_point(&harness, "Tail");
    harness.move_to((tail_x, tail_y));
    harness.settle();
    assert!(
        !labels(&harness).iter().any(|label| label.contains(hint)),
        "hint hides when pointer leaves the link"
    );

    // 徽标与 HTML 图片链接悬停同样显示各自地址。
    let (badge_x, badge_y) = media_point(&harness, 2, 0);
    harness.move_to((badge_x, badge_y));
    harness.settle();
    assert!(
        labels(&harness)
            .iter()
            .any(|label| label.contains("target.md")),
        "linked badge hover shows url: {:?}",
        labels(&harness)
    );
    let (image_x, image_y) = media_point(&harness, 3, 0);
    harness.move_to((image_x, image_y));
    harness.settle();
    assert!(
        labels(&harness)
            .iter()
            .any(|label| label.contains("target.md")),
        "linked html image hover shows url: {:?}",
        labels(&harness)
    );

    // 普通点击链接文字：不弹任何面板，直接落光标进入编辑；Ctrl+K 顶部条仍可编辑链接。
    let (en_x, en_y) = link_point(&harness, "English");
    harness.click_at((en_x, en_y));
    harness.settle();
    assert!(
        harness.app.rich_editor.focused,
        "plain click focuses editor"
    );
    {
        let editor = harness.app.rich_editor.editor.as_ref().unwrap();
        let paragraph = editor.doc.blocks.get(1).unwrap().id;
        assert_eq!(
            editor.doc_selection().caret.block,
            paragraph,
            "plain click places caret inside the link paragraph"
        );
    }
    harness.shortcut(Shortcut::command('k'));
    harness.settle();
    assert!(
        harness.app.rich_editor.link_edit.is_some(),
        "Ctrl+K still edits the text link via the top bar"
    );
    harness.key(Key::Escape);
    harness.settle();

    // 普通点击徽标/图片本体：不打开链接、不跳转文档。
    let (badge_x, badge_y) = media_point(&harness, 2, 0);
    harness.click_at((badge_x, badge_y));
    harness.settle();
    assert!(
        harness
            .app
            .document_path
            .as_ref()
            .is_some_and(|path| path.ends_with("doc.md")),
        "plain click on a linked badge does not open its link"
    );

    // Ctrl+点击本地图片徽标：新窗口打开 target.md，主窗口仍停留在 doc.md（编辑状态不变）。
    let main_document = harness.app.document_path.clone();
    let main_editor = harness.app.editor.clone();
    harness.hold_command(true);
    let (image_x, image_y) = media_point(&harness, 3, 0);
    harness.move_to((image_x, image_y));
    harness.settle();
    harness.click_at((image_x, image_y));
    harness.settle();
    harness.hold_command(false);
    harness.settle();
    assert_eq!(harness.app.document_path, main_document);
    assert_eq!(harness.app.editor, main_editor);
    assert_eq!(
        harness.app.doc_windows.sessions.len(),
        1,
        "ctrl+click queued and opened one document window"
    );
    let child = harness.app.doc_windows.sessions.values().next().unwrap();
    assert!(
        child
            .document_path
            .as_ref()
            .is_some_and(|path| path.ends_with("target.md")),
        "new window targets the linked document: {:?}",
        child.document_path
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ctrl_click_local_markdown_opens_new_window_editing_without_touching_current_editor() {
    let markdown = "Intro text\n\n[Other](target.md#intro)\n";
    let (mut harness, root) = open_document("phase22-links-window", markdown);
    let target = root.join("target.md");
    std::fs::write(&target, "# Intro\n\nTarget doc\n").unwrap();
    unlock(&mut harness);
    let main_path = harness.app.document_path.clone();
    let main_editor = harness.app.editor.clone();

    let (x, y) = link_point(&harness, "Other");
    harness.hold_command(true);
    harness.move_to((x, y));
    harness.settle();
    harness.click_at((x, y));
    harness.settle();
    harness.hold_command(false);
    harness.settle();

    // 当前窗口：文档、内容、光标与编辑页状态全部不变。
    assert_eq!(harness.app.document_path, main_path);
    assert_eq!(harness.app.editor, main_editor);
    assert!(harness.app.is_editing_page());
    assert!(
        harness
            .app
            .document_path
            .as_ref()
            .is_some_and(|path| path.ends_with("doc.md"))
    );

    let window = *harness
        .app
        .doc_windows
        .sessions
        .keys()
        .next()
        .expect("new document window session queued");
    let child = *harness.app.doc_windows.sessions.remove(&window).unwrap();
    assert_eq!(child.layout, Layout::Preview);
    assert!(
        child.offscreen_unlock,
        "new window unlocks into editing once loaded"
    );
    assert_eq!(child.pending_anchor.as_deref(), Some("intro"));
    assert!(
        child
            .document_path
            .as_ref()
            .is_some_and(|path| path.ends_with("target.md")),
        "child session targets target.md: {:?}",
        child.document_path
    );

    // 独立驱动子会话：文档读盘/解析落地后自动进入所见即所得编辑页。
    let mut child_harness = Harness::with(Setup::new().size(1000, 700), child);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !(child_harness.app.is_editing_page()
        && child_harness.app.units_ready
        && child_harness.app.editor.contains("Target doc"))
    {
        assert!(
            Instant::now() < deadline,
            "new window did not enter editing page: locked={} ready={} editor={:?}",
            child_harness.app.page_locked,
            child_harness.app.units_ready,
            child_harness.app.editor
        );
        child_harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        child_harness
            .app
            .document_path
            .as_ref()
            .is_some_and(|path| path.ends_with("target.md"))
    );
    assert!(child_harness.app.editor.contains("Target doc"));
    // 主窗口会话仍保持原文档与原内容。
    assert_eq!(harness.app.document_path, main_path);
    assert_eq!(harness.app.editor, main_editor);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn badge_source_buttons_expand_shared_card_and_switch_by_badge() {
    let markdown = "[![Build](https://e.com/ci.svg)](https://ci.example) \
[![Docs](https://e.com/docs.svg)](https://docs.example)\n\nTail\n";
    let (mut harness, root) = open_document("phase22-badge-sources", markdown);
    unlock(&mut harness);
    let block_id = harness.app.rich_editor.editor.as_ref().unwrap().doc.blocks[0].id;

    // 悬停徽标 0 → 出现源码按钮；点击展开源码卡（只读）。
    let (x, y) = media_point(&harness, 0, 0);
    harness.move_to((x, y));
    harness.settle();
    let toggle0 = source_toggle_point(&harness, 0).expect("badge 0 source button on hover");
    harness.click_at(toggle0);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(block_id));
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
    let top0 = card_top(&harness).expect("source card visible for badge 0");
    let text0 = source_text(&harness);
    assert!(
        text0.contains("Build") && text0.contains("ci.example"),
        "badge 0 source shown: {text0:?}"
    );
    assert!(
        !text0.contains("docs.example"),
        "card shows only target badge: {text0:?}"
    );

    // 悬停同排徽标 1 → 点源码按钮：卡位不变，内容切到徽标 1 的源码。
    let (x1, y1) = media_point(&harness, 0, 1);
    harness.move_to((x1, y1));
    harness.settle();
    let toggle1 = source_toggle_point(&harness, 1).expect("badge 1 source button on hover");
    harness.click_at(toggle1);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, Some(block_id));
    assert_eq!(
        harness
            .app
            .rich_editor
            .source_media
            .get(&block_id)
            .copied()
            .flatten(),
        Some(1)
    );
    let top1 = card_top(&harness).expect("source card visible for badge 1");
    assert!(
        (top0 - top1).abs() < 0.01,
        "source card position stays fixed: {top0} vs {top1}"
    );
    let text1 = source_text(&harness);
    assert!(
        text1.contains("Docs") && text1.contains("docs.example"),
        "badge 1 source shown: {text1:?}"
    );
    assert!(
        !text1.contains("ci.example"),
        "card switched content: {text1:?}"
    );

    // 同目标再点收起。
    let (x1, y1) = media_point(&harness, 0, 1);
    harness.move_to((x1, y1));
    harness.settle();
    let toggle1 = source_toggle_point(&harness, 1).expect("badge 1 source button available");
    harness.click_at(toggle1);
    harness.settle();
    assert_eq!(harness.app.rich_editor.source_open, None);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn clicking_plain_text_after_link_hover_places_caret() {
    let (mut harness, root) =
        open_document("phase22-links-caret", "Tail\n\n[English](README.en.md)\n");
    unlock(&mut harness);
    let (x, y) = link_point(&harness, "English");
    harness.move_to((x, y));
    harness.settle();
    let (tail_x, tail_y) = super::paragraph_screen_point(&harness, "Tail");
    harness.click_at((tail_x, tail_y));
    harness.settle();
    let editor = harness.app.rich_editor.editor.as_ref().unwrap();
    assert_eq!(editor.doc_selection().caret.block, editor.doc.blocks[0].id);
    assert!(
        editor.doc_selection().caret.path == aimio_markdown::document::PlacePath::Text,
        "plain text click still places caret"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 审计 36 Must 2 / Should 15：子窗口里再次 Ctrl+点击本地 md 由根唯一注册表开第二个窗口
/// （键不冲突、两个会话独立各自内容正确），关脏子窗口触发确认；新会话读盘前已有 waker。
#[test]
fn ctrl_click_in_child_window_opens_second_independent_session_and_close_checks_dirty() {
    let (mut harness, root) = open_document(
        "phase22-nested-window",
        "# Main\n\n[First](first.md#intro)\n",
    );
    let first = root.join("first.md");
    let second = root.join("second.md");
    std::fs::write(&first, "# Intro\n\n[Second](second.md#part)\n").unwrap();
    std::fs::write(&second, "# Part\n\nSecond target body\n").unwrap();
    unlock(&mut harness);

    let (x, y) = link_point(&harness, "First");
    harness.hold_command(true);
    harness.move_to((x, y));
    harness.settle();
    harness.click_at((x, y));
    harness.settle();
    harness.hold_command(false);
    harness.settle();
    let first_window = cpui::Window::named(("doc", 0));
    assert_eq!(harness.app.doc_windows.sessions.len(), 1);
    assert!(harness.app.doc_windows.sessions.contains_key(&first_window));
    {
        let child1 = harness
            .app
            .doc_windows
            .session_ref(first_window)
            .expect("first child session");
        assert!(
            child1.ui_waker.is_some(),
            "child gets a real waker before its load thread starts"
        );
        assert!(
            child1.doc_windows.sessions.is_empty(),
            "child session does not own a window registry"
        );
        assert_eq!(child1.pending_anchor.as_deref(), Some("intro"));
    }

    // 根 App::ui 按 ui.window() 派发到子会话内部渲染，等它自动解锁进入编辑页。
    harness
        .ctx
        .set_windows(first_window, &[cpui::Window::MAIN, first_window]);
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        harness.frame();
        let ready = harness
            .app
            .doc_windows
            .session_ref(first_window)
            .is_some_and(|child| {
                child.is_editing_page() && child.units_ready && child.editor.contains("Second")
            });
        if ready {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "child window did not enter editing"
        );
        std::thread::sleep(Duration::from_millis(2));
    }

    // 在子窗口里 Ctrl+点击第二个链接：共享队列由根统一开窗，分配 id 1。
    let (cx, cy) = {
        let child = harness.app.doc_windows.session_ref(first_window).unwrap();
        link_point_in_app(child, "Second")
    };
    harness.hold_command(true);
    harness.move_to((cx, cy));
    harness.settle();
    harness.click_at((cx, cy));
    harness.settle();
    harness.hold_command(false);
    harness.settle();
    let second_window = cpui::Window::named(("doc", 1));
    assert_ne!(first_window, second_window);
    assert_eq!(
        harness.app.doc_windows.sessions.len(),
        2,
        "second document window is registered under a unique key"
    );
    assert!(
        harness
            .app
            .doc_windows
            .sessions
            .contains_key(&second_window)
    );
    {
        let child1 = harness.app.doc_windows.session_ref(first_window).unwrap();
        assert!(
            child1
                .document_path
                .as_ref()
                .is_some_and(|path| path.ends_with("first.md")),
            "first child keeps first.md"
        );
        assert!(child1.editor.contains("Second"));
        let child2 = harness.app.doc_windows.session_ref(second_window).unwrap();
        assert!(
            child2
                .document_path
                .as_ref()
                .is_some_and(|path| path.ends_with("second.md")),
            "second child targets second.md"
        );
        assert_eq!(child2.pending_anchor.as_deref(), Some("part"));
        assert!(child2.ui_waker.is_some());
    }

    // 驱动第二个子窗口落地，验证两个会话独立持有各自内容。
    harness.ctx.set_windows(
        second_window,
        &[cpui::Window::MAIN, first_window, second_window],
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        harness.frame();
        let ready = harness
            .app
            .doc_windows
            .session_ref(second_window)
            .is_some_and(|child| {
                child.is_editing_page()
                    && child.units_ready
                    && child.editor.contains("Second target body")
            });
        if ready {
            break;
        }
        assert!(Instant::now() < deadline, "second child did not load");
        std::thread::sleep(Duration::from_millis(2));
    }
    let child1 = harness.app.doc_windows.session_ref(first_window).unwrap();
    assert!(
        child1
            .document_path
            .as_ref()
            .is_some_and(|path| path.ends_with("first.md"))
    );
    assert!(child1.editor.contains("Second"));

    // 关窗按窗口查根注册表里的真实会话：干净的子窗口放行，脏的第二窗口触发确认。
    assert!(
        cpui::App::close_requested(&mut harness.app, first_window),
        "clean first child closes without prompt"
    );
    {
        let child2 = harness
            .app
            .doc_windows
            .session(second_window)
            .expect("second child session");
        child2.dirty = true;
        child2.editor.push_str(" unsaved");
    }
    assert!(
        !cpui::App::close_requested(&mut harness.app, second_window),
        "dirty second child must be blocked for unsaved confirmation"
    );
    let child2 = harness.app.doc_windows.session_ref(second_window).unwrap();
    assert!(matches!(
        child2.unsaved,
        Some(crate::workspace::document::UnsavedProceed::CloseWindow)
    ));
    let child1 = harness.app.doc_windows.session_ref(first_window).unwrap();
    assert!(child1.unsaved.is_none(), "first child is unaffected");
    let _ = std::fs::remove_dir_all(&root);
}
