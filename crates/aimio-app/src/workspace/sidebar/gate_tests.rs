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
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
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
    harness.app.workspace_detail = Some(root.clone());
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
fn collapsed_library_or_hidden_sidebar_does_not_load_tree_dirs() {
    let (root, mut harness) = open_gallery_list("tree-lazy");
    let sub = root.join("sub");
    harness.app.dir_cache.remove(&sub);
    harness.app.sidebar_loaded.clear();
    harness.app.expanded.clear();
    harness.app.expanded.insert(sub.clone());

    // 资料库列表展开（无详情侧栏）：只列工作区名，不加载/不读侧栏树目录数据。
    harness.app.workspace_detail = None;
    harness.app.library_expanded = true;
    harness.app.sidebar_open = true;
    harness.settle();
    assert!(
        !harness.app.sidebar_loaded.contains(&sub),
        "library list without tree must not load tree dirs"
    );
    assert!(
        !harness.app.dir_cache.contains_key(&sub),
        "library list without tree must not read dir listings"
    );

    // 详情侧栏但侧栏收起（不可见）：不加载侧栏树数据。
    harness.app.workspace_detail = Some(root.clone());
    harness.app.sidebar_open = false;
    harness.settle();
    assert!(
        !harness.app.sidebar_loaded.contains(&root),
        "hidden sidebar must not load tree dirs"
    );
    assert!(
        !harness.app.sidebar_loaded.contains(&sub),
        "hidden sidebar must not load tree dirs"
    );

    // 详情侧栏可见：按需加载根层与展开的目录。
    harness.app.sidebar_open = true;
    harness.settle();
    assert!(
        harness.app.sidebar_loaded.contains(&root),
        "visible detail sidebar loads the workspace root on demand"
    );
    assert!(
        harness.app.sidebar_loaded.contains(&sub),
        "visible expanded tree loads the directory on demand"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn sidebar_expanding_folder_reads_only_that_layer() {
    let root = temp_root("tree-layer");
    std::fs::create_dir_all(root.join("sub/deep")).expect("mkdir");
    std::fs::write(root.join("sub/one.md"), "# One\n").expect("write");
    std::fs::write(root.join("sub/deep/two.md"), "# Two\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1200, 800)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();
    harness.app.workspace_detail = Some(root.clone());
    harness.app.sidebar_open = true;
    harness.app.dir_cache.clear();
    harness.app.dir_cache_used.clear();
    harness.app.sidebar_loaded.clear();
    harness.app.scanned.clear();
    harness.app.expanded.clear();
    harness.frame();
    harness.settle();

    // 展开根：只加载根层；子目录 sub 是 unloaded 占位，不读 sub/deep。
    assert!(harness.app.sidebar_loaded.contains(&root));
    assert!(harness.app.dir_cache.contains_key(&root));
    assert!(!harness.app.dir_cache.contains_key(&root.join("sub")));
    let root_outcome = &harness
        .app
        .scanned
        .iter()
        .find(|(dir, _)| dir == &root)
        .expect("root scanned placeholders")
        .1;
    let sub_entry = root_outcome
        .entries
        .iter()
        .find(|entry| entry.name == "sub")
        .expect("sub placeholder row");
    assert!(sub_entry.unloaded && sub_entry.children.is_empty());

    // 展开 sub：只映射 sub 一层，孙层 deep 仍是 unloaded 占位，不读孙层节点。
    harness.app.expanded.insert(root.join("sub"));
    harness.settle();
    assert!(harness.app.sidebar_loaded.contains(&root.join("sub")));
    assert!(harness.app.dir_cache.contains_key(&root.join("sub")));
    assert!(!harness.app.dir_cache.contains_key(&root.join("sub/deep")));
    assert!(!harness.app.sidebar_loaded.contains(&root.join("sub/deep")));
    assert_eq!(harness.app.dir_cache.len(), 2);
    let root_outcome = &harness
        .app
        .scanned
        .iter()
        .find(|(dir, _)| dir == &root)
        .expect("root scanned placeholders")
        .1;
    let sub_entry = root_outcome
        .entries
        .iter()
        .find(|entry| entry.name == "sub")
        .expect("sub loaded row");
    assert!(!sub_entry.unloaded);
    let deep_entry = sub_entry
        .children
        .iter()
        .find(|entry| entry.name == "deep")
        .expect("deep placeholder row");
    assert!(deep_entry.unloaded && deep_entry.children.is_empty());
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn sidebar_expansion_loads_a_directory_once() {
    let (root, mut harness) = open_gallery_list("expand-once");
    let sub = root.join("sub");
    harness.app.workspace_detail = Some(root.clone());
    harness.settle();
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
