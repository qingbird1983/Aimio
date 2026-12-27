//! 窗口壳交互回归：侧栏顶部顶栏区域（拖动 / 双击最大化）。

use std::fs;
use std::time::Duration;

use cpui_test::{Harness, Setup};

mod common;

#[test]
fn sidebar_header_drags_and_double_clicks_the_window() {
    let root = std::env::temp_dir().join(format!("aimio-window-chrome-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let doc = root.join("doc.md");
    fs::write(&doc, "# 标题\n\n正文。\n").unwrap();
    let mut harness = Harness::with(
        Setup::new().size(1000, 700),
        aimio_app::offscreen("preview", Some(doc), None, false),
    );
    common::wait_idle(&mut harness, common::WAIT_MS);

    // 侧栏宽 280，左上动作按钮占约 80px；x=220 落在侧栏顶栏空白区。
    let at = (220., 24.);
    harness.press_at(at);
    let moved = harness.move_to((at.0 + 8., at.1));
    assert!(
        moved.drag_window,
        "dragging the sidebar header region must move the window"
    );
    harness.release();

    // 超过双击判定窗口，再独立测双击（避免前一次按压/释放被计成第一击）。
    harness.advance(Duration::from_secs(1));
    harness.click_at(at);
    harness.advance(Duration::from_millis(200));
    let second = harness.click_at(at);
    assert!(
        second.title_bar_double_click,
        "double click on the sidebar header must maximize/restore"
    );

    let _ = fs::remove_dir_all(&root);
}
