use super::{
    DirLoadInflight, ensure_dir_loaded, ensure_expanded_loaded, ensure_sidebar_dir_loaded,
    poll_dir_load, refresh_dir_loaded,
};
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

/// 审计 36 Must 3：展开→删除→同名重建→展开，必须重新加载新目录内容（不能假空）。
#[test]
fn recreating_deleted_directory_reloads_sidebar_children() {
    let base = std::env::temp_dir().join(format!(
        "aimio-recreate-dir-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    let sub = base.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("old.md"), "# old").unwrap();
    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.workspaces = vec![base.clone()];
    app.library_expanded = true;
    app.expanded.insert(base.clone());
    app.expanded.insert(sub.clone());
    ensure_expanded_loaded(&mut app);
    assert!(app.sidebar_loaded.contains(&sub), "sub loaded first time");

    std::fs::remove_dir_all(&sub).unwrap();
    assert!(apply_tree_change(
        &mut app,
        TreeChange::Remove { path: sub.clone() }
    ));
    assert!(
        !app.sidebar_loaded.contains(&sub),
        "deleted dir must be cleared from sidebar_loaded"
    );
    assert!(
        !app.expanded.contains(&sub),
        "deleted dir must be cleared from expanded"
    );
    assert!(!app.dir_cache.contains_key(&sub));

    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(sub.join("new.md"), "# new").unwrap();
    assert!(apply_tree_change(
        &mut app,
        TreeChange::Insert { path: sub.clone() }
    ));
    app.expanded.insert(sub.clone());
    ensure_expanded_loaded(&mut app);
    assert!(app.sidebar_loaded.contains(&sub), "recreated dir reloaded");
    let root = app
        .scanned
        .iter()
        .find(|(root, _)| crate::workspace::path_eq(root, &base))
        .expect("scanned root");
    let entry = root
        .1
        .entries
        .iter()
        .find(|entry| entry.name == "sub")
        .expect("recreated sub entry");
    assert!(
        !entry.unloaded,
        "recreated dir is loaded, not a placeholder"
    );
    assert!(
        entry.children.iter().any(|child| child.name == "new.md"),
        "recreated dir shows new content: {:?}",
        entry
            .children
            .iter()
            .map(|child| child.name.as_str())
            .collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// 审计 36 Nice：后台读盘线程异常结束（句柄已完成但无结果）要清 pending 允许重试。
#[test]
fn finished_dir_thread_without_result_allows_retry() {
    let base = std::env::temp_dir().join(format!(
        "aimio-dead-dir-thread-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    let sub = base.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.workspaces = vec![base.clone()];
    let (tx, rx) = std::sync::mpsc::channel();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let handle = crate::bg_pool::submit(move || {
        let _ = done_tx.send(());
    });
    done_rx.recv().unwrap();
    while !handle.is_finished() {
        std::thread::yield_now();
    }
    let mut pending = std::collections::HashMap::new();
    pending.insert(sub.clone(), handle);
    app.dir_load = Some(DirLoadInflight { tx, rx, pending });

    assert!(
        ensure_dir_loaded(&mut app, &sub),
        "dead pending entry must be dropped and the directory retried"
    );
    assert!(app.dir_cache.contains_key(&sub));
    let _ = std::fs::remove_dir_all(&base);
}

/// 帧间收割：后台目录结果送达后无需再次调用 `ensure_dir_loaded` 也回填，
/// 且清掉已完成 pending 时同帧已送达的结果不能随通道一起被丢弃。
#[test]
fn poll_dir_load_applies_delivered_results_and_clears_finished_jobs() {
    let base = std::env::temp_dir().join(format!(
        "aimio-poll-dir-load-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("a.md"), "# a").unwrap();
    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.workspaces = vec![base.clone()];
    let (tx, rx) = std::sync::mpsc::channel();
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let handle = crate::bg_pool::submit(move || {
        let _ = done_tx.send(());
    });
    done_rx.recv().unwrap();
    while !handle.is_finished() {
        std::thread::yield_now();
    }
    let listing = aimio_workspace::load_dir_listing(None, &base, &base);
    tx.send((base.clone(), base.clone(), listing)).unwrap();
    let mut pending = std::collections::HashMap::new();
    pending.insert(base.join("ghost"), handle);
    app.dir_load = Some(DirLoadInflight { tx, rx, pending });

    poll_dir_load(&mut app);

    assert!(
        app.dir_cache.contains_key(&base),
        "delivered listing must be applied on the frame poll"
    );
    assert!(
        app.dir_load.is_none(),
        "idle channel is released after harvesting all results"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// Windows 8.3 短路径工作区：文档面包屑经 canonicalize 给出长名目录，宫格打开时
/// 必须解析回工作区原始短名（后续无 IO 前缀匹配与目录缓存才一致）。
#[cfg(windows)]
#[test]
fn gallery_open_resolves_long_path_alias_to_workspace_root() {
    let base = std::env::temp_dir().join(format!(
        "aimio-short-workspace-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(base.join("sub")).unwrap();
    std::fs::write(base.join("a.md"), "# a").unwrap();
    let long = crate::workspace::plain(&std::fs::canonicalize(&base).unwrap());
    // 路径无空格（系统临时目录）；不加内层引号避免 cmd /C 的引号转义歧义。
    let short = std::process::Command::new("cmd")
        .args([
            "/C",
            &format!("for %I in ({}) do @echo %~sI", base.display()),
        ])
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| std::path::PathBuf::from(String::from_utf8_lossy(&output.stdout).trim()))
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| base.clone());
    // 环境没有短名差异（8.3 关闭或路径本身已短）时不构成回归场景。
    if crate::workspace::plain(&crate::workspace::absolute(&crate::workspace::native(
        &short,
    ))) == long
    {
        let _ = std::fs::remove_dir_all(&base);
        return;
    }

    let mut app = App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    );
    app.workspaces = vec![short.clone()];

    // 根目录回退（文档面包屑点工作区根）
    crate::gallery::open(&mut app, long.clone());
    assert_eq!(app.gallery_stack, vec![short.clone()]);
    assert!(
        ensure_dir_loaded(&mut app, &short),
        "directory must load through the original workspace root"
    );
    assert!(app.dir_cache.contains_key(&short));

    // 深层目录：栈保留原始短名工作区根 + 相对层级
    crate::gallery::open(&mut app, long.join("sub"));
    assert_eq!(app.gallery_stack, vec![short.clone(), short.join("sub")]);
    assert!(
        ensure_dir_loaded(&mut app, &short.join("sub")),
        "nested directory must load through the original workspace root"
    );
    let _ = std::fs::remove_dir_all(&base);
}
