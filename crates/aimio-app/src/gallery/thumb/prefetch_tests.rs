use super::*;
use aimio_gallery::{MAX_BYTES, MAX_DOCS, PREFIX_BYTES, estimate_doc_bytes};
use cpui_test::{Harness, Role, Setup};
use std::time::Duration;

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
    harness.settle();

    // 只加载当前目录视口窗口：文件夹卡前纸 sub/one 与根文档 a,b（卡片顺序）；
    // sub/two、deep/three 是更深层内容，进入对应目录前不加载。
    let expected = vec![
        root.join("sub/one.md"),
        root.join("a.md"),
        root.join("b.md"),
    ];
    assert_eq!(harness.app.gallery_thumbs.borrow().prefetch.tasks, expected);
    assert!(
        spin(&mut harness, 3000, |h| {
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

    // 进入子目录：旧目录缓存清空，按同一规则加载 sub 的直接子项与前纸。
    harness.click(Role::Button, "sub");
    harness.settle();
    let expected_sub = vec![
        root.join("sub/deep/three.md"),
        root.join("sub/one.md"),
        root.join("sub/two.md"),
    ];
    assert_eq!(
        harness.app.gallery_thumbs.borrow().prefetch.tasks,
        expected_sub
    );
    assert!(
        spin(&mut harness, 3000, |h| {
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
    harness.settle();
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

#[test]
fn resizing_window_freezes_thumbnail_scale_until_settled() {
    let root = temp_root("resize");
    std::fs::write(root.join("a.md"), "# A\n\nbody\n").expect("write");
    let mut harness: Harness<_> = Harness::with(
        Setup::new().size(1400, 900),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    assert!(spin(&mut harness, 3000, |h| {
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
    harness.settle();
    let tasks_before = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
    assert!(
        tasks_before.len() < 36,
        "viewport tasks must stay bounded, got {}",
        tasks_before.len()
    );
    assert!(spin(&mut harness, 3000, |h| {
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
    harness.settle();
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
