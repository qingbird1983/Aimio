//! Q-244 统一缩略管线回归：静止零重绘、窗口缩放不重栅格化、渲染键失效、文档位图有内容。

use super::super::scale::{FOLDER_THUMB_H, FOLDER_THUMB_W, THUMB_H, THUMB_W, ThumbVariant};
use super::*;
use std::time::{Duration, Instant};

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "aimio-thumb-pipe-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    root
}

fn test_params() -> ThumbParams {
    ThumbParams {
        style: crate::preview::document_theme::ReadingStyle::new(false, 15, 1.5),
        column: 820.,
    }
}

struct DocProbe {
    store: ThumbStore,
    path: PathBuf,
    variant: ThumbVariant,
    area: Rect,
    params: ThumbParams,
}

impl cpui::App for DocProbe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        let now = ui.elapsed();
        let _ = self.store.render_doc(
            ui,
            &self.path,
            self.variant,
            self.area,
            &self.params,
            now,
            false,
            false,
            true,
            None,
        );
    }
}

fn ready_image(store: &ThumbStore, path: &Path) -> Option<Rc<ThumbBitmap>> {
    match store.entries.get(path).map(|entry| &entry.state) {
        Some(State::Ready { image, .. }) => Some(Rc::clone(image)),
        _ => None,
    }
}

fn wait_doc_ready(harness: &mut cpui_test::Harness<DocProbe>, path: &Path, millis: u64) -> bool {
    let deadline = Instant::now() + Duration::from_millis(millis);
    loop {
        harness.frame();
        if ready_image(&harness.app.store, path).is_some() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// 文档缩略栅格化为固定 256×288 低清位图，包含实际排版内容；换卡片尺寸只拉伸不重栅格化。
#[test]
fn doc_thumbnail_rasterizes_once_and_reuses_bitmap_across_card_sizes() {
    let root = temp_root("doc-reuse");
    let path = root.join("doc.md");
    std::fs::write(
        &path,
        "# Title\n\nBody paragraph text for the thumbnail.\n\n- item one\n- item two\n",
    )
    .expect("write md");
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut store = ThumbStore::default();
    store.insert_prefetched(
        path.clone(),
        modified,
        parse_document(&path),
        Duration::ZERO,
    );
    let setup = cpui_test::Setup::new()
        .size(320, 320)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        DocProbe {
            store,
            path: path.clone(),
            variant: ThumbVariant::Doc,
            area: Rect::new(0., 0., 208., 232.),
            params: test_params(),
        },
    );
    assert!(
        wait_doc_ready(&mut harness, &path, 10_000),
        "doc raster ready"
    );
    let image = ready_image(&harness.app.store, &path).expect("ready");
    assert_eq!(image.bitmap.size(), (THUMB_W, THUMB_H));
    assert_eq!(harness.app.store.total_bytes, 256 * 288 * 4);
    // 位图有实际排版内容（亮色纸面上存在深色墨迹）。
    let ink = image
        .bitmap
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] < 200 && px[1] < 200 && px[2] < 200)
        .count();
    assert!(ink > 100, "document thumbnail paints text, ink={ink}");
    let before = Rc::as_ptr(&image) as usize;
    let bytes_before = harness.app.store.total_bytes;
    drop(image);
    // 窗口/卡片尺寸变化：直接复用同一张位图，不重新离屏栅格化。
    for area in [
        Rect::new(0., 0., 360., 400.),
        Rect::new(0., 0., 160., 180.),
        Rect::new(0., 0., 480., 530.),
        Rect::new(0., 0., 208., 232.),
    ] {
        harness.app.area = area;
        for _ in 0..3 {
            harness.frame();
        }
        let ptr = ready_image(&harness.app.store, &path)
            .map(|img| Rc::as_ptr(&img) as usize)
            .unwrap_or(0);
        assert_eq!(ptr, before, "bitmap reused at {area:?}");
        assert_eq!(harness.app.store.total_bytes, bytes_before);
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// 文件夹前纸缩略用横版条带档位（256×160，显示时按条带宽等比缩放顶对齐裁切），
/// 不再是竖版文档位图被 contain 缩成中间一小块；换卡片尺寸复用同一张位图。
#[test]
fn folder_front_thumbnail_uses_wide_band_and_reuses_across_card_sizes() {
    let root = temp_root("folder-front");
    let path = root.join("index.md");
    std::fs::write(
        &path,
        "# Folder Doc\n\nBody paragraph text for the folder front paper thumbnail.\n\n- item one\n- item two\n",
    )
    .expect("write md");
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut store = ThumbStore::default();
    store.insert_prefetched(
        path.clone(),
        modified,
        parse_document(&path),
        Duration::ZERO,
    );
    let setup = cpui_test::Setup::new()
        .size(320, 320)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        DocProbe {
            store,
            path: path.clone(),
            variant: ThumbVariant::FolderFront,
            area: Rect::new(0., 0., 136., 43.2),
            params: test_params(),
        },
    );
    assert!(
        wait_doc_ready(&mut harness, &path, 10_000),
        "folder front raster ready"
    );
    let image = ready_image(&harness.app.store, &path).expect("ready");
    assert_eq!(image.bitmap.size(), (FOLDER_THUMB_W, FOLDER_THUMB_H));
    assert_eq!(
        harness.app.store.total_bytes,
        (FOLDER_THUMB_W * FOLDER_THUMB_H * 4) as usize
    );
    let ink = image
        .bitmap
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| px[0] < 200 && px[1] < 200 && px[2] < 200)
        .count();
    assert!(ink > 100, "folder front thumbnail paints text, ink={ink}");
    let before = Rc::as_ptr(&image) as usize;
    drop(image);
    // 静止 / 悬停（条带高度变化）都只缩放/裁切同一张位图。
    for area in [
        Rect::new(0., 0., 136., 67.2),
        Rect::new(0., 0., 180., 52.),
        Rect::new(0., 0., 136., 43.2),
    ] {
        harness.app.area = area;
        for _ in 0..3 {
            harness.frame();
        }
        let ptr = ready_image(&harness.app.store, &path)
            .map(|img| Rc::as_ptr(&img) as usize)
            .unwrap_or(0);
        assert_eq!(ptr, before, "folder front bitmap reused at {area:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// 渲染键（主题/排版偏好/字体）不变则缓存保留；变化整批作废重栅格化。
#[test]
fn render_key_change_invalidates_thumbnail_cache() {
    let root = temp_root("key");
    let path = root.join("a.md");
    std::fs::write(&path, "# A\n\nbody\n").expect("write");
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut store = ThumbStore::default();
    store.insert_prefetched(
        path.clone(),
        modified,
        parse_document(&path),
        Duration::ZERO,
    );
    store.sync_render_key(7, (None, None));
    assert_eq!(store.cached_docs(), 1, "first key keeps prefetched entry");
    store.sync_render_key(7, (None, None));
    assert_eq!(store.cached_docs(), 1, "same key keeps cache");
    store.sync_render_key(8, (None, None));
    assert_eq!(
        store.cached_docs(),
        0,
        "changed key drops cached thumbnails"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// 端到端：文档缩略位图全部就绪后，宫格静止帧不得再请求重绘（CPU 不空转）。
#[test]
fn settled_gallery_requests_no_more_repaints() {
    let root = temp_root("idle-repaint");
    for name in ["doc.md", "other.md"] {
        std::fs::write(
            root.join(name),
            "# Doc\n\nBody paragraph text\n\n- item one\n- item two\n",
        )
        .expect("write md");
    }
    let mut harness: cpui_test::Harness<crate::app::App> = cpui_test::Harness::with(
        cpui_test::Setup::new()
            .size(1100, 800)
            .fonts(crate::preview::fonts::document_fonts()),
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        harness.frame();
        let settled = {
            let store = harness.app.gallery_thumbs.borrow();
            store.entries.len() >= 2
                && store.entries.values().all(|entry| match entry.kind {
                    ThumbKind::Doc => {
                        matches!(entry.state, State::Ready { .. } | State::DocFailed)
                    }
                    ThumbKind::Image => {
                        matches!(entry.state, State::Ready { .. } | State::ImageFailed)
                    }
                })
                && !store.prefetch_in_flight()
                && !store.images_pending()
        };
        if settled {
            break;
        }
        assert!(Instant::now() < deadline, "thumbnails settle");
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.settle();
    let out = harness.frame();
    assert!(
        !out.repaint,
        "settled grid must not request repaint (no per-frame raster/decode)"
    );
    let out = harness.frame();
    assert!(!out.repaint, "idle frames stay quiet");
    let _ = std::fs::remove_dir_all(&root);
}

struct RetryProbe {
    store: ThumbStore,
    path: PathBuf,
    now: Duration,
    params: ThumbParams,
}

impl cpui::App for RetryProbe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        let _ = self.store.render_doc(
            ui,
            &self.path,
            ThumbVariant::Doc,
            Rect::new(0., 0., 208., 232.),
            &self.params,
            self.now,
            false,
            false,
            true,
            None,
        );
    }
}

fn retry_entry(
    root: &Path,
    rich: aimio_markdown::document::RichDoc,
    ready_at: Duration,
) -> (Entry, Rc<ThumbBitmap>) {
    let bitmap = cpui::Bitmap::from_rgba(1, 1, vec![255u8; 4]).expect("bitmap");
    let image = Rc::new(ThumbBitmap {
        bitmap,
        bytes: 4,
        a11y: Vec::new(),
    });
    let entry = Entry {
        kind: ThumbKind::Doc,
        variant: Some(ThumbVariant::Doc),
        modified: None,
        state: State::Ready {
            image: Rc::clone(&image),
            retry: Some(RemoteRetry {
                rich,
                base: root.to_path_buf(),
                ready_at,
            }),
        },
        revealed_at: Some(Duration::ZERO),
        last_used: 1,
        last_stamp_at: None,
    };
    (entry, image)
}

#[test]
fn remote_retry_is_throttled_until_ready_at() {
    // 审计 45·12：退避等待期内不重栅格化（不再每帧吃满 RASTER_BUDGET）。
    let root = temp_root("retry-throttle");
    let path = root.join("doc.md");
    std::fs::write(&path, "# Title\n\nBody\n").expect("write");
    let rich = aimio_markdown::document::import("# Title\n\nBody\n").expect("import");
    let start = Duration::from_secs(10);
    let (entry, image) = retry_entry(&root, rich, start + Duration::from_secs(5));
    let original = Rc::as_ptr(&image) as usize;
    let mut store = ThumbStore::default();
    store.begin_frame(start, 800.);
    store.entries.insert(path.clone(), entry);
    let setup = cpui_test::Setup::new()
        .size(320, 320)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        RetryProbe {
            store,
            path: path.clone(),
            now: start + Duration::from_secs(1),
            params: test_params(),
        },
    );
    harness.frame();
    match &harness.app.store.entries[&path].state {
        State::Ready { image, retry } => {
            assert_eq!(
                Rc::as_ptr(image) as usize,
                original,
                "retry before ready_at must not rasterize"
            );
            assert!(retry.is_some(), "retry kept for later");
        }
        other => {
            let _ = other;
            panic!("unexpected state")
        }
    }
}

#[test]
fn remote_retry_yields_to_fresh_pending_cards_then_rasterizes() {
    // 审计 45·12：retry 不优先占用未栅格化卡的预算；新卡完成后 retry 正常补图。
    let root = temp_root("retry-yield");
    let path = root.join("doc.md");
    std::fs::write(&path, "# Title\n\nBody\n").expect("write");
    let rich = aimio_markdown::document::import("# Title\n\nBody\n").expect("import");
    let start = Duration::from_secs(10);
    let (entry, image) = retry_entry(&root, rich.clone(), start + Duration::from_millis(500));
    let original = Rc::as_ptr(&image) as usize;
    let mut store = ThumbStore::default();
    store.begin_frame(start, 800.);
    store.entries.insert(path.clone(), entry);
    let other = root.join("other.md");
    store.entries.insert(
        other.clone(),
        Entry {
            kind: ThumbKind::Doc,
            variant: None,
            modified: None,
            state: State::DocPending {
                rich,
                base: root.clone(),
            },
            revealed_at: None,
            last_used: 1,
            last_stamp_at: None,
        },
    );
    let setup = cpui_test::Setup::new()
        .size(320, 320)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        RetryProbe {
            store,
            path: path.clone(),
            now: start + Duration::from_secs(1),
            params: test_params(),
        },
    );
    harness.frame();
    match &harness.app.store.entries[&path].state {
        State::Ready { image, retry } => {
            assert_eq!(
                Rc::as_ptr(image) as usize,
                original,
                "retry must yield while another card is still DocPending"
            );
            assert!(retry.is_some());
        }
        other => {
            let _ = other;
            panic!("unexpected state")
        }
    }
    harness.app.store.entries.remove(&other);
    harness.frame();
    match &harness.app.store.entries[&path].state {
        State::Ready { image, retry } => {
            assert_ne!(
                Rc::as_ptr(image) as usize,
                original,
                "retry rasterizes once fresh cards are done"
            );
            assert!(retry.is_none(), "no remote images left → retry cleared");
        }
        other => {
            let _ = other;
            panic!("unexpected state")
        }
    }
}
