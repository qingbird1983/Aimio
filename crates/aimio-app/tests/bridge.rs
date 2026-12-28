//! GUI-bridge 消费端到端（审计 39 Should 7）：投递后的动作必须真正改变 App 状态。
//!
//! 此前消费端只有白名单/投递路由的局部单测，「投递后动作真正生效」零覆盖——
//! 删掉 `apply_pending_bridge` 的调用这些用例必须红灯。弹层挂起闸（Should 6）同锁。

mod common;

use common::{open, with_doc};

#[test]
fn bridge_toggle_sidebar_flips_the_sidebar() {
    let mut harness = open("empty", None, None, false, (1200, 800));
    let before = harness.app.sidebar_open();
    harness.app.push_bridge("toggle-sidebar");
    harness.frame();
    assert_eq!(
        harness.app.sidebar_open(),
        !before,
        "one frame must apply the toggle"
    );
    harness.app.push_bridge("toggle-sidebar");
    harness.frame();
    assert_eq!(harness.app.sidebar_open(), before, "second toggle restores");
}

#[test]
fn bridge_quick_open_opens_and_closes_the_overlay() {
    let mut harness = open("empty", None, None, false, (1200, 800));
    harness.app.push_bridge("quick-open");
    harness.frame();
    assert!(
        harness.app.quick_open_open(),
        "quick-open must open the overlay"
    );
    harness.app.push_bridge("quick-open");
    harness.frame();
    assert!(
        !harness.app.quick_open_open(),
        "quick-open again must close it"
    );
}

#[test]
fn bridge_layout_actions_switch_the_layout() {
    let (fixture, doc) = with_doc("bridge-layout", "# Heading\n\nbody text\n");
    let mut harness = open("document", Some(doc), None, false, (1200, 800));
    harness.app.push_bridge("layout-source");
    harness.frame();
    assert_eq!(harness.app.layout(), "source");
    harness.app.push_bridge("layout-split");
    harness.frame();
    assert_eq!(harness.app.layout(), "split");
    harness.app.push_bridge("layout-preview");
    harness.frame();
    assert_eq!(harness.app.layout(), "preview");
    drop(fixture);
}

/// 白名单外的 id（如写盘动作 `save`）在消费端必须静默丢弃、不产生任何状态变化。
#[test]
fn bridge_unknown_action_is_dropped_without_effects() {
    let mut harness = open("empty", None, None, false, (1200, 800));
    let (sidebar, layout) = (harness.app.sidebar_open(), harness.app.layout());
    harness.app.push_bridge("save");
    harness.frame();
    assert_eq!(harness.app.sidebar_open(), sidebar);
    assert_eq!(harness.app.layout(), layout);
}

/// 审计 39 Should 6：quick-open 弹层打开时其余动作挂起，关闭后下一帧才生效——
/// 远程触发不得比本地键盘权力更大（本地键在弹层期间全部阻断）。
#[test]
fn bridge_defers_other_actions_while_quick_open_is_up() {
    let mut harness = open("empty", None, None, false, (1200, 800));
    let sidebar = harness.app.sidebar_open();
    harness.app.push_bridge("quick-open");
    harness.frame();
    assert!(harness.app.quick_open_open());

    harness.app.push_bridge("toggle-sidebar");
    harness.frame();
    assert!(harness.app.quick_open_open(), "overlay stays up");
    assert_eq!(
        harness.app.sidebar_open(),
        sidebar,
        "the action must be deferred while the overlay is open"
    );

    harness.app.push_bridge("quick-open");
    harness.frame();
    assert!(
        !harness.app.quick_open_open(),
        "second quick-open closes it"
    );
    assert_eq!(
        harness.app.sidebar_open(),
        !sidebar,
        "the deferred action lands on the frame after the overlay closes"
    );
}

/// 审计 40·10：块拖拽期间 bridge 动作整队挂起（与本地键同闸），拖拽结束后下一帧落地。
#[test]
fn bridge_defers_all_actions_while_block_drag_is_engaged() {
    let (fixture, doc) = with_doc("bridge-drag", "# A\n\ntext\n");
    let mut harness = open("document", Some(doc), None, false, (1200, 800));
    let sidebar = harness.app.sidebar_open();
    harness.app.engage_block_drag();
    harness.app.push_bridge("toggle-sidebar");
    harness.frame();
    assert_eq!(
        harness.app.sidebar_open(),
        sidebar,
        "the action must be deferred while a block drag is engaged"
    );
    harness.app.release_block_drag();
    harness.frame();
    assert_eq!(
        harness.app.sidebar_open(),
        !sidebar,
        "the deferred action lands on the frame after the drag ends"
    );
    drop(fixture);
}
