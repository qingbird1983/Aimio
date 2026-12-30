//! 图片卡缩略缓存预算与在途窗口测试（审计 40·1/40·12）。

use super::*;
use std::path::PathBuf;
use std::time::Duration;

/// 最小合法 PNG（1×1 红像素；与 tests/viewer.rs 的 RED_PNG 同源字节）。
const RED_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xDD, 0x8D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn content(w: f32, h: f32) -> Rc<ImageContent> {
    let raster = aimio_markdown::media::image::RasterImage::from_rgba(
        w as u32,
        h as u32,
        std::sync::Arc::<[u8]>::from(vec![0u8; (w as usize) * (h as usize) * 4]),
    )
    .expect("valid raster");
    Rc::new(ImageContent::Bitmap(raster))
}

fn ready_entry(content: Rc<ImageContent>, seq: u64) -> ImageThumb {
    ImageThumb {
        content: Some(content),
        ready_seq: seq,
        ..ImageThumb::default()
    }
}

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-image-thumb-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

#[test]
fn evicts_oldest_ready_entries_over_count() {
    let mut thumbs = ImageThumbs::default();
    let small = content(4., 4.);
    for seq in 1..=(MAX_ENTRIES as u64 + 5) {
        let path = PathBuf::from(format!("img{seq}.png"));
        thumbs.entries.insert(path, ready_entry(small.clone(), seq));
    }
    thumbs.total_bytes = 0;
    thumbs.enforce_bounds();
    assert_eq!(thumbs.entries.len(), MAX_ENTRIES, "count bounded");
    // 最早就绪的 1..=5 被逐出，最新保留。
    for seq in 1..=5 {
        assert!(
            !thumbs
                .entries
                .contains_key(&PathBuf::from(format!("img{seq}.png"))),
            "oldest seq {seq} evicted"
        );
    }
    assert!(thumbs.entries.contains_key(&PathBuf::from("img6.png")));
    assert!(
        thumbs
            .entries
            .contains_key(&PathBuf::from(format!("img{}.png", MAX_ENTRIES as u64 + 5)))
    );
}

#[test]
fn evicts_oldest_ready_entries_over_bytes() {
    let mut thumbs = ImageThumbs::default();
    let big = content(1024., 1024.); // 估算 4 MB/张
    for seq in 1..=5 {
        let path = PathBuf::from(format!("big{seq}.png"));
        thumbs.entries.insert(path, ready_entry(big.clone(), seq));
    }
    thumbs.total_bytes = 5 * 4 * 1024 * 1024;
    thumbs.enforce_bounds();
    assert!(
        thumbs.total_bytes <= MAX_TOTAL_BYTES,
        "bytes bounded: {}",
        thumbs.total_bytes
    );
    // 字节未超上限时全部保留（MAX_TOTAL_BYTES=64MB > 20MB）。
    assert_eq!(thumbs.entries.len(), 5);
    // 推到超限：总字节超过预算，最早就绪被逐。
    thumbs.total_bytes = MAX_TOTAL_BYTES + 4 * 1024 * 1024;
    thumbs.enforce_bounds();
    assert!(thumbs.total_bytes <= MAX_TOTAL_BYTES);
    assert!(
        !thumbs.entries.contains_key(&PathBuf::from("big1.png")),
        "oldest evicted"
    );
    assert!(thumbs.entries.contains_key(&PathBuf::from("big5.png")));
}

#[test]
fn budget_bookkeeping_tracks_replace_and_remove() {
    let mut thumbs = ImageThumbs::default();
    let path = PathBuf::from("a.png");
    thumbs
        .entries
        .insert(path.clone(), ready_entry(content(3., 5.), 1));
    thumbs.total_bytes = thumbs
        .entries
        .get(&path)
        .and_then(|e| e.content.as_ref())
        .expect("entry")
        .bytes();
    assert_eq!(thumbs.total_bytes, 60);
    // stamp 变化整条重置：旧条目字节被扣减，记账回到 0。
    thumbs.replace_entry(&path, ImageThumb::default());
    assert_eq!(thumbs.total_bytes, 0);
    // 再插入并移除：扣减一致，不留账面残留。
    thumbs
        .entries
        .insert(path.clone(), ready_entry(content(1024., 1024.), 2));
    thumbs.total_bytes += 1024 * 1024 * 4;
    thumbs.remove_entry(&path);
    assert_eq!(thumbs.total_bytes, 0);
    assert!(thumbs.entries.is_empty());
    // 全部条目在途（带 pending Receiver，无可逐候选）时 enforce_bounds 安全退出，不 panic。
    let (_tx, rx) = std::sync::mpsc::channel();
    thumbs.entries.insert(
        PathBuf::from("busy.png"),
        ImageThumb {
            pending: Some(rx),
            ..ImageThumb::default()
        },
    );
    thumbs.total_bytes = MAX_TOTAL_BYTES + 1;
    thumbs.enforce_bounds();
    assert_eq!(thumbs.entries.len(), 1, "pending entry survives");
    assert_eq!(
        thumbs.total_bytes,
        MAX_TOTAL_BYTES + 1,
        "no candidate: budget untouched"
    );
}

#[test]
fn pending_entries_are_never_evicted() {
    let mut thumbs = ImageThumbs::default();
    let small = content(4., 4.);
    // 唯一可逐出条目 + 一个在途条目（在途不可逐）。
    thumbs
        .entries
        .insert(PathBuf::from("old.png"), ready_entry(small.clone(), 1));
    thumbs.entries.insert(
        PathBuf::from("busy.png"),
        ImageThumb {
            ready_seq: 2,
            ..ImageThumb::default()
        },
    );
    thumbs.total_bytes = MAX_TOTAL_BYTES + 1;
    thumbs.enforce_bounds();
    assert!(
        thumbs.entries.contains_key(&PathBuf::from("busy.png")),
        "pending kept"
    );
    assert!(
        !thumbs.entries.contains_key(&PathBuf::from("old.png")),
        "ready entry evicted to bound budget"
    );
}

#[test]
fn clear_resets_budget_and_inflight_bookkeeping() {
    let mut thumbs = ImageThumbs::default();
    thumbs
        .entries
        .insert(PathBuf::from("a.png"), ready_entry(content(4., 4.), 1));
    thumbs.total_bytes = 64;
    thumbs.in_flight = 3;
    thumbs.clear();
    assert_eq!(thumbs.total_bytes, 0);
    assert_eq!(thumbs.in_flight, 0);
    assert!(thumbs.entries.is_empty());
}

#[test]
fn stamp_due_throttles_per_interval() {
    let now = Instant::now();
    assert!(stamp_due(None, now), "first visit always checks");
    let recent = now.checked_add(Duration::from_millis(250)).expect("add");
    // last = now+250ms 意味着 now 比 last 早 250ms（未到期）。
    assert!(!stamp_due(Some(recent), now), "within interval skips");
    let old = now.checked_sub(Duration::from_secs(2)).expect("sub");
    assert!(stamp_due(Some(old), now), "beyond interval checks");
}

#[test]
fn stored_bytes_count_packed_pixels_not_logical_size() {
    assert_eq!(content(3., 5.).bytes(), 3 * 5 * 4);
    assert_eq!(content(1024., 1024.).bytes(), 1024 * 1024 * 4);
    // 1280×820 逻辑尺寸的缩略（SVG/PNG 按卡片宽解码）只按实际存储像素记账（Q-243）。
    let raster = aimio_markdown::media::image::RasterImage::from_parts(
        std::sync::Arc::<[u8]>::from(vec![0u8; 16 * 8 * 4]),
        16,
        8,
        1280,
        820,
    )
    .expect("valid raster");
    assert_eq!(ImageContent::Bitmap(raster).bytes(), 16 * 8 * 4);
}

/// 替换在途条目时归还并发名额（旧线程结果被丢弃，不再占 MAX_IN_FLIGHT）。
#[test]
fn replace_entry_releases_in_flight_slot_of_pending_thumb() {
    let mut thumbs = ImageThumbs::default();
    let path = PathBuf::from("changing.svg");
    let (_tx, rx) = std::sync::mpsc::channel();
    thumbs.entries.insert(
        path.clone(),
        ImageThumb {
            pending: Some(rx),
            ..ImageThumb::default()
        },
    );
    thumbs.in_flight = 1;
    thumbs.replace_entry(&path, ImageThumb::default());
    assert_eq!(thumbs.in_flight, 0, "slot returned");
}

/// 大逻辑尺寸 SVG 一屏 22 张（如 1280×820 截图）：按原图逻辑尺寸记账会超过 64 MB
/// 预算而互相逐出、反复重解码（卡片在占位↔图片间持续闪烁，Q-243）。
/// 修后按存储像素记账，全部就绪并稳定留在缓存。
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
        thumbs: ImageThumbs,
    }
    impl cpui::App for Probe {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            for i in 0..CARDS {
                let path = self.root.join(format!("shot{i}.svg"));
                self.thumbs
                    .render(ui, &path, Rect::new(0., 0., 200., 128.), false);
            }
        }
    }
    let probe = Probe {
        root: root.clone(),
        thumbs: ImageThumbs::default(),
    };
    let setup = cpui_test::Setup::new()
        .size(320, 320)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(setup, probe);
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut settled = false;
    while Instant::now() < deadline {
        harness.settle();
        let thumbs = &harness.app.thumbs;
        if thumbs.entries.len() == CARDS
            && thumbs
                .entries
                .values()
                .all(|e| e.content.is_some() && e.pending.is_none())
        {
            settled = true;
            break;
        }
    }
    let thumbs = &harness.app.thumbs;
    let ready = thumbs
        .entries
        .values()
        .filter(|e| e.content.is_some() && e.pending.is_none())
        .count();
    assert!(
        settled,
        "all {CARDS} thumbnails settle without eviction thrash (ready {ready}/{CARDS})"
    );
    assert!(thumbs.total_bytes <= MAX_TOTAL_BYTES);
    assert!(
        thumbs.total_bytes < 8 * 1024 * 1024,
        "stored pixels only, got {} bytes",
        thumbs.total_bytes
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 一屏 12 张卡全部可见：在途解码受上限约束，最终全部就绪。
#[test]
fn in_flight_decode_is_capped_and_all_cards_settle() {
    const CARDS: usize = 12;
    let root = temp_root("inflight");
    for i in 0..CARDS {
        std::fs::write(root.join(format!("img{i}.png")), RED_PNG).expect("write png");
    }
    struct Probe {
        root: PathBuf,
        thumbs: ImageThumbs,
        max_seen_in_flight: usize,
    }
    impl cpui::App for Probe {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            for i in 0..CARDS {
                let path = self.root.join(format!("img{i}.png"));
                self.thumbs
                    .render(ui, &path, Rect::new(0., 0., 200., 150.), false);
            }
            self.max_seen_in_flight = self.max_seen_in_flight.max(self.thumbs.in_flight);
        }
    }
    let probe = Probe {
        root: root.clone(),
        thumbs: ImageThumbs::default(),
        max_seen_in_flight: 0,
    };
    let setup = cpui_test::Setup::new()
        .size(320, 320)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(setup, probe);
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        harness.settle();
        let thumbs = &harness.app.thumbs;
        let done = thumbs.entries.len() == CARDS
            && thumbs
                .entries
                .values()
                .all(|e| e.content.is_some() && e.pending.is_none());
        if done {
            break;
        }
    }
    let probe = harness.app;
    assert!(
        probe.max_seen_in_flight <= MAX_IN_FLIGHT,
        "in-flight capped: {}",
        probe.max_seen_in_flight
    );
    assert_eq!(
        probe.thumbs.entries.len(),
        CARDS,
        "all cards decoded and cached"
    );
    assert!(!probe.thumbs.pending(), "no pending left");
    let _ = std::fs::remove_dir_all(&root);
}
