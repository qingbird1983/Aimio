//! 列表视图缩略图释放（Phase-16）：切到列表清空缩略图缓存并停止预取，切回宫格重建。

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aimio_config::GalleryView;
use cpui_test::{Harness, Setup};

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-list-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

fn wait_cached(harness: &mut Harness<crate::app::App>, what: &str) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while harness.app.gallery_thumbs.borrow().cached_docs() == 0 {
        assert!(Instant::now() < deadline, "{what}");
        harness.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.settle();
}

#[test]
fn switching_to_list_clears_thumbnail_cache_and_stops_prefetch() {
    let root = temp_root("thumbs");
    std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
    std::fs::write(root.join("b.md"), "# B\n\nbody\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1100, 760)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    wait_cached(
        &mut harness,
        "gallery prefetch must fill the thumbnail cache",
    );

    // 切到列表：清空缩略图缓存并取消在途预取。
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();
    assert_eq!(
        harness.app.gallery_thumbs.borrow().cached_docs(),
        0,
        "list view must drop the thumbnail cache"
    );
    for _ in 0..20 {
        harness.advance(Duration::from_millis(20));
    }
    assert_eq!(
        harness.app.gallery_thumbs.borrow().cached_docs(),
        0,
        "list view must not restart thumbnail prefetch"
    );

    // 切回宫格：按需重建。
    harness.app.config.gallery.view = GalleryView::Grid;
    harness.settle();
    wait_cached(&mut harness, "returning to grid must rebuild thumbnails");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn clicking_the_current_gallery_folder_in_sidebar_only_toggles_the_tree() {
    let root = temp_root("sidebar-toggle");
    std::fs::create_dir_all(root.join("sub")).expect("mkdir");
    std::fs::write(root.join("sub/one.md"), "# One\n").expect("write");
    std::fs::write(root.join("a.md"), "# A\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1100, 760)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    // 宫格点进 sub：宫格页操作不联动侧栏（不自动展开 sub）。
    harness.click(cpui_test::Role::Button, "sub");
    harness.settle();
    let sub = root.join("sub");
    assert_eq!(harness.app.gallery_stack.last().cloned(), Some(sub.clone()));
    assert!(
        !harness.app.expanded.contains(&sub),
        "gallery navigation must not expand the sidebar"
    );
    // 侧栏点当前目录行：只展开树（一次，不加载/不重开右栏、不重置滚动、不转场）。
    harness.app.gallery_scroll_reset = false;
    harness.app.gallery_scroll = 42.;
    harness.click(cpui_test::Role::TreeItem, "sub");
    harness.settle();
    assert!(harness.app.expanded.contains(&sub), "tree expands once");
    assert_eq!(
        harness.app.gallery_stack.last().cloned(),
        Some(sub.clone()),
        "right pane stays on the same folder"
    );
    assert!(
        !harness.app.gallery_scroll_reset,
        "re-clicking the current folder must not reset right-pane scroll"
    );
    assert!(
        harness.app.transition.running.is_none(),
        "toggling the tree must not start a transition"
    );
    // 再点收起：仍不动右栏。
    harness.click(cpui_test::Role::TreeItem, "sub");
    harness.settle();
    assert!(!harness.app.expanded.contains(&sub), "tree folds");
    assert_eq!(harness.app.gallery_stack.last().cloned(), Some(sub));
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn gallery_render_configures_and_keeps_the_shared_remote_session() {
    let root = temp_root("remote-session");
    std::fs::write(root.join("a.md"), "# A\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1000, 720)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    assert_eq!(
        harness.app.remote_images.configured_cache_root(),
        aimio_config::cache_dir().as_deref(),
        "grid thumbnails share and configure App.remote_images"
    );
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();
    assert_eq!(
        harness.app.remote_images.configured_cache_root(),
        aimio_config::cache_dir().as_deref(),
        "switching to list must not lose the shared remote session"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn list_view_maps_cached_directory_tree_without_summaries_or_thumbnails() {
    let root = temp_root("cache-map");
    std::fs::create_dir_all(root.join("sub/deep")).expect("mkdir");
    std::fs::create_dir_all(root.join("empty")).expect("mkdir");
    std::fs::write(root.join("a.md"), "# A\n").expect("write");
    std::fs::write(root.join("sub/inner.md"), "# Inner\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1100, 760)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();
    // 模拟直接进入列表：清空工作集，列表只从当前层目录缓存重建。
    harness.app.dir_cache.clear();
    harness.app.dir_cache_used.clear();
    harness.app.sidebar_loaded.clear();
    harness.app.scanned.clear();
    harness.app.library_expanded = false;
    harness.app.expanded.clear();
    harness.app.gallery_rows = None;
    harness.app.gallery_cards = None;
    harness.frame();
    harness.settle();

    assert_eq!(
        harness.app.dir_cache.len(),
        1,
        "only current dir layer read"
    );
    let listing = harness.app.dir_cache.get(&root).expect("root layer cached");
    assert!(
        listing.folders.iter().all(|folder| !folder.summary_loaded),
        "list view must not load folder summaries"
    );
    assert!(harness.app.sidebar_loaded.is_empty());
    assert!(harness.app.scanned.is_empty());
    assert_eq!(harness.app.gallery_thumbs.borrow().cached_docs(), 0);
    assert_eq!(harness.app.gallery_thumbs.borrow().task_count(), 0);

    // 行直接映射缓存：空目录保留、时间列来自节点、文件属性类别就绪。
    let rows = &harness.app.gallery_rows.as_ref().expect("rows cache").4;
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["empty", "sub", "a"]);
    assert_eq!(rows[0].file_kind, aimio_workspace::FileKind::Folder);
    assert_eq!(rows[1].file_kind, aimio_workspace::FileKind::Folder);
    assert_eq!(rows[2].file_kind, aimio_workspace::FileKind::Markdown);
    assert_eq!(rows[2].path, root.join("a.md"));
    assert!(
        rows[2].modified.is_some(),
        "modified time comes from cached dir node"
    );

    // 最近访问由应用内访问记录计算。
    harness
        .app
        .config
        .gallery
        .set_accessed_at(&root.join("sub"), 1234);
    harness.app.gallery_rows = None;
    harness.frame();
    harness.settle();
    let rows = &harness.app.gallery_rows.as_ref().expect("rows cache").4;
    let sub = rows.iter().find(|row| row.name == "sub").expect("sub row");
    assert_eq!(sub.accessed, Some(1234));

    // 进入 sub：只读 sub 一层；不加载孙层 deep，不补父层文件夹摘要，不启动缩略。
    harness.app.gallery_stack.push(root.join("sub"));
    harness.app.gallery_rows = None;
    harness.app.gallery_scroll_reset = true;
    harness.settle();
    assert!(harness.app.dir_cache.contains_key(&root.join("sub")));
    assert!(!harness.app.dir_cache.contains_key(&root.join("sub/deep")));
    assert_eq!(harness.app.dir_cache.len(), 2);
    assert!(
        harness.app.dir_cache[&root]
            .folders
            .iter()
            .all(|folder| !folder.summary_loaded)
    );
    assert_eq!(harness.app.gallery_thumbs.borrow().cached_docs(), 0);
    assert_eq!(harness.app.gallery_thumbs.borrow().task_count(), 0);
    assert!(harness.app.sidebar_loaded.is_empty());
    assert!(harness.app.scanned.is_empty());
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn a_due_snapshot_transition_is_cleared_before_real_content_renders() {
    let root = temp_root("due");
    std::fs::write(root.join("a.md"), "# A\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1100, 760)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();
    harness.advance(Duration::from_millis(600));
    let bitmap = cpui::Bitmap::from_rgba(1, 1, vec![0u8; 4]).expect("bitmap");
    harness.app.transition.running = Some(crate::gallery::transition::Transition {
        dir: crate::gallery::transition::Dir::Enter,
        target: crate::gallery::transition::Target::Snapshot,
        anchor: (10., 10.),
        old: None,
        new: Some(bitmap),
        start: Some(Duration::ZERO),
        main: (0., 0., 800., 600.),
        new_key: None,
    });
    harness.frame();
    assert!(
        harness.app.transition.running.is_none(),
        "a due transition must be cleared at frame start so real content renders this frame"
    );
    assert!(!crate::gallery::transition::render_active(&mut harness.app));
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn snapshot_transition_holds_thumbnail_prefetch_until_it_ends() {
    let root = temp_root("hold");
    std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1100, 760)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    // 切列表会清空缩略图缓存（等价离开宫格后的空缓存状态）。
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();
    assert_eq!(harness.app.gallery_thumbs.borrow().cached_docs(), 0);
    harness.app.config.gallery.view = GalleryView::Grid;
    let bitmap = cpui::Bitmap::from_rgba(1, 1, vec![0u8; 4]).expect("bitmap");
    harness.app.transition.running = Some(crate::gallery::transition::Transition {
        dir: crate::gallery::transition::Dir::Switch,
        target: crate::gallery::transition::Target::Snapshot,
        anchor: (10., 10.),
        old: None,
        new: Some(bitmap),
        start: Some(Duration::ZERO),
        main: (0., 0., 800., 600.),
        new_key: None,
    });
    for _ in 0..10 {
        harness.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        harness.app.gallery_thumbs.borrow().cached_docs(),
        0,
        "thumbnail prefetch must wait while a snapshot transition is in flight"
    );
    // 转场到点后恢复预取并按需重建。
    harness.advance(Duration::from_millis(600));
    wait_cached(&mut harness, "prefetch resumes after the transition ends");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn clicking_a_list_row_registers_and_starts_the_page_transition() {
    let root = temp_root("transition");
    std::fs::create_dir_all(root.join("sub")).expect("mkdir");
    std::fs::write(root.join("sub/one.md"), "# One\n").expect("write");
    std::fs::write(root.join("a.md"), "# A\n").expect("write");
    let mut harness = Harness::with(
        Setup::new()
            .size(1100, 760)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();
    let row = harness.get(cpui_test::Role::ListItem, "sub").rect();
    let at = (row.x + row.w / 2., row.y + row.h / 2.);
    harness.press_at(at);
    assert!(
        harness.app.transition.intent.is_some(),
        "pressing a list row must register the transition intent (same as a grid card)"
    );
    harness.release_at(at);
    assert!(
        harness.app.transition.running.is_some() || harness.app.transition.armed.is_some(),
        "clicking a list row must start the enter transition"
    );
    assert!(
        harness
            .app
            .config
            .gallery
            .accessed_at(&root.join("sub"))
            .is_some(),
        "entering a folder records its last-accessed time"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn entering_an_empty_directory_resets_scroll_despite_consumed_reset_flag() {
    // 审计 28·6：reset 标志在空态判断前被消耗，滚动值此前不归零——残留偏移会让
    // 之后出现的行的窗口化算出空区间（首帧空白）。空目录在显示过滤下仅作当前
    // 目录可见，故用 crate 内测试直接走 `gallery::open` 导航路径。
    let root = temp_root("empty-nav");
    for index in 0..24 {
        std::fs::write(root.join(format!("doc-{index:02}.md")), "# doc\n").expect("write");
    }
    let empty = root.join("zz-empty");
    std::fs::create_dir_all(&empty).expect("empty dir");
    let mut harness = Harness::with(
        Setup::new()
            .size(900, 700)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    harness.app.config.gallery.view = GalleryView::List;
    harness.settle();

    // 模拟从上一目录带来的滚动残留，再走真实导航进入空目录。
    harness.app.gallery_scroll = 5000.;
    crate::gallery::open(&mut harness.app, empty);
    harness.settle();
    assert_eq!(
        harness.app.gallery_scroll, 0.,
        "entering an empty directory must reset the scroll offset (audit 28.6)"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn hovering_a_time_column_picks_that_columns_full_time() {
    use super::list::{CONTENT_LEFT, TIME_COL, columns, time_tip};
    let times: Vec<String> = vec!["修改".into(), "创建".into(), "访问".into()];
    // 宽窗：三列都显示。
    let wide = columns(1100.);
    assert!(wide.show_created && wide.show_accessed);
    let start = CONTENT_LEFT + wide.title_w;
    assert_eq!(time_tip(&wide, start - 1., &times), None, "标题列");
    assert_eq!(time_tip(&wide, start, &times), Some("修改"));
    assert_eq!(
        time_tip(&wide, start + TIME_COL - 0.5, &times),
        Some("修改")
    );
    assert_eq!(time_tip(&wide, start + TIME_COL, &times), Some("创建"));
    assert_eq!(
        time_tip(&wide, start + 2. * TIME_COL + 1., &times),
        Some("访问")
    );
    assert_eq!(
        time_tip(&wide, start + 3. * TIME_COL + 1., &times),
        None,
        "「⋯」列"
    );
    // 窄窗：只显示修改列。
    let narrow = columns(600.);
    assert!(!narrow.show_created && !narrow.show_accessed);
    let start = CONTENT_LEFT + narrow.title_w;
    assert_eq!(time_tip(&narrow, start + 1., &times), Some("修改"));
    assert_eq!(time_tip(&narrow, start - 1., &times), None);
}
