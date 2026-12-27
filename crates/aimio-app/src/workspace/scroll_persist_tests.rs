//! 阅读滚动位置回归：打开新文档从顶部开始；收起侧栏不丢滚动位置。

use std::time::Duration;

use cpui_test::{Harness, Role, Setup};

fn long_text(prefix: &str) -> String {
    let mut text = String::new();
    for index in 0..120 {
        text.push_str(&format!("{prefix} 段 {index}。\n\n"));
    }
    text
}

fn wait_doc(harness: &mut Harness<impl cpui::App>, first_line: &str) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while harness.find(Role::Label, first_line).is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "文档未在 5 秒内落地: {first_line}"
        );
        harness.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn scroll_down(harness: &mut Harness<impl cpui::App>, prefix: &str) {
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    harness.ctx.input.scroll_notches = true;
    for _ in 0..20 {
        harness.scroll_at((700., 400.), 0., 400.);
        harness.advance(Duration::from_millis(16));
        if harness
            .find(Role::Label, &format!("{prefix} 段 45。"))
            .is_some()
        {
            break;
        }
        assert!(std::time::Instant::now() < deadline, "滚动未推进");
    }
    harness.settle();
}

#[test]
fn opening_another_document_starts_at_top() {
    let root = std::env::temp_dir().join(format!("aimio-open-scroll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let a = root.join("a.md");
    let b = root.join("b.md");
    std::fs::write(&a, long_text("甲")).unwrap();
    std::fs::write(&b, long_text("乙")).unwrap();

    let mut harness = Harness::with(
        Setup::new().size(1000, 700).motion(true),
        crate::boot::offscreen("preview", Some(a), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    wait_doc(&mut harness, "甲 段 0。");
    scroll_down(&mut harness, "甲");
    assert!(
        harness.app.viewport.offset > 300.,
        "test setup: first document must be scrolled, got {}",
        harness.app.viewport.offset
    );

    harness.app.open_document(b);
    wait_doc(&mut harness, "乙 段 0。");
    harness.settle();
    assert!(
        harness.app.viewport.offset.abs() < 1.0,
        "a newly opened document must start at the top, got {}",
        harness.app.viewport.offset
    );

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn collapsing_sidebar_keeps_reading_scroll() {
    let root = std::env::temp_dir().join(format!("aimio-sidebar-scroll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let doc = root.join("long.md");
    std::fs::write(&doc, long_text("段落")).unwrap();

    let mut harness = Harness::with(
        Setup::new().size(1000, 700).motion(true),
        crate::boot::offscreen("preview", Some(doc), None, false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    wait_doc(&mut harness, "段落 段 0。");
    assert!(harness.app.sidebar_visible(1000.));
    scroll_down(&mut harness, "段落");
    let before = harness.app.viewport.offset;
    assert!(before > 300., "test setup: must scroll first, got {before}");

    // 拉窄窗口触发侧栏自动收起，等收合动画走完。
    harness.resize(700, 700);
    assert!(!harness.app.sidebar_visible(700.));
    for _ in 0..80 {
        harness.advance(Duration::from_millis(16));
    }
    harness.settle();
    let after = harness.app.viewport.offset;
    assert!(
        after > 300.,
        "sidebar auto-collapse must keep the reading position, got {after} (was {before})"
    );

    let _ = std::fs::remove_dir_all(&root);
}
