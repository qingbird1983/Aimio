use super::*;

/// 审计 13·22:切文档清空会话缓存——Ready 位图(App 级只增不减会让内存随
/// 浏览单调增长)必须在文档切换点整体释放。
#[test]
fn clear_drops_all_entries() {
    let mut remote = RemoteImages::default();
    remote.entries.insert(
        "https://example.com/a.png".to_owned(),
        Entry::Failed("stub".to_owned()),
    );
    remote.entries.insert(
        "https://example.com/b.png".to_owned(),
        Entry::Failed("stub".to_owned()),
    );
    remote.configure(None, None);
    remote.pruned_for = None;
    remote.clear();
    assert!(remote.entries.is_empty(), "session entries must be dropped");
}

/// Phase-7 A7：缩略静态模式未缓存的远程图直接占位，不起下载线程不联网。
#[test]
fn still_frames_show_cached_only_without_starting_downloads() {
    struct Probe {
        remote: RemoteImages,
        lightbox: Lightbox,
        player: GifPlayer,
        colors: ReadingStyle,
        url: String,
    }
    impl cpui::App for Probe {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            crate::preview::md_image::remote::render(
                ui,
                &self.url,
                "alt",
                &self.colors,
                &mut self.remote,
                ImageOptions {
                    max_width: None,
                    caption: true,
                    compact: false,
                    available: None,
                },
                &mut self.lightbox,
                &mut self.player,
            );
        }
    }
    let root = std::env::temp_dir().join(format!(
        "aimio-thumb-offline-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).expect("temp dir");
    let url = "https://example.invalid/never-download.png".to_owned();
    let mut app = Probe {
        remote: RemoteImages::default(),
        lightbox: Lightbox::default(),
        player: GifPlayer::default(),
        colors: ReadingStyle::new(false, 16, 1.625),
        url: url.clone(),
    };
    app.colors.still = true;
    app.remote.configure(None, Some(root.clone()));
    let mut harness = cpui_test::Harness::with(cpui_test::Setup::new().size(400, 300), app);
    harness.settle();
    assert!(
        matches!(harness.app.remote.entries.get(&url), Some(Entry::Failed(_))),
        "still mode must fail-closed offline instead of spawning a download"
    );
    let leaked: Vec<_> = std::fs::read_dir(&root).expect("read cache").collect();
    assert!(leaked.is_empty(), "still mode must not write cache files");
    std::fs::remove_dir_all(&root).ok();
}

fn tiny_content(bytes: usize) -> ImageContent {
    // 名义字节数 = bytes：宽 bytes/4 个像素 × 4 字节/像素（测试值均为 4 的倍数）。
    let bitmap =
        cpui::Bitmap::from_rgba((bytes / 4) as u32, 1, vec![255u8; bytes]).expect("bitmap");
    ImageContent::Bitmap(crate::preview::md_image::Raster::new(bitmap))
}

/// 审计 16·1：预算超限时按最近使用淘汰旧 Ready 条目——App 级会话不再随
/// 浏览广度单调增长（ThumbStore 常驻、无 clear 时机，预算是唯一闸门）。
#[test]
fn budget_evicts_oldest_ready_entries() {
    let mut remote = RemoteImages::default();
    remote.insert_ready_with_budget("a", tiny_content(8), 100, 16);
    remote.insert_ready_with_budget("b", tiny_content(8), 100, 16);
    assert_eq!(remote.entries.len(), 2);
    // 刷新 a 的使用时间，让 b 成为最旧。
    remote.tick += 1;
    if let Some(Entry::Ready(ready)) = remote.entries.get_mut("a") {
        ready.tick = remote.tick;
    }
    remote.insert_ready_with_budget("c", tiny_content(8), 100, 16);
    assert!(
        !remote.entries.contains_key("b"),
        "oldest entry must be evicted when the budget is full"
    );
    assert_eq!(remote.bytes, 16, "tracked bytes follow the surviving set");
}

/// 审计 16·1 / 23·2：单张超预算的大图进 oversized 表——磁盘缓存命中仍解码一次
/// 后常驻，不得每帧重读重解码；多张超预算图并存不互相覆盖。
#[test]
fn oversized_image_gets_its_own_slot() {
    let mut remote = RemoteImages::default();
    remote.insert_ready_with_budget("big", tiny_content(32), 100, 16);
    assert!(
        matches!(remote.oversized.get("big"), Some(entry) if entry.bytes == 32),
        "oversized content lives in its own entry"
    );
    assert_eq!(remote.bytes, 0);
    // 再次插入同 URL（模拟下帧缓存命中重走插入路径）不复制第二份。
    remote.insert_ready_with_budget("big", tiny_content(32), 100, 16);
    assert_eq!(
        remote
            .oversized
            .get("big")
            .map(|entry| entry.content.bytes()),
        Some(32)
    );
    remote.insert_ready_with_budget("second", tiny_content(32), 100, 16);
    assert_eq!(
        remote.oversized.len(),
        2,
        "two oversized images must coexist instead of overwriting one slot"
    );
}

/// 审计 20·4：先按窄宽度解码，显示变宽后从磁盘缓存重解码升级到更大像素。
#[test]
fn remote_image_upgrades_when_display_width_grows() {
    struct Probe {
        remote: RemoteImages,
        lightbox: Lightbox,
        player: GifPlayer,
        colors: ReadingStyle,
        url: String,
        width: f32,
    }
    impl cpui::App for Probe {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            render(
                ui,
                &self.url,
                "alt",
                &self.colors,
                &mut self.remote,
                ImageOptions {
                    max_width: Some(self.width),
                    caption: false,
                    compact: false,
                    available: None,
                },
                &mut self.lightbox,
                &mut self.player,
            );
        }
    }
    let root = std::env::temp_dir().join(format!(
        "aimio-remote-upgrade-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    let url = "https://example.invalid/hero.png".to_owned();
    let cache_path = aimio_update::remote_image_cache_path(&root, &url);
    if let Some(parent) = cache_path.parent() {
        std::fs::create_dir_all(parent).expect("cache dir");
    }
    let rgba = [200u8, 100, 50, 255].repeat(240 * 80);
    let png = cpui_render::png::encode(240, 80, &rgba);
    std::fs::write(&cache_path, png).expect("cache png");

    let mut probe = Probe {
        remote: RemoteImages::default(),
        lightbox: Lightbox::default(),
        player: GifPlayer::default(),
        colors: ReadingStyle::new(false, 16, 1.625),
        url: url.clone(),
        width: 60.0,
    };
    probe.remote.configure(None, Some(root.clone()));
    let mut harness = cpui_test::Harness::with(cpui_test::Setup::new().size(320, 240), probe);
    harness.settle();
    let first = match harness.app.remote.entries.get(&url) {
        Some(Entry::Ready(ready)) => {
            let ImageContent::Bitmap(raster) = &ready.content else {
                panic!("expected bitmap");
            };
            (ready.px, raster.bitmap().size().0)
        }
        Some(Entry::Failed(reason)) => panic!("first render failed: {reason}"),
        Some(Entry::Pending(_)) => panic!("first render pending"),
        None => panic!("first render missing entry"),
    };
    harness.app.width = 180.0;
    harness.settle();
    let second = match harness.app.remote.entries.get(&url) {
        Some(Entry::Ready(ready)) => {
            let ImageContent::Bitmap(raster) = &ready.content else {
                panic!("expected bitmap");
            };
            (ready.px, raster.bitmap().size().0)
        }
        _ => panic!("upgraded entry missing"),
    };
    assert!(
        second.0 > first.0 && second.1 > first.1,
        "wider display must re-decode a larger bitmap: {first:?} -> {second:?}"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 审计 23·2：同帧渲染两张超预算远程图，各自常驻 oversized 表；磁盘缓存删除后
/// 仍从内存中的 oversized 内容绘制，不因单槽覆盖降级为失败/重新读盘。
#[test]
fn two_oversized_remote_images_render_from_memory_across_frames() {
    struct Probe {
        remote: RemoteImages,
        lightbox: Lightbox,
        player: GifPlayer,
        colors: ReadingStyle,
        urls: Vec<String>,
    }
    impl cpui::App for Probe {
        fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
            for url in &self.urls {
                render(
                    ui,
                    url,
                    "alt",
                    &self.colors,
                    &mut self.remote,
                    ImageOptions {
                        max_width: None,
                        caption: false,
                        compact: false,
                        available: None,
                    },
                    &mut self.lightbox,
                    &mut self.player,
                );
            }
        }
    }
    let root = std::env::temp_dir().join(format!(
        "aimio-remote-oversized-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));
    let urls = vec![
        "https://example.invalid/one.png".to_owned(),
        "https://example.invalid/two.png".to_owned(),
    ];
    let png = cpui_render::png::encode(2, 1, &[10, 20, 30, 255, 40, 50, 60, 255]);
    for url in &urls {
        let path = aimio_update::remote_image_cache_path(&root, url);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("cache dir");
        std::fs::write(&path, &png).expect("cache png");
    }
    let mut probe = Probe {
        remote: RemoteImages::default(),
        lightbox: Lightbox::default(),
        player: GifPlayer::default(),
        colors: ReadingStyle::new(false, 16, 1.625),
        urls: urls.clone(),
    };
    // 解码后 2x1 位图 = 8 字节，预算设 4 使其进入 oversized。
    probe.remote.budget = 4;
    probe.colors.still = true;
    probe.remote.configure(None, Some(root.clone()));
    let mut harness = cpui_test::Harness::with(cpui_test::Setup::new().size(400, 300), probe);
    harness.settle();
    assert_eq!(
        harness.app.remote.oversized.len(),
        2,
        "both oversized images must be cached after one frame"
    );
    for url in &urls {
        let _ = std::fs::remove_file(aimio_update::remote_image_cache_path(&root, url));
    }
    harness.settle();
    assert!(
        urls.iter()
            .all(|url| harness.app.remote.oversized.contains_key(url)),
        "both oversized images must stay resident without re-reading disk"
    );
    assert!(
        harness.app.remote.entries.is_empty(),
        "neither image should fall back to a failed placeholder: {:?}",
        harness.app.remote.entries.keys().collect::<Vec<_>>()
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 审计 16·13：在飞线程达到上限时不再 admit 新下载，有空位后恢复。
#[test]
fn inflight_cap_blocks_new_downloads() {
    let mut remote = RemoteImages::default();
    remote
        .inflight
        .store(REMOTE_IMAGE_MAX_INFLIGHT, Ordering::SeqCst);
    assert!(!remote.admit_download(), "full inflight must block");
    remote
        .inflight
        .store(REMOTE_IMAGE_MAX_INFLIGHT - 1, Ordering::SeqCst);
    assert!(remote.admit_download(), "a free slot admits a download");
}
