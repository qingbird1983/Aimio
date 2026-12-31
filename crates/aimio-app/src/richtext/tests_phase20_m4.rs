//! Phase-20 M4 Harness 回归：顶层块拖拽排序（阈值/落点指示线/一步撤销/取消无变更/
//! 边缘自动滚动/暗色主题/原位无操作）。

use aimio_i18n::tr;
use cpui::{Key, Shortcut};
use cpui_test::{Harness, Role};

use super::{open_document, paragraph_screen_point, unlock};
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

fn indicator_rect(harness: &Harness<App>) -> Option<cpui::Rect> {
    let label = tr("richtext-block-drop-target");
    harness
        .find(Role::Image, label)
        .map(|element| element.rect())
}

fn handle_center(harness: &Harness<App>) -> (f32, f32) {
    let rect = handle_rect(harness).expect("block handle visible");
    (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5)
}

fn esc(harness: &mut Harness<App>) {
    harness.key(Key::Escape);
    harness.settle();
}

#[test]
fn drag_reorders_with_indicator_threshold_and_single_undo() {
    let (mut harness, root) = open_document("phase20-m4-drag", "One\n\nTwo\n\nThree\n");
    unlock(&mut harness);
    click_text(&mut harness, "One");
    let center = handle_center(&harness);
    harness.press_at(center);
    let drag = harness
        .app
        .rich_editor
        .block_handle
        .drag
        .as_ref()
        .expect("press starts drag candidate");
    assert!(!drag.active, "not dragging before threshold");

    // 阈值内移动不进入拖动。
    harness.move_to((center.0, center.1 + 2.0));
    harness.frame();
    assert!(
        !harness
            .app
            .rich_editor
            .block_handle
            .drag
            .as_ref()
            .expect("candidate still held")
            .active
    );

    // 超过阈值并移到第三块下方：指示线显示在正文列宽、块底下方。
    let (tx, ty) = paragraph_screen_point(&harness, "Three");
    let target = (tx, ty + 19.0);
    harness.move_to(target);
    harness.frame();
    assert!(
        harness
            .app
            .rich_editor
            .block_handle
            .drag
            .as_ref()
            .expect("drag state")
            .active
    );
    let line = indicator_rect(&harness).expect("drop indicator visible");
    assert!(
        (line.w - harness.app.rich_editor.col_w).abs() < 1.0,
        "indicator spans content column: {line:?}"
    );
    assert!(
        (line.h - 2.0).abs() < 0.5,
        "indicator is 2px high: {line:?}"
    );
    assert!(
        line.y > ty + 10.0,
        "indicator sits below third block: {line:?}"
    );

    // 拖回源块原位：无指示线、无操作。
    let (ox, oy) = paragraph_screen_point(&harness, "One");
    harness.move_to((ox, oy));
    harness.frame();
    assert!(
        indicator_rect(&harness).is_none(),
        "original slot hides the drop indicator"
    );
    harness.release_at((ox, oy));
    harness.settle();
    assert_eq!(harness.app.text.text(), "One\n\nTwo\n\nThree\n");
    assert!(
        !harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .history
            .can_undo(),
        "dropping at original position adds no undo step"
    );

    // 真正拖到末尾：一步撤销。
    click_text(&mut harness, "One");
    let center = handle_center(&harness);
    harness.press_at(center);
    harness.move_to(target);
    harness.frame();
    assert!(indicator_rect(&harness).is_some());
    harness.release_at(target);
    harness.settle();
    assert!(harness.app.rich_editor.block_handle.drag.is_none());
    assert_eq!(harness.app.text.text(), "Two\n\nThree\n\nOne\n");
    assert!(
        harness
            .find(Role::MenuItem, tr("richtext-block-move-up"))
            .is_none(),
        "drag release does not open the block menu"
    );
    harness.shortcut(Shortcut::command('z'));
    harness.settle();
    assert_eq!(harness.app.text.text(), "One\n\nTwo\n\nThree\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sub_threshold_press_is_click_and_escape_or_secondary_cancels_drag() {
    let (mut harness, root) = open_document("phase20-m4-cancel", "Alpha\n\nBeta\n");
    unlock(&mut harness);
    click_text(&mut harness, "Beta");
    let center = handle_center(&harness);

    // 小幅移动（未过阈值）后松开仍算点击手柄 → 菜单弹出。
    harness.press_at(center);
    harness.move_to((center.0, center.1 + 2.0));
    harness.release_at((center.0, center.1 + 2.0));
    harness.settle();
    let up = tr("richtext-block-move-up");
    assert!(
        harness.find(Role::MenuItem, up).is_some(),
        "sub-threshold press opens the block menu on release"
    );
    esc(&mut harness);

    let (ax, ay) = paragraph_screen_point(&harness, "Alpha");
    let target = (ax, ay + 20.0);

    // Esc 取消：无文档变更、无撤销步、不弹菜单。
    click_text(&mut harness, "Beta");
    let center = handle_center(&harness);
    harness.press_at(center);
    harness.move_to(target);
    harness.frame();
    assert!(
        harness
            .app
            .rich_editor
            .block_handle
            .drag
            .as_ref()
            .is_some_and(|drag| drag.active)
    );
    harness.key(Key::Escape);
    harness.settle();
    assert!(harness.app.rich_editor.block_handle.drag.is_none());
    assert_eq!(harness.app.text.text(), "Alpha\n\nBeta\n");
    assert!(
        !harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .unwrap()
            .history
            .can_undo(),
        "cancel adds no undo step"
    );
    harness.release_at(target);
    harness.settle();

    // 右键取消：无文档变更、不弹右键菜单（拖拽中右键由拖拽层接管）。
    click_text(&mut harness, "Beta");
    let center = handle_center(&harness);
    harness.press_at(center);
    harness.move_to(target);
    harness.frame();
    assert!(
        harness
            .app
            .rich_editor
            .block_handle
            .drag
            .as_ref()
            .is_some_and(|drag| drag.active)
    );
    harness.secondary_click_at(target);
    harness.settle();
    assert!(harness.app.rich_editor.block_handle.drag.is_none());
    assert_eq!(harness.app.text.text(), "Alpha\n\nBeta\n");
    assert!(
        harness.app.rich_editor.menu_clipboard.is_none(),
        "secondary cancel suppresses the context menu"
    );
    assert!(harness.find(Role::MenuItem, tr("menu-undo")).is_none());
    harness.release_at(target);
    harness.settle();
    assert_eq!(harness.app.text.text(), "Alpha\n\nBeta\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn drag_edge_auto_scrolls_and_indicator_renders_in_dark_theme() {
    let markdown = (0..60)
        .map(|index| format!("Para {index:02}"))
        .collect::<Vec<_>>()
        .join("\n\n")
        + "\n";
    let (mut harness, root) = open_document("phase20-m4-scroll", &markdown);
    unlock(&mut harness);
    click_text(&mut harness, "Para 00");
    let center = handle_center(&harness);
    let edge = (center.0, 812.0);
    harness.press_at(center);
    harness.move_to(edge);
    harness.frame();
    assert!(
        harness
            .app
            .rich_editor
            .block_handle
            .drag
            .as_ref()
            .is_some_and(|drag| drag.active)
    );
    let before = harness.app.viewport.offset;
    for _ in 0..10 {
        harness.frame();
    }
    let after = harness.app.viewport.offset;
    assert!(
        after > before + 10.0,
        "bottom edge auto-scroll advances viewport: {before} -> {after}"
    );
    assert!(
        indicator_rect(&harness).is_some(),
        "indicator stays visible while auto-scrolling"
    );
    harness.key(Key::Escape);
    harness.settle();
    harness.release_at(edge);
    harness.settle();
    assert!(harness.app.rich_editor.block_handle.drag.is_none());

    // 暗色主题：指示线同样绘制（accent 走 theme token，不写死浅色）。
    harness.ctx.set_theme(crate::theme(true));
    harness.settle();
    let (vx, vy) = (600.0, 320.0);
    harness.move_to((vx, vy));
    harness.settle();
    let rect = handle_rect(&harness).expect("handle visible after hover in dark theme");
    let center = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
    harness.press_at(center);
    harness.move_to((vx, vy + 160.0));
    harness.frame();
    assert!(
        indicator_rect(&harness).is_some(),
        "drop indicator renders in dark theme"
    );
    harness.key(Key::Escape);
    harness.settle();
    harness.release_at((vx, vy + 160.0));
    harness.settle();
    assert!(harness.app.rich_editor.block_handle.drag.is_none());
    let _ = std::fs::remove_dir_all(&root);
}
