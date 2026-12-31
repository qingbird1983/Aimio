//! Phase-20 M3 Harness 回归：顶层块手柄显隐/位置、块菜单四项与禁用态、`Alt+↑/↓` 快捷键、
//! 一步撤销与窄窗钳制。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role, Setup};

use super::{editor_rect, open_document, paragraph_screen_point, unlock};
use crate::app::App;

fn click_text(harness: &mut Harness<App>, needle: &str) {
    let (x, y) = paragraph_screen_point(harness, needle);
    harness.click_at((x, y));
    harness.settle();
}

fn handle_rect(harness: &Harness<App>) -> Option<cpui::Rect> {
    let name = tr("richtext-block-handle");
    harness
        .find(Role::Button, name)
        .map(|element| element.rect())
}

fn click_handle(harness: &mut Harness<App>) {
    let name = tr("richtext-block-handle");
    harness.click(Role::Button, name);
    harness.settle();
}

fn click_menu_item(harness: &mut Harness<App>, label: &str) -> cpui::FrameOutput {
    let output = harness.click(Role::MenuItem, label);
    harness.settle();
    output
}

fn esc(harness: &mut Harness<App>) {
    harness.key(Key::Escape);
    harness.settle();
}

#[test]
fn block_handle_menu_moves_copies_deletes_and_undoes() {
    let (mut harness, root) = open_document("phase20-m3-menu", "First\n\nSecond\n\nThird\n");
    unlock(&mut harness);

    // 解锁后未聚焦正文且指针不在正文：不显示手柄。
    assert!(
        handle_rect(&harness).is_none(),
        "handle hidden without hover/caret"
    );
    click_text(&mut harness, "Second");
    let rect = handle_rect(&harness).expect("handle visible for caret block");
    let canvas = editor_rect(&harness);
    assert!(
        rect.x < canvas.x,
        "handle in left gutter: {rect:?} vs {canvas:?}"
    );
    assert!(
        rect.x + rect.w <= canvas.x + 0.5,
        "handle must not cover content column: {rect:?} vs {canvas:?}"
    );
    assert!(rect.x >= 0.0, "handle clamped inside window");

    // 菜单四项与上移：一步撤销。
    click_handle(&mut harness);
    for key in [
        "richtext-block-move-up",
        "richtext-block-move-down",
        "richtext-block-copy-markdown",
        "richtext-block-delete",
    ] {
        let label = tr(key);
        assert!(
            harness.find(Role::MenuItem, label).is_some(),
            "block menu item {key} present"
        );
    }
    let up = tr("richtext-block-move-up");
    click_menu_item(&mut harness, up);
    assert_eq!(harness.app.text.text(), "Second\n\nFirst\n\nThird\n");
    assert!(
        harness.find(Role::MenuItem, up).is_none(),
        "menu closes after choosing"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "First\n\nSecond\n\nThird\n");

    // 复制 Markdown：写剪贴板、不改文档。
    click_text(&mut harness, "Second");
    click_handle(&mut harness);
    let copy = tr("richtext-block-copy-markdown");
    let output = click_menu_item(&mut harness, copy);
    assert_eq!(output.clipboard.as_deref(), Some("Second"));
    assert_eq!(harness.app.text.text(), "First\n\nSecond\n\nThird\n");

    // 删除块：一步撤销回到原文。
    click_text(&mut harness, "Second");
    click_handle(&mut harness);
    let delete = tr("richtext-block-delete");
    click_menu_item(&mut harness, delete);
    assert_eq!(harness.app.text.text(), "First\n\nThird\n");
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "First\n\nSecond\n\nThird\n");

    // 首块上移禁用：点击无效果且菜单保持打开；Esc 关闭并回焦画布。
    click_text(&mut harness, "First");
    click_handle(&mut harness);
    click_menu_item(&mut harness, up);
    assert_eq!(harness.app.text.text(), "First\n\nSecond\n\nThird\n");
    assert!(
        harness.find(Role::MenuItem, up).is_some(),
        "disabled item keeps menu open"
    );
    esc(&mut harness);
    assert!(harness.find(Role::MenuItem, up).is_none());
    assert!(
        harness.app.rich_editor.focused,
        "closing menu refocuses editor"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn handle_survives_moving_to_gutter_and_click_opens_menu() {
    let (mut harness, root) = open_document("phase20-m3-hover", "Alpha\n\nBeta\n");
    unlock(&mut harness);
    // 未点击正文：仅悬停正文块即可显示手柄。
    let (bx, by) = paragraph_screen_point(&harness, "Beta");
    harness.move_to((bx, by));
    harness.settle();
    let rect = handle_rect(&harness).expect("hover shows handle");
    let canvas = editor_rect(&harness);

    // 移入正文列左留白（正文与手柄之间的缝隙）：手柄保持不消失/不跳走。
    let gutter_y = rect.y + rect.h * 0.5;
    harness.move_to((canvas.x - 3.0, gutter_y));
    harness.settle();
    assert_eq!(
        handle_rect(&harness),
        Some(rect),
        "handle persists while pointer crosses the gutter gap"
    );

    // 移到手柄上并点击：菜单弹出。
    harness.move_to((rect.x + rect.w * 0.5, gutter_y));
    harness.settle();
    assert_eq!(
        handle_rect(&harness),
        Some(rect),
        "handle persists on hover"
    );
    let name = tr("richtext-block-handle");
    harness.click(Role::Button, name);
    harness.settle();
    let up = tr("richtext-block-move-up");
    assert!(
        harness.find(Role::MenuItem, up).is_some(),
        "clicking the handle opens the block menu"
    );
    esc(&mut harness);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn alt_arrows_move_current_block_and_stop_at_edges() {
    let (mut harness, root) = open_document("phase20-m3-keys", "One\n\nTwo\n\nThree\n");
    unlock(&mut harness);
    click_text(&mut harness, "Two");
    let two_id = harness
        .app
        .rich_editor
        .editor
        .as_ref()
        .expect("editor")
        .doc_selection()
        .caret
        .block;
    let alt_up = Shortcut::parse("alt-up").expect("alt-up");
    let alt_down = Shortcut::parse("alt-down").expect("alt-down");

    harness.shortcut(alt_up);
    harness.settle();
    assert_eq!(harness.app.text.text(), "Two\n\nOne\n\nThree\n");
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
        two_id,
        "caret follows moved block"
    );

    // 已到首块：再按上移无变化（不触发光标移动）。
    harness.shortcut(alt_up);
    harness.settle();
    assert_eq!(harness.app.text.text(), "Two\n\nOne\n\nThree\n");

    harness.shortcut(alt_down);
    harness.settle();
    assert_eq!(harness.app.text.text(), "One\n\nTwo\n\nThree\n");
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
        two_id
    );

    // 一步撤销撤销最近一次移动。
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "Two\n\nOne\n\nThree\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn handle_targets_whole_top_level_blocks_including_lists() {
    let (mut harness, root) = open_document("phase20-m3-list", "Top\n\n- item one\n- item two\n");
    unlock(&mut harness);
    click_text(&mut harness, "item two");
    // 单一手柄对应整个顶层列表块，不针对嵌套列表项。
    let name = tr("richtext-block-handle");
    let handles = harness
        .all(Role::Button)
        .into_iter()
        .filter(|element| element.name() == Some(name))
        .count();
    assert_eq!(handles, 1, "one top-level handle for nested list");
    harness.shortcut(Shortcut::parse("alt-up").expect("alt-up"));
    harness.settle();
    assert!(
        harness
            .app
            .text
            .text()
            .starts_with("- item one\n- item two\n"),
        "whole list block moved above Top: {:?}",
        harness.app.text.text()
    );
    let _ = std::fs::remove_dir_all(&root);
}

fn open_narrow(tag: &str, markdown: &str, width: u32) -> (Harness<App>, PathBuf) {
    let root =
        std::env::temp_dir().join(format!("aimio-markdown-doc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("doc.md");
    std::fs::write(&path, markdown).unwrap();
    let mut harness = Harness::with(
        Setup::new().size(width, 640),
        crate::boot::offscreen("preview", Some(path), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config_file = None;
    harness.ctx.set_keymap(crate::default_keymap());
    let deadline = Instant::now() + Duration::from_secs(15);
    while !harness.app.units_ready {
        assert!(Instant::now() < deadline, "document parse timeout");
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    harness.settle();
    (harness, root)
}

#[test]
fn narrow_window_keeps_handle_inside_window_without_covering_content() {
    let (mut harness, root) = open_narrow("phase20-m3-narrow", "Body text\n", 380);
    // 极窄窗顶栏不显示锁按钮：直接置解锁态进入编辑页。
    harness.app.page_locked = false;
    harness.settle();
    assert!(harness.app.is_editing_page());
    click_text(&mut harness, "Body");
    let rect = handle_rect(&harness).expect("handle visible in narrow window");
    let canvas = editor_rect(&harness);
    assert!(rect.x >= 0.0, "handle clamped inside window: {rect:?}");
    assert!(rect.x + rect.w <= 380.5, "handle inside window right edge");
    assert!(
        rect.x + rect.w <= canvas.x + 0.5,
        "narrow handle must not cover content: {rect:?} vs {canvas:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}
