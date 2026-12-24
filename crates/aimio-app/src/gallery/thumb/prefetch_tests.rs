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

    // 只加载当前目录视图：根文档 a,b → 文件夹卡前纸 sub/one（直接子项第一份）；
    // sub/two、deep/three 是更深层内容，进入对应目录前不加载。
    let expected = vec![
        root.join("a.md"),
        root.join("b.md"),
        root.join("sub/one.md"),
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
        root.join("sub/one.md"),
        root.join("sub/two.md"),
        root.join("sub/deep/three.md"),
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
fn dir_tasks_budget_uses_fixed_worst_case_without_stat() {
    let root = temp_root("budget");
    for index in 0..140 {
        std::fs::write(root.join(format!("note-{index:03}.md")), "x").expect("write");
    }
    let worst = estimate_doc_bytes(PREFIX_BYTES);
    let expected = MAX_BYTES / worst;
    assert!(
        expected < MAX_DOCS,
        "worst-case estimate must bind before MAX_DOCS"
    );
    let mut harness = Harness::with(
        Setup::new().size(1200, 820),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    harness.settle();
    let tasks = harness.app.gallery_thumbs.borrow().prefetch.tasks.clone();
    assert_eq!(
        tasks.len(),
        expected,
        "task budget must use the fixed worst-case estimate, not per-file metadata"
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
