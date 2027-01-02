//! 统一缩略缓存 · 图片缩略/预算/LRU/固定低清档回归（Q-243/Q-244）。

use super::super::image::stamp_due;
use super::*;
use std::time::Duration;

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-thumb-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

fn wait_until<A: cpui::App>(
    harness: &mut cpui_test::Harness<A>,
    millis: u64,
    mut ready: impl FnMut(&cpui_test::Harness<A>) -> bool,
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

fn ready_entry_paths(store: &ThumbStore) -> usize {
    store
        .entries
        .values()
        .filter(|entry| matches!(entry.state, State::Ready { .. }))
        .count()
}

#[test]
fn stamp_due_throttles_per_interval() {
    let now = Instant::now();
    assert!(stamp_due(None, now), "first visit always checks");
    let recent = now.checked_add(Duration::from_millis(250)).expect("add");
    assert!(!stamp_due(Some(recent), now), "within interval skips");
    let old = now.checked_sub(Duration::from_secs(2)).expect("sub");
    assert!(stamp_due(Some(old), now), "beyond interval checks");
}

#[test]
fn byte_budget_evicts_least_recently_used_and_protects_current_frame() {
    let mut store = ThumbStore {
        frame_seq: 10,
        ..Default::default()
    };
    let bytes = MAX_BYTES / 2;
    let ready = |last_used| Entry {
        kind: ThumbKind::Doc,
        variant: None,
        modified: None,
        state: State::Ready {
            image: Rc::new(ThumbBitmap {
                bitmap: cpui::Bitmap::from_rgba(4, 4, vec![0u8; 4 * 4 * 4]).expect("bitmap"),
                bytes,
                a11y: Vec::new(),
            }),
            retry: None,
        },
        revealed_at: None,
        last_used,
        last_stamp_at: None,
    };
    // 三张各占半预算：d0/d1 是旧帧，d2 在本帧刚用过（保护）。
    store.entries.insert(PathBuf::from("d0.md"), ready(1));
    store.entries.insert(PathBuf::from("d1.md"), ready(2));
    store.entries.insert(PathBuf::from("d2.md"), ready(10));
    store.total_bytes = bytes * 3;
    store.enforce_bounds();
    assert!(store.total_bytes <= MAX_BYTES, "bytes stay under budget");
    assert!(
        store.entries.contains_key(Path::new("d2.md")),
        "current frame kept"
    );
    assert_eq!(store.entries.len(), 2);
    assert!(
        !store.entries.contains_key(Path::new("d0.md")),
        "least recently used evicted first"
    );
    assert!(store.entries.contains_key(Path::new("d1.md")));
}

#[test]
fn replace_and_remove_keep_byte_bookkeeping() {
    let mut store = ThumbStore::default();
    let path = PathBuf::from("a.md");
    let make = |bytes: usize, used: u64| Entry {
        kind: ThumbKind::Doc,
        variant: None,
        modified: None,
        state: State::Ready {
            image: Rc::new(ThumbBitmap {
                bitmap: cpui::Bitmap::from_rgba(4, 4, vec![0u8; 4 * 4 * 4]).expect("bitmap"),
                bytes,
                a11y: Vec::new(),
            }),
            retry: None,
        },
        revealed_at: None,
        last_used: used,
        last_stamp_at: None,
    };
    store.replace_entry(path.clone(), make(100, 1));
    assert_eq!(store.total_bytes, 100);
    // 整体替换：旧位图字节必须扣减，不能叠加泄漏（Q-244）。
    store.replace_entry(path.clone(), make(150, 2));
    assert_eq!(store.total_bytes, 150, "old bytes deducted on replace");
    store.remove_entry(&path);
    assert_eq!(store.total_bytes, 0);
    assert!(store.entries.is_empty());
}

/// 大逻辑尺寸 SVG 一屏 22 张（如 1280×820 截图）：旧实现按原图逻辑尺寸记账会超预算
/// 逐出↔重解码闪烁（Q-243）；统一低清位图后全部稳定留在缓存且按实际字节记账。
#[test]
fn large_logical_svg_folder_settles_without_eviction_thrash() {
    const CARDS: usize = 22;
    let root = temp_root("svg-folder");
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="820"><rect width="1280" height="820" fill="#3366cc"/></svg>"##;
    for i in 0..CARDS {
        std::fs::write(root.join(format!("shot{i}.svg")), svg).expect("write svg");
    }
    struct Probe {
        root: PathBuf,
        thumbs: ThumbStore,
    }
    impl cpui::App for Probe {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            for i in 0..CARDS {
                let path = self.root.join(format!("shot{i}.svg"));
                self.thumbs
                    .render_image(ui, &path, Rect::new(0., 0., 200., 128.), false);
            }
        }
    }
    let probe = Probe {
        root: root.clone(),
        thumbs: ThumbStore::default(),
    };
    let setup = cpui_test::Setup::new()
        .size(320, 320)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(setup, probe);
    let settled = wait_until(&mut harness, 60_000, |h| {
        let thumbs = &h.app.thumbs;
        thumbs.entries.len() == CARDS && ready_entry_paths(thumbs) == CARDS
    });
    let thumbs = &harness.app.thumbs;
    assert!(
        settled,
        "all {CARDS} thumbnails settle (ready {}/{CARDS})",
        ready_entry_paths(thumbs)
    );
    assert!(!thumbs.images_pending(), "no pending decodes left");
    // 固定 256 宽低清档：22 张 1280×820 SVG → 256×164 位图 ≈ 168 KiB/张，4 MiB 以内。
    assert!(
        thumbs.total_bytes < 8 * 1024 * 1024,
        "low-res packed pixels only, got {} bytes",
        thumbs.total_bytes
    );
    assert!(thumbs.total_bytes <= MAX_BYTES);
    let _ = std::fs::remove_dir_all(&root);
}

/// GIF 缩略只解首帧（旧实现合成全部帧：110 帧 1200×875 拖慢且撑爆预算）。
#[test]
fn gif_thumbnail_decodes_first_frame_only() {
    let root = temp_root("gif");
    let mut data = Vec::new();
    {
        let mut encoder = gif::Encoder::new(&mut data, 40, 40, &[]).expect("encoder");
        for frame_index in 0..110u8 {
            let mut rgba = vec![0u8; 40 * 40 * 4];
            for px in rgba.as_chunks_mut::<4>().0 {
                px.copy_from_slice(&[frame_index, 0, 255 - frame_index, 255]);
            }
            let frame = gif::Frame::from_rgba_speed(40, 40, &mut rgba, 1);
            encoder.write_frame(&frame).expect("frame");
        }
    }
    let path = root.join("anim.gif");
    std::fs::write(&path, data).expect("write gif");
    struct Probe {
        path: PathBuf,
        thumbs: ThumbStore,
    }
    impl cpui::App for Probe {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            self.thumbs
                .render_image(ui, &self.path, Rect::new(0., 0., 200., 128.), false);
        }
    }
    let setup = cpui_test::Setup::new().size(320, 320);
    let mut harness = cpui_test::Harness::with(
        setup,
        Probe {
            path: path.clone(),
            thumbs: ThumbStore::default(),
        },
    );
    let settled = wait_until(&mut harness, 60_000, |h| {
        ready_entry_paths(&h.app.thumbs) == 1
    });
    assert!(settled, "gif thumbnail settles");
    let thumbs = &harness.app.thumbs;
    // 40 宽 < 256 档不放大：首帧 40×40 RGBA = 6.4 KiB（全帧会是 ~700 KiB）。
    assert_eq!(thumbs.total_bytes, 40 * 40 * 4, "single first frame only");
    let _ = std::fs::remove_dir_all(&root);
}

/// 窗口/卡片尺寸变化只缩放位图，不重新解码（旧实现按卡片宽重解，上限 1024）。
#[test]
fn changing_card_size_reuses_cached_bitmap_without_redecode() {
    let root = temp_root("resize-reuse");
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="820"><rect width="1280" height="820" fill="#22aa55"/></svg>"##;
    let path = root.join("shot.svg");
    std::fs::write(&path, svg).expect("write svg");
    struct Probe {
        path: PathBuf,
        area: Rect,
        thumbs: ThumbStore,
    }
    impl cpui::App for Probe {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            let area = self.area;
            self.thumbs.render_image(ui, &self.path, area, false);
        }
    }
    let setup = cpui_test::Setup::new().size(400, 400);
    let mut harness = cpui_test::Harness::with(
        setup,
        Probe {
            path: path.clone(),
            area: Rect::new(0., 0., 210., 145.),
            thumbs: ThumbStore::default(),
        },
    );
    assert!(wait_until(&mut harness, 60_000, |h| ready_entry_paths(
        &h.app.thumbs
    ) == 1));
    let pointer = |h: &cpui_test::Harness<Probe>| -> usize {
        match &h.app.thumbs.entries[&path].state {
            State::Ready { image, .. } => Rc::as_ptr(image) as usize,
            _ => 0,
        }
    };
    let before_ptr = pointer(&harness);
    let before_bytes = harness.app.thumbs.total_bytes;
    assert_ne!(before_ptr, 0);
    // 窗口缩放：卡片缩略区拉大/拉小若干档，位图实例与字节不变，无重新解码。
    for area in [
        Rect::new(0., 0., 360., 250.),
        Rect::new(0., 0., 160., 110.),
        Rect::new(0., 0., 480., 330.),
        Rect::new(0., 0., 210., 145.),
    ] {
        harness.app.area = area;
        for _ in 0..4 {
            harness.frame();
        }
        assert_eq!(pointer(&harness), before_ptr, "bitmap reused at {area:?}");
        assert_eq!(harness.app.thumbs.total_bytes, before_bytes);
        assert!(
            !harness.app.thumbs.images_pending(),
            "no re-decode in flight"
        );
    }
    let _ = std::fs::remove_dir_all(&root);
}
