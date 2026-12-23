//! 右栏→侧栏联动分档(Q-186 / ADR-0018)的 Harness 行为测试:资料库分组收起时,
//! 右栏导航与打开文档不联动侧栏;展开档由 `gallery::list_tests` 等既有测试覆盖。

use std::path::PathBuf;

use aimio_config::GalleryView;
use cpui_test::{Harness, Role, Setup};

fn temp_root(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-gate-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

fn open_gallery_list(tag: &str) -> (PathBuf, Harness<crate::app::App>) {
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
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();
    (root, harness)
}

#[test]
fn right_pane_navigation_leaves_sidebar_alone_while_group_is_collapsed() {
    let (root, mut harness) = open_gallery_list("nav");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let sub = root.join("sub");

    // 展开档基线(offscreen 经 add_workspace 即展开态):下钻联动树(既有语义)。
    harness.click(Role::ListItem, "sub");
    harness.settle();
    assert!(
        harness.app.expanded.contains(&sub),
        "expanded group keeps the navigation sync"
    );

    // 收起档:清空侧栏状态后,右栏导航不得再碰侧栏。
    harness.app.library_expanded = false;
    harness.app.expanded.clear();
    harness.app.sidebar_selected = None;
    harness.settle();
    // 面包屑回退到根(gallery::breadcrumb → sync_tree)。
    harness.click(Role::Label, &root_name);
    harness.settle();
    assert!(
        harness.app.expanded.is_empty(),
        "collapsed group: breadcrumb must not expand the tree"
    );
    assert!(
        harness.app.sidebar_selected.is_none(),
        "collapsed group: breadcrumb must not set the selection"
    );

    // 打开文档(open_document → switch_to)同样分档。
    harness.click(Role::ListItem, "a");
    harness.settle();
    assert!(
        harness.app.sidebar_selected.is_none(),
        "collapsed group: opening a document must not select it in the tree"
    );
    assert!(
        harness.app.expanded.is_empty(),
        "collapsed group: opening a document must not expand the tree"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn expanding_the_group_restores_the_navigation_sync() {
    let (root, mut harness) = open_gallery_list("restore");
    let sub = root.join("sub");

    // 收起档下导航不联动;重新展开分组后,右栏导航恢复同步(定位展开分组即此态)。
    harness.app.library_expanded = false;
    harness.app.expanded.clear();
    harness.app.sidebar_selected = None;
    harness.settle();
    harness.click(Role::Label, &root.file_name().unwrap().to_string_lossy());
    harness.settle();
    assert!(
        harness.app.expanded.is_empty(),
        "still gated while collapsed"
    );

    harness.app.library_expanded = true;
    harness.settle();
    harness.click(Role::ListItem, "sub");
    harness.settle();
    assert!(
        harness.app.expanded.contains(&sub),
        "re-expanding the group restores the sync"
    );
    assert_eq!(
        harness.app.sidebar_selected.as_deref(),
        Some(sub.as_path()),
        "current directory is selected again once the group is expanded"
    );
    std::fs::remove_dir_all(&root).ok();
}
