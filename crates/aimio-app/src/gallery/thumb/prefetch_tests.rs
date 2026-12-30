use super::*;
use aimio_gallery::{MAX_BYTES, MAX_DOCS, PREFIX_BYTES, estimate_doc_bytes};
use cpui_test::{Harness, Role, Setup};
use std::time::Duration;

/// 并行/慢机下后台准备（目录、摘要、解析）的等待上限。
const WAIT_MS: u64 = 30_000;

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-ondemand-{name}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

fn spin<A: cpui::App>(
    harness: &mut Harness<A>,
    millis: u64,
    mut ready: impl FnMut(&Harness<A>) -> bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_millis(millis);
    loop {
        harness.frame();
        if ready(harness) {
            harness.settle();
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn entering_dir_loads_roots_then_folder_fronts_only_and_clears_on_leave() {
    let root = temp_root("order");
    std::fs::write(root.join("b.md"), "# B\n\nbody\n").expect("write");
    std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
    std::fs::create_dir_all(root.join("sub/deep")).expect("mkdir");
    std::fs::write(root.join("sub/one.md"), "# One\n\nbody\n").expect("write");
    std::fs::write(root.join("sub/two.md"), "# Two\n\nbody\n").expect("write");
    std::fs::write(root.join("sub/deep/three.md"), "# Three\n\nbody\n").expect("write");
    std::fs::create_dir_all(root.join("empty")).expect("mkdir");
    let mut harness: Harness<_> = Harness::with(
        Setup::new().size(1200, 820),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);

    // 只加载当前目录视口窗口：文件夹卡摘要按可见卡后台补完后，文件夹卡前纸 sub/one 与根文档 a,b
    // 才进入缩略任务；sub/two、deep/three 是更深层内容，进入对应目录前不加载。
    let expected = vec![
        root.join("sub/one.md"),
        root.join("a.md"),
        root.join("b.md"),
    ];
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            h.app.gallery_thumbs.borrow().prefetch.tasks == expected
        }),
        "root cards + folder front tasks settle: {:?}",
        harness.app.gallery_thumbs.borrow().prefetch.tasks
    );
    assert_eq!(harness.app.gallery_thumbs.borrow().prefetch.tasks, expected);
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            let store = h.app.gallery_thumbs.borrow();
            let cached = store.cached_paths();
            cached.contains(&root.join("a.md"))
                && cached.contains(&root.join("b.md"))
                && cached.contains(&root.join("sub/one.md"))
        }),
        "current directory view should warm up"
    );
    {
        let store = harness.app.gallery_thumbs.borrow();
        assert_eq!(
            store.cached_docs(),
            3,
            "only current directory view is cached"
        );
        assert!(!store.cached_paths().contains(&root.join("sub/two.md")));
        assert!(
            !store
                .cached_paths()
                .contains(&root.join("sub/deep/three.md"))
        );
    }

    // 进入子目录：旧目录缓存清空，按同一规则加载 sub 的直接项与前纸。
    // 子目录 `deep` 的摘要按可见卡后台读取后，才出现其前纸缩略任务。
    harness.click(Role::Button, "sub");
    harness.settle();
    let expected_sub = vec![
        root.join("sub/deep/three.md"),
        root.join("sub/one.md"),
        root.join("sub/two.md"),
    ];
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            h.app.gallery_thumbs.borrow().prefetch.tasks == expected_sub
        }),
        "visible folder summary + thumbnail tasks settle: {:?}",
        harness.app.gallery_thumbs.borrow().prefetch.tasks
    );
    assert_eq!(
        harness.app.gallery_thumbs.borrow().prefetch.tasks,
        expected_sub
    );
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            let store = h.app.gallery_thumbs.borrow();
            let cached = store.cached_paths();
            cached.contains(&root.join("sub/one.md"))
                && cached.contains(&root.join("sub/two.md"))
                && cached.contains(&root.join("sub/deep/three.md"))
        }),
        "subdirectory view should warm up"
    );
    {
        let store = harness.app.gallery_thumbs.borrow();
        assert_eq!(store.cached_docs(), 3);
        assert!(
            !store.cached_paths().contains(&root.join("a.md")),
            "old directory cache must be dropped after navigation"
        );
    }

    // 打开文档离开宫格：全部清空。
    harness.click(Role::Button, "one");
    harness.settle();
    harness.frame();
    assert_eq!(
        harness.app.gallery_thumbs.borrow().cached_docs(),
        0,
        "leaving the gallery must drop the thumbnail cache"
    );

    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn large_directory_prefetches_visible_window_only_and_follows_scroll() {
    let root = temp_root("viewport");
    for index in 0..140 {
        std::fs::write(root.join(format!("note-{index:03}.md")), "# note\n").expect("write");
    }
    let mut harness = Harness::with(
        Setup::new().size(1200, 820),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let initial = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
    // 一屏最多十几张卡 + 向下预加载一行，绝不按整目录 140 项建任务。
    assert!(
        initial.len() <= 32,
        "viewport window must stay bounded, got {} tasks",
        initial.len()
    );
    assert!(
        initial.contains(&root.join("note-000.md")),
        "first visible card is a task"
    );
    assert!(
        !initial.contains(&root.join("note-139.md")),
        "far card outside viewport/preload row must not be loaded"
    );
    let budget = MAX_BYTES / estimate_doc_bytes(PREFIX_BYTES);
    assert!(
        initial.len() <= budget.min(MAX_DOCS),
        "viewport tasks also respect the shared doc budget"
    );

    // 滚到目录尾部：任务窗口跟随视口更新，滚出窗口的缩略缓存释放。
    for _ in 0..8 {
        harness.scroll_at((700., 420.), 0., 1200.);
        harness.frame();
    }
    harness.settle();
    // 长目录尾部文件夹摘要按可见卡懒加载后，出现对应缩略任务。
    assert!(spin(&mut harness, WAIT_MS, |h| {
        h.app
            .gallery_thumbs
            .borrow()
            .prefetch
            .tasks
            .contains(&root.join("note-139.md"))
    }));
    let scrolled = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
    assert!(
        scrolled.contains(&root.join("note-139.md")),
        "bottom cards become tasks once visible"
    );
    assert!(
        !scrolled.contains(&root.join("note-000.md")),
        "scrolled-out cards are dropped from the task window"
    );
    assert!(
        !harness
            .app
            .gallery_thumbs
            .borrow()
            .cached_paths()
            .contains(&root.join("note-000.md")),
        "scrolled-out thumbnails are released from memory"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 审计 35·13:加载窗口整体移走(新旧无交集)时作废在途线程——新可见行立即启动,
/// 不等旧窗口 10-20 个无关文档解析完(「可见优先」不被慢盘/大目录上的旧窗口拖死)。
#[test]
fn disjoint_window_cancels_the_stale_prefetch_thread() {
    let root = temp_root("window-moved");
    // 大文档让在途线程足够慢:scroll 发生时旧线程仍在处理旧窗口。
    let body = format!("{}\n", "# note\n\nparagraph\n".repeat(800));
    for index in 0..40 {
        std::fs::write(root.join(format!("note-{index:02}.md")), &body).expect("write");
    }
    let mut harness: Harness<_> = Harness::with(
        Setup::new().size(1200, 820),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let initial = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
    assert!(!initial.is_empty(), "first window has tasks");
    // 用未闭合通道占住旧窗口在途预取：并行慢机下真实后台线程可能已提前跑完，
    // 那时窗口移动不会进入取消分支，断言就依赖真实时序（Q-223）。
    let (_held_tx, held_rx) = std::sync::mpsc::channel();
    let before = {
        let mut store = harness.app.gallery_thumbs.borrow_mut();
        store.prefetch.rx = Some(held_rx);
        store.prefetch.inflight = initial.iter().cloned().collect();
        store.prefetch.generation.load(Ordering::Relaxed)
    };
    // 线程刚启动、还在解析大文档时立刻大幅滚动(窗口整体移出旧窗口)。
    // 一步滚到底：加载窗口整体移出旧窗口（分步滚可能每步与上一步仍有交集，
    // 取消判据看的是相邻两次窗口无交集，Q-223）。
    harness.scroll_at((700., 420.), 0., 100_000.);
    harness.frame();
    let after = harness
        .app
        .gallery_thumbs
        .borrow()
        .prefetch
        .generation
        .load(Ordering::Relaxed);
    let scrolled = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
    assert!(
        scrolled.iter().all(|path| !initial.contains(path)),
        "the scroll must move the window off the old one"
    );
    assert!(
        after > before,
        "a disjoint window cancels the in-flight thread instead of waiting it out"
    );
    // 新窗口照常完成加载。
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            let store = h.app.gallery_thumbs.borrow();
            store
                .prefetch
                .tasks
                .first()
                .is_some_and(|first| store.has_doc(first.as_path()))
        }),
        "new window tasks complete after the cancel"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn resizing_window_freezes_thumbnail_scale_until_settled() {
    let root = temp_root("resize");
    std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
    let mut harness: Harness<_> = Harness::with(
        Setup::new().size(1400, 900),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    assert!(spin(&mut harness, WAIT_MS, |h| {
        h.app.gallery_thumbs.borrow().cached_docs() >= 1
    }));
    assert!(!harness.app.gallery_thumbs.borrow().is_resizing());

    // 拉宽/拉窄窗口：先冻结旧尺寸缩略图（缩放跟随），不重排。
    harness.resize(1000, 760);
    assert!(
        harness.app.gallery_thumbs.borrow().is_resizing(),
        "changed body width enters frozen thumbnail scaling"
    );
    // 停止拉宽/拉窄后过稳定窗口才解除冻结，逐批按新尺寸重排。
    harness.advance(Duration::from_millis(200));
    assert!(
        !harness.app.gallery_thumbs.borrow().is_resizing(),
        "settled layout resumes thumbnail reflow"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn dragging_window_width_keeps_prefetch_tasks_and_cache_frozen() {
    let root = temp_root("resize-freeze");
    for index in 0..36 {
        std::fs::write(root.join(format!("note-{index:02}.md")), "# note\n").expect("write");
    }
    let mut harness: Harness<_> = Harness::with(
        Setup::new().size(1000, 760),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let tasks_before = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
    assert!(
        tasks_before.len() < 36,
        "viewport tasks must stay bounded, got {}",
        tasks_before.len()
    );
    assert!(spin(&mut harness, WAIT_MS, |h| {
        let store = h.app.gallery_thumbs.borrow();
        tasks_before.iter().all(|path| store.has_doc(path))
    }));
    let cached_before = harness.app.gallery_thumbs.borrow().cached_paths();
    let generation_before = harness
        .app
        .gallery_thumbs
        .borrow()
        .prefetch
        .generation
        .load(Ordering::Relaxed);

    // 连续拉宽/拉窄：冻结期不更新视口任务、不淘汰仍在显示的缩略缓存、
    // 不重启后台预取线程（否则每帧重启解析与重排旧基准，拖动掉帧）。
    for (width, height) in [(820, 700), (640, 680), (1100, 760)] {
        harness.resize(width, height);
        harness.frame();
        let store = harness.app.gallery_thumbs.borrow();
        assert!(store.is_resizing(), "drag keeps freeze active");
        assert_eq!(
            store.prefetch.tasks, tasks_before,
            "task window stays frozen while dragging"
        );
        assert_eq!(
            store.prefetch.generation.load(Ordering::Relaxed),
            generation_before,
            "dragging must not respawn the prefetch worker"
        );
        let cached = store.cached_paths();
        assert!(
            cached_before.is_subset(&cached),
            "frozen thumbnails are not evicted while dragging"
        );
    }

    // 停止后解除冻结：按最终视口更新任务并保留仍可见的缓存。
    harness.advance(Duration::from_millis(200));
    harness.frame();
    let store = harness.app.gallery_thumbs.borrow();
    assert!(!store.is_resizing(), "freeze settles after drag stops");
    assert_eq!(
        store.prefetch.key.as_ref().map(|(_, epoch)| *epoch),
        Some(harness.app.scan_epoch),
        "settled poll rebinds the task key"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn running_transition_pauses_thumbnail_prefetch_until_it_finishes() {
    let root = temp_root("transition");
    std::fs::create_dir_all(root.join("sub")).expect("tree");
    std::fs::write(root.join("a.md"), "# A\n").expect("write");
    std::fs::write(root.join("sub/b.md"), "# B\n").expect("write");
    let mut harness: Harness<_> = Harness::with(
        Setup::new().size(1000, 760),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let before = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
    harness.app.transition.running = Some(crate::gallery::transition::Transition {
        dir: crate::gallery::transition::Dir::Enter,
        target: crate::gallery::transition::Target::Live,
        anchor: (0., 0.),
        old: None,
        new: None,
        start: None,
        main: (0., 0., 1000., 700.),
        new_key: None,
    });
    harness.app.gallery_stack.push(root.join("sub"));
    harness.frame();
    assert_eq!(
        harness.app.gallery_thumbs.borrow().prefetch.tasks,
        before,
        "transition frames must not start/switch thumbnail prefetch"
    );
    harness.app.transition.running = None;
    harness.frame();
    assert!(
        harness
            .app
            .gallery_thumbs
            .borrow()
            .prefetch
            .tasks
            .iter()
            .any(|path| path.ends_with("b.md")),
        "after transition the new directory prefetch starts"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn roots_view_loads_only_workspace_root_summaries_and_front_thumbs() {
    let base = temp_root("roots-light");
    let ws1 = base.join("ws1");
    let ws2 = base.join("ws2");
    for ws in [&ws1, &ws2] {
        std::fs::create_dir_all(ws.join("sub")).expect("tree");
        std::fs::write(ws.join("AGENTS.md"), "# AGENTS\n\nfirst screen\n").expect("write");
        std::fs::write(ws.join("sub/other.md"), "# Other\n").expect("write");
    }
    let mut harness: Harness<_> = Harness::with(
        Setup::new()
            .size(1000, 760)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(ws1.clone()), Some(ws1.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    // 重置进入根视图前的当前目录工作集，验证根视图不额外读任何目录节点。
    harness.app.workspaces = vec![ws1.clone(), ws2.clone()];
    harness.app.dir_cache.clear();
    harness.app.dir_cache_used.clear();
    harness.app.sidebar_loaded.clear();
    harness.app.expanded.clear();
    harness.app.library_expanded = false;
    harness.app.gallery_roots = None;
    harness.app.gallery_cards = None;
    harness.app.library_roots = true;
    harness.settle();
    let expected = [ws1.join("AGENTS.md"), ws2.join("AGENTS.md")];
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            let tasks = &h.app.gallery_thumbs.borrow().prefetch.tasks;
            tasks.len() == 2 && expected.iter().all(|path| tasks.contains(path))
        }),
        "only two workspace front docs are thumb tasks: {:?}",
        harness.app.gallery_thumbs.borrow().prefetch.tasks
    );
    assert!(
        harness.app.dir_cache.is_empty(),
        "roots view must not load workspace dir listings or child summaries"
    );
    assert!(harness.app.sidebar_loaded.is_empty());
    assert!(harness.app.expanded.is_empty());
    assert!(spin(&mut harness, WAIT_MS, |h| {
        let store = h.app.gallery_thumbs.borrow();
        let cached = store.cached_paths();
        expected.iter().all(|path| cached.contains(path))
    }));
    {
        let store = harness.app.gallery_thumbs.borrow();
        assert_eq!(
            store.cached_docs(),
            2,
            "only 2 root front thumbnails cached"
        );
        // 统一低清位图档：2 张文档缩略各 256×288×4 = 288 KiB（SRGB 位图，替换旧矢量估算口径）。
        assert!(
            store.cached_bytes() <= 2 * 256 * 288 * 4,
            "first-screen previews stay in the fixed low-res band: {}",
            store.cached_bytes()
        );
    }
    let entries = &harness.app.gallery_roots.as_ref().expect("roots cache").3;
    assert_eq!(entries.len(), 2);
    for entry in entries {
        assert_eq!(
            entry.child_count, 1,
            "current-level support-format file count only"
        );
        assert!(entry.summary_loaded);
        assert!(
            entry
                .front
                .as_ref()
                .is_some_and(|f| f.path.ends_with("AGENTS.md")),
            "front doc from direct root docs"
        );
    }
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn gallery_folder_summaries_load_only_for_visible_cards_and_follow_scroll() {
    let root = temp_root("lazy-summaries");
    for index in 0..40 {
        let folder = root.join(format!("folder-{index:02}"));
        std::fs::create_dir_all(&folder).expect("mkdir");
        std::fs::write(folder.join("AGENTS.md"), "# AGENTS\n").expect("write");
    }
    let mut harness: Harness<_> = Harness::with(
        Setup::new()
            .size(1000, 760)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.app.sidebar_loaded.clear();
    harness.app.expanded.clear();
    harness.app.library_expanded = false;
    harness.frame();
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            h.app.dir_cache.get(&root).is_some_and(|listing| {
                listing.folders.iter().filter(|f| f.summary_loaded).count() > 0
            })
        }),
        "visible folder summaries load lazily"
    );
    assert!(spin(&mut harness, WAIT_MS, |h| {
        !h.app.gallery_thumbs.borrow().prefetch.tasks.is_empty()
    }));
    {
        let listing = &harness.app.dir_cache[&root];
        let loaded = listing
            .folders
            .iter()
            .filter(|folder| folder.summary_loaded)
            .count();
        assert!(loaded < 40, "offscreen folders stay unloaded: {loaded}");
        let far = listing
            .folders
            .iter()
            .find(|folder| folder.name == "folder-39")
            .expect("far folder");
        assert!(
            !far.summary_loaded,
            "far offscreen folder summary not loaded yet"
        );
        assert_eq!(
            harness.app.dir_cache.len(),
            1,
            "no subfolder listings cached"
        );
        assert!(harness.app.sidebar_loaded.is_empty());
        let tasks = &harness.app.gallery_thumbs.borrow().prefetch.tasks;
        assert!(
            tasks.len() < 40 && tasks.iter().all(|path| path.ends_with("AGENTS.md")),
            "only visible/preload folder fronts are thumb tasks"
        );
    }
    for _ in 0..10 {
        harness.scroll_at((650., 420.), 0., 1500.);
        harness.frame();
    }
    harness.settle();
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            h.app.dir_cache.get(&root).is_some_and(|listing| {
                listing
                    .folders
                    .iter()
                    .find(|f| f.name == "folder-39")
                    .is_some_and(|f| f.summary_loaded)
            })
        }),
        "bottom folder summary loads once scrolled into the load window"
    );
    let expected = root.join("folder-39/AGENTS.md");
    assert!(
        spin(&mut harness, WAIT_MS, |h| {
            h.app
                .gallery_thumbs
                .borrow()
                .prefetch
                .tasks
                .contains(&expected)
        }),
        "bottom folder front becomes a thumb task after its summary arrives"
    );
    std::fs::remove_dir_all(&root).ok();
}
