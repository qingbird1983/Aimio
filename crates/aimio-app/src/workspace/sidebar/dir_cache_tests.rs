use super::{ensure_dir_loaded, ensure_sidebar_dir_loaded, refresh_dir_loaded};
use crate::app::App;
use crate::workspace::sidebar::{TreeChange, apply_tree_change};

/// 审计 35·17:文件操作刷新后,仍在场的兄弟文件夹摘要(summary_loaded)必须保留,
/// 否则整层卡退回占位、逐个后台重读,卡片封面/计数集体闪一下。
#[test]
fn refresh_keeps_sibling_folder_summaries() {
    let base = std::env::temp_dir().join(format!(
        "aimio-refresh-summary-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(base.join("a")).unwrap();
    std::fs::create_dir_all(base.join("b")).unwrap();
    std::fs::write(base.join("note.md"), "# n").unwrap();
    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.workspaces = vec![base.clone()];
    assert!(ensure_dir_loaded(&mut app, &base));
    {
        let listing = app.dir_cache.get_mut(&base).expect("cached listing");
        let folder = listing.folders.iter_mut().find(|f| f.name == "a").unwrap();
        folder.folder_count = 2;
        folder.file_count = 1;
        folder.summary_loaded = true;
    }
    std::fs::write(base.join("new.md"), "# n2").unwrap();

    refresh_dir_loaded(&mut app, &base, &base);

    let listing = app.dir_cache.get(&base).expect("refreshed listing");
    let a = listing.folders.iter().find(|f| f.name == "a").unwrap();
    assert!(a.summary_loaded, "sibling summary survives refresh");
    assert_eq!(a.folder_count, 2);
    assert_eq!(a.file_count, 1);
    let b = listing.folders.iter().find(|f| f.name == "b").unwrap();
    assert!(
        !b.summary_loaded,
        "never-loaded summary stays a placeholder"
    );
    assert!(
        listing.files.iter().any(|file| file.name == "new.md"),
        "new file lands in the refreshed listing"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn incremental_tree_change_updates_scanned_tree_without_rescan() {
    let base = std::env::temp_dir().join(format!(
        "aimio-tree-change-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&base).unwrap();
    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.workspaces = vec![base.clone()];
    // 模拟侧栏已展开工作区根（侧栏树占位已写入）；宫格单独加载不改侧栏。
    ensure_sidebar_dir_loaded(&mut app, &base);
    assert!(app.sidebar_loaded.contains(&base));
    let epoch = app.scan_epoch;
    std::fs::write(base.join("new.md"), "# n").unwrap();
    assert!(apply_tree_change(
        &mut app,
        TreeChange::Insert {
            path: base.join("new.md")
        }
    ));
    assert!(
        app.scan_epoch > epoch,
        "scan epoch bumps so derived caches invalidate"
    );
    assert!(
        app.scanned[0]
            .1
            .entries
            .iter()
            .any(|entry| entry.name == "new.md"),
        "incremental insert lands in scanned tree"
    );
    assert!(
        app.dir_cache[&base]
            .files
            .iter()
            .any(|file| file.name == "new.md"),
        "incremental insert refreshes cached dir listing"
    );
    std::fs::remove_file(base.join("new.md")).unwrap();
    assert!(apply_tree_change(
        &mut app,
        TreeChange::Remove {
            path: base.join("new.md")
        }
    ));
    assert!(app.scanned[0].1.entries.is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn dir_cache_memory_is_bounded_and_keeps_workspace_roots() {
    let base = std::env::temp_dir().join(format!(
        "aimio-dir-cache-limit-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&base).expect("temp dir");
    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.workspaces = vec![base.clone()];
    assert!(ensure_dir_loaded(&mut app, &base));
    for index in 0..40 {
        let sub = base.join(format!("d{index:02}"));
        std::fs::create_dir_all(&sub).expect("mkdir");
        assert!(ensure_dir_loaded(&mut app, &sub));
    }
    assert!(
        app.dir_cache.len() <= super::DIR_CACHE_LIMIT,
        "dir cache stays bounded, got {}",
        app.dir_cache.len()
    );
    assert!(
        app.dir_cache.contains_key(&crate::workspace::plain(&base)),
        "protected workspace root is kept"
    );
    assert!(
        app.dir_cache.contains_key(&base.join("d39")),
        "recent directory stays cached"
    );
    assert!(
        !app.dir_cache.contains_key(&base.join("d00")),
        "farthest/least-recent directory is reclaimed first"
    );
    assert!(
        app.dir_cache.len() <= super::DIR_CACHE_LIMIT,
        "trim keeps the cache bounded, got {}",
        app.dir_cache.len()
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn gallery_loading_a_directory_does_not_touch_sidebar_tree_or_epoch() {
    let base = std::env::temp_dir().join(format!(
        "aimio-gallery-no-sidebar-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(base.join("sub")).unwrap();
    std::fs::write(base.join("a.md"), "# a").unwrap();
    std::fs::write(base.join("sub/b.md"), "# b").unwrap();
    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.workspaces = vec![base.clone()];
    let epoch = app.scan_epoch;
    assert!(ensure_dir_loaded(&mut app, &base.join("sub")));
    assert!(app.dir_cache.contains_key(&base.join("sub")));
    assert!(
        app.scanned.is_empty(),
        "gallery load must not write sidebar tree"
    );
    assert_eq!(
        app.scan_epoch, epoch,
        "gallery load must not bump sidebar epoch"
    );
    assert!(app.sidebar_loaded.is_empty());
    let _ = std::fs::remove_dir_all(&base);
}
