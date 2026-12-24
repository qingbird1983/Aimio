//! 侧栏与右栏联动（Phase-21 修订）：侧栏操作仍联动宫格/文档；宫格/列表页内操作
//! 不再联动侧栏（不展开/不高亮/不刷新侧栏树）。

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
fn right_pane_navigation_never_syncs_sidebar_even_when_group_is_expanded() {
    let (root, mut harness) = open_gallery_list("nav");
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    let sub = root.join("sub");

    // 侧栏初始展开态：宫格/列表内下钻不联动侧栏。
    harness.app.library_expanded = true;
    harness.app.expanded.clear();
    harness.app.sidebar_selected = None;
    harness.settle();
    harness.click(Role::ListItem, "sub");
    harness.settle();
    assert_eq!(harness.app.gallery_stack.last(), Some(&sub));
    assert!(
        harness.app.expanded.is_empty(),
        "gallery/list navigation must leave the sidebar tree alone"
    );
    assert!(harness.app.sidebar_selected.is_none());

    // 面包屑回退同样不碰侧栏。
    harness.click(Role::Link, &root_name);
    harness.settle();
    assert!(harness.app.expanded.is_empty());
    assert!(harness.app.sidebar_selected.is_none());

    // 打开文档也不联动侧栏（不展开/不高亮）。
    harness.click(Role::ListItem, "a");
    harness.settle();
    assert!(harness.app.sidebar_selected.is_none());
    assert!(harness.app.expanded.is_empty());
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn sidebar_operations_still_link_to_gallery_and_document() {
    let (root, mut harness) = open_gallery_list("sidebar-link");
    let sub = root.join("sub");
    harness.app.library_expanded = true;
    harness.settle();

    // 侧栏点目录：进入该目录宫格，并选中/展开侧栏行。
    harness.click(Role::TreeItem, "sub");
    harness.settle();
    assert_eq!(harness.app.gallery_stack.last(), Some(&sub));
    assert!(harness.app.expanded.contains(&sub));
    assert_eq!(harness.app.sidebar_selected.as_deref(), Some(sub.as_path()));

    // 侧栏点文档：打开文档并高亮该文件（保持侧栏联动）。
    harness.click(Role::TreeItem, "one.md");
    harness.settle();
    assert_eq!(
        harness.app.document_path.as_deref(),
        Some(root.join("sub/one.md").as_path())
    );
    assert_eq!(
        harness.app.sidebar_selected.as_deref(),
        Some(root.join("sub/one.md").as_path())
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn sidebar_expansion_loads_a_directory_once() {
    let (root, mut harness) = open_gallery_list("expand-once");
    let sub = root.join("sub");
    harness.app.library_expanded = true;
    harness.app.sidebar_loaded.clear();
    harness.app.dir_cache.remove(&sub);
    harness.settle();
    // 侧栏展开子目录：只加载一次（再次 settle 不重复推进代次/重读）。
    harness.click(Role::TreeItem, "sub");
    harness.settle();
    assert!(harness.app.sidebar_loaded.contains(&sub));
    let epoch = harness.app.scan_epoch;
    harness.settle();
    assert_eq!(
        harness.app.scan_epoch, epoch,
        "expanded dir stays loaded once"
    );
    std::fs::remove_dir_all(&root).ok();
}
