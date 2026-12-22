//! 菜单「定位到侧栏」(Q-188 / ADR-0018)的 Harness 行为测试:宫格卡片菜单触发
//! 定位 → 侧栏面板自动打开、资料库分组展开、祖先链展开并选中;侧栏行自己的
//! 菜单不显示定位项;右栏不跳转。

use std::path::PathBuf;

use aimio_i18n::t;
use cpui_test::{Harness, Role, Setup};

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-reveal-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

fn open_gallery(tag: &str) -> (PathBuf, Harness<crate::app::App>) {
    let root = temp_root(tag);
    std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
    std::fs::create_dir_all(root.join("sub")).expect("mkdir");
    std::fs::write(root.join("sub/one.md"), "# One\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1200, 800)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    (root, harness)
}

#[test]
fn revealing_a_card_from_the_gallery_opens_and_selects_it_in_the_sidebar() {
    let (root, mut harness) = open_gallery("reveal");
    let sub = root.join("sub");
    // 模拟「用户没展开侧栏」:面板关着、分组收起、树无展开项。
    harness.app.sidebar_open = false;
    harness.app.library_expanded = false;
    harness.app.expanded.clear();
    harness.app.sidebar_selected = None;
    harness.settle();

    // 宫格卡片右键 → 「在侧栏中显示」。
    harness.secondary_click(Role::Button, "sub");
    harness.settle();
    harness.click(Role::MenuItem, t!("workspace-reveal-sidebar"));
    harness.settle();

    assert!(
        harness.app.sidebar_open,
        "reveal must open the sidebar panel"
    );
    assert!(
        harness.app.library_expanded,
        "reveal must expand the library group"
    );
    assert!(
        harness.app.expanded.contains(&sub) && harness.app.expanded.contains(&root),
        "reveal must expand the ancestor chain"
    );
    assert_eq!(
        harness.app.sidebar_selected.as_deref(),
        Some(sub.as_path()),
        "reveal must select the target"
    );
    // 右栏不跳转:栈保持启动时的 [root],仍在资料库内容层。
    assert_eq!(
        harness.app.gallery_stack.last().cloned(),
        Some(root.clone()),
        "reveal must not navigate the right pane"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn reveal_focuses_with_an_accordion_fold() {
    let (root, mut harness) = open_gallery("accordion");
    let sub = root.join("sub");
    // 用户已展开 sub 与分组;定位工作区根 = 手风琴聚焦:收起本工作区其他展开项
    // (所有者 2026-12-22 修订——否则反复定位会让侧栏越摊越开)。
    harness.app.library_expanded = true;
    harness.app.expanded.insert(sub.clone());
    harness.settle();
    harness.app.sidebar_reveal = Some(root.clone());
    harness.settle();
    assert!(
        !harness.app.expanded.contains(&sub),
        "reveal folds other expanded entries of the same workspace"
    );
    assert!(
        harness.app.expanded.contains(&root),
        "the target chain stays expanded"
    );
    assert_eq!(
        harness.app.sidebar_selected.as_deref(),
        Some(root.as_path()),
        "reveal selects the requested target"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn sidebar_row_menu_has_no_reveal_in_sidebar_item() {
    let (root, mut harness) = open_gallery("sidebar-menu");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    // 分组展开让树行可见,右键目录行。
    harness.app.library_expanded = true;
    harness.settle();
    harness.secondary_click(Role::TreeItem, &root_name);
    harness.settle();
    assert!(
        harness
            .find(Role::MenuItem, t!("workspace-reveal-sidebar"))
            .is_none(),
        "the sidebar row's own menu must not offer reveal-in-sidebar"
    );
    // 收起菜单,避免影响其他用例(菜单同一时刻只开一个,本用例结束即弃)。
    harness.press_at((5., 5.));
    harness.settle();
    std::fs::remove_dir_all(&root).ok();
}
