use super::*;
use aimio_gallery::PREFIX_BYTES;
use std::collections::HashSet;
use std::time::Instant;

#[cfg(test)]
impl ThumbStore {
    /// 后台结果落地（测试用/兼容入口）。
    pub(super) fn insert_prefetched(
        &mut self,
        path: PathBuf,
        modified: Option<SystemTime>,
        parsed: Option<(aimio_markdown::parse::Document, PathBuf)>,
        now: Duration,
    ) {
        let rich = parsed.and_then(|(doc, base)| {
            if doc.blocks().is_empty() {
                return None;
            }
            build_thumb_rich(&doc).map(|rich| (rich, base))
        });
        self.insert_prefetched_rich(path, modified, rich, now);
    }

    pub(crate) fn cached_docs(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| entry.kind == ThumbKind::Doc)
            .count()
    }

    pub(crate) fn cached_bytes(&self) -> usize {
        self.total_bytes
    }

    pub(crate) fn task_count(&self) -> usize {
        self.prefetch.tasks.len()
    }

    pub(crate) fn cached_paths(&self) -> HashSet<PathBuf> {
        self.entries.keys().cloned().collect()
    }
}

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

/// 等后台缩略解析落地并让淡入在虚拟时钟上走完（Harness `settle` 会推进 repaint）。
fn load_ready(harness: &mut cpui_test::Harness<crate::app::App>) {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        harness.frame();
        let cached = harness.app.gallery_thumbs.borrow().cached_docs();
        if cached > 0 || Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    harness.settle();
}

#[test]
fn resize_mode_holds_thumbs_then_settles_after_delay() {
    let mut store = ThumbStore::default();
    let start = Duration::from_secs(1);
    assert!(store.begin_frame(start, 800.).is_none());
    assert!(!store.is_resizing());

    // 体宽变化 → 进入冻结缩放，并预约停止后的稳定帧。
    let moved = start + Duration::from_millis(16);
    let wait = store
        .begin_frame(moved, 900.)
        .expect("resize schedules a settle wake");
    assert!(wait > Duration::ZERO);
    assert!(store.is_resizing());

    // 持续拖动：每次体宽变化都重置稳定计时。
    let dragged = moved + Duration::from_millis(60);
    assert!(store.begin_frame(dragged, 950.).is_some());
    assert!(store.is_resizing());
    assert!(
        store
            .begin_frame(dragged + Duration::from_millis(119), 950.)
            .is_some()
    );
    assert!(store.is_resizing());

    // 停止超过稳定窗口：解除冻结，开始按新尺寸逐批重排。
    assert!(
        store
            .begin_frame(dragged + Duration::from_millis(121), 950.)
            .is_none()
    );
    assert!(!store.is_resizing());
}

#[test]
fn empty_or_missing_documents_are_rejected() {
    let root = temp_root("empty");
    let empty = root.join("empty.md");
    std::fs::write(&empty, "\u{feff}  \n").expect("write");
    let (doc, base) = parse_document(&empty).expect("empty parses");
    assert!(doc.blocks().is_empty());
    assert_eq!(base, root);
    assert!(parse_document(&root.join("missing.md")).is_none());
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn prefix_parse_truncates_on_a_utf8_boundary() {
    let root = temp_root("prefix");
    let path = root.join("long.md");
    // 让 64KiB 截断点落在三字节汉字的第一个字节上；解析应成功且只保留合法前缀。
    let mut text = String::from("# 中文标题\n\n正文\n\n");
    let pad = PREFIX_BYTES - text.len() - 1;
    text.push_str(&"a".repeat(pad));
    text.push('中');
    text.push_str("之后正文\n");
    std::fs::write(&path, text).expect("write");
    let (doc, _) = parse_document(&path).expect("prefix parses");
    assert!(doc.source().len() < PREFIX_BYTES);
    assert!(doc.source().starts_with("# 中文标题"));
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn long_document_thumbnail_keeps_only_first_screen_prefix() {
    let root = temp_root("preview");
    let path = root.join("long.md");
    let mut text = String::from("# 首页标题\n\n");
    for index in 0..2000 {
        text.push_str(&format!("第 {index} 段正文内容，用于撑长文档。\n\n"));
    }
    std::fs::write(&path, &text).expect("write");
    let (doc, _) = parse_document(&path).expect("long doc preview parses");
    assert!(
        doc.source().len() < 4096,
        "kept only first-screen slice: {}",
        doc.source().len()
    );
    assert!(doc.source().starts_with("# 首页标题"));
    assert!(
        doc.source().contains("第 50 段"),
        "first-screen slice keeps downward margin, got {} bytes",
        doc.source().len()
    );
    assert!(
        !doc.source().contains("第 100 段"),
        "slice still stops near the first screen, got {} bytes",
        doc.source().len()
    );
    assert!(
        !doc.source().contains("第 1999 段"),
        "far tail of long document is not retained in thumbnail cache"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn only_current_dir_paths_are_kept_and_empty_parse_is_a_failed_entry() {
    let root = temp_root("retain");
    let a = root.join("a.md");
    let b = root.join("b.md");
    std::fs::write(&a, "# A\n\nbody\n").expect("write");
    std::fs::write(&b, "# B\n\nbody\n").expect("write");
    let modified = std::fs::metadata(&a).and_then(|m| m.modified()).ok();
    let mut store = ThumbStore::default();
    store.insert_prefetched(a.clone(), modified, parse_document(&a), Duration::ZERO);
    store.insert_prefetched(
        b.clone(),
        modified,
        parse_document(&root.join("missing.md")),
        Duration::ZERO,
    );
    assert_eq!(store.cached_docs(), 2);
    assert_eq!(
        store.total_bytes, 0,
        "pending documents hold no bitmap bytes"
    );
    // 解析失败也落条目（DocFailed），避免对不可读文档逐帧重试。
    assert!(matches!(
        store.entries.get(&b).map(|entry| &entry.state),
        Some(State::DocFailed)
    ));

    store.retain_docs(std::slice::from_ref(&a));
    assert_eq!(store.cached_docs(), 1);
    assert!(store.entries.contains_key(&a));
    assert!(!store.entries.contains_key(&b));
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn parsed_document_waits_for_rasterization_without_bitmap_bytes() {
    let root = temp_root("estimate");
    let path = root.join("doc.md");
    std::fs::write(&path, "# A\n\nbody text\n").expect("write");
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let parsed = parse_document(&path);
    let mut store = ThumbStore::default();
    store.insert_prefetched(path.clone(), modified, parsed, Duration::ZERO);
    let entry = store.entries.get(&path).expect("cached entry");
    assert_eq!(entry.kind, ThumbKind::Doc);
    assert!(
        matches!(&entry.state, State::DocPending { rich, .. } if !rich.blocks.is_empty()),
        "parsed document waits in low-cost pending state before offscreen raster"
    );
    assert_eq!(store.total_bytes, 0, "no bitmap bytes before rasterization");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn clear_all_drops_document_and_aux_caches_and_cancels_tasks() {
    let root = temp_root("clear");
    let path = root.join("doc.md");
    std::fs::write(&path, "# A\n\nbody\n").expect("write");
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut store = ThumbStore::default();
    store.insert_prefetched(
        path.clone(),
        modified,
        parse_document(&path),
        Duration::ZERO,
    );
    store.prefetch.tasks = vec![path.clone()];
    store.prefetch.key = Some((Some(root.clone()), 1));
    assert_eq!(store.cached_docs(), 1);
    store.total_bytes = 123; // 模拟已就绪位图字节：clear 必须归零

    let generation_before = store
        .prefetch
        .generation
        .load(std::sync::atomic::Ordering::Relaxed);
    store.clear_all();
    assert_eq!(store.cached_docs(), 0);
    assert_eq!(store.total_bytes, 0);
    assert!(store.prefetch.tasks.is_empty());
    assert!(store.prefetch.key.is_none());
    assert!(store.prefetch.rx.is_none());
    assert!(
        store
            .prefetch
            .generation
            .load(std::sync::atomic::Ordering::Relaxed)
            > generation_before,
        "clear must cancel in-flight generation"
    );
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn stale_marks_only_remove_entries_whose_snapshot_is_still_current() {
    let root = temp_root("stale");
    let a = root.join("a.md");
    let b = root.join("b.md");
    std::fs::write(&a, "# A\n").expect("write");
    std::fs::write(&b, "# B\n").expect("write");
    let modified_a = std::fs::metadata(&a).and_then(|m| m.modified()).ok();
    let modified_b = std::fs::metadata(&b).and_then(|m| m.modified()).ok();
    let mut store = ThumbStore::default();
    store.insert_prefetched(a.clone(), modified_a, parse_document(&a), Duration::ZERO);
    store.insert_prefetched(b.clone(), modified_b, parse_document(&b), Duration::ZERO);
    // a 的旧值匹配 → 移除；b 的标记是过期快照（None != Some）→ 保留。
    store.apply_stale_marks(vec![(a.clone(), modified_a), (b.clone(), None)]);
    assert!(!store.cached_paths().contains(&a));
    assert!(store.cached_paths().contains(&b));
    std::fs::remove_dir_all(&root).ok();
}

struct FadeProbe {
    store: ThumbStore,
    path: PathBuf,
    animate: bool,
}

impl cpui::App for FadeProbe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        let params = ThumbParams {
            style: crate::preview::document_theme::ReadingStyle::new(false, 16, 1.625),
            column: 820.,
        };
        let now = ui.elapsed();
        let area = Rect::new(10., 10., 200., 240.);
        let _ = self.store.render(
            ui,
            &self.path,
            area,
            &params,
            now,
            self.animate,
            false,
            None,
        );
    }
}

fn fade_harness(root: &Path, animate: bool) -> (cpui_test::Harness<FadeProbe>, PathBuf) {
    let path = root.join("doc.md");
    std::fs::write(&path, "# A\n\nbody text\n\n- item\n").expect("write");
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
        .motion(true)
        .fonts(crate::preview::fonts::document_fonts());
    let harness = cpui_test::Harness::with(
        setup,
        FadeProbe {
            store,
            path: path.clone(),
            animate,
        },
    );
    (harness, path)
}

#[test]
fn missing_thumbnail_renders_skeleton_without_scheduling_animation_frames() {
    let root = temp_root("skeleton");
    let path = root.join("pending.md");
    let setup = cpui_test::Setup::new().size(320, 320).motion(true);
    let harness = cpui_test::Harness::with(
        setup,
        FadeProbe {
            store: ThumbStore::default(),
            path: path.clone(),
            animate: true,
        },
    );
    let mut harness = harness;
    let output = harness.frame();
    assert!(
        !output.repaint,
        "loading skeleton must request no animation frames"
    );
    assert_eq!(harness.app.store.cached_docs(), 0);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn ready_thumbnail_fades_in_over_reveal_window_and_respects_reduce_motion() {
    let root = temp_root("fade");
    let (mut harness, _) = fade_harness(&root, true);
    let output = harness.frame();
    assert!(output.repaint, "progress 0 must keep animating");
    let output = harness.advance(Duration::from_millis(90));
    assert!(output.repaint, "still fading mid-window");
    let output = harness.advance(Duration::from_millis(200));
    assert!(!output.repaint, "fade completes after the reveal window");
    drop(harness);

    // reduce_motion / 无动效：直接显示，不请求动画帧。
    let (mut harness, _) = fade_harness(&root, false);
    let output = harness.frame();
    assert!(
        !output.repaint,
        "reduce_motion shows the ready thumbnail immediately"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 缩略内位图（HTML img / Markdown 图片）不得拦截卡片点击：点图片区域仍打开文档。
#[test]
fn thumbnail_image_area_still_clicks_open_the_document() {
    let root = temp_root("img-click");
    let rgba = [255u8, 0, 0, 255].repeat(16);
    let png = cpui_render::png::encode(4, 4, &rgba);
    std::fs::write(root.join("dot.png"), png).expect("png");
    let doc_path = root.join("doc.md");
    std::fs::write(
        &doc_path,
        "<p align=\"center\"><img src=\"dot.png\" width=\"400\" alt=\"dot\"></p>\n\n正文\n",
    )
    .expect("doc");
    let setup = cpui_test::Setup::new()
        .size(1100, 800)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.settle();
    load_ready(&mut harness);
    let rect = harness.get(cpui_test::Role::Button, "doc").rect();
    harness.click_at((rect.x + rect.w / 2., rect.y + rect.h * 0.45));
    harness.settle();
    assert!(
        matches!(harness.app.main_view, crate::app::MainView::Document),
        "clicking an image in the thumbnail must open the document"
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 审计 16·8：首块是无界长代码块时，缩略只声明预算内行（24 行）——
/// 顶层裁剪管不到块内，此前 500 行代码卡会声明全部行、高度失控。
#[test]
fn thumbnail_caps_the_first_huge_code_block() {
    let root = temp_root("huge-code");
    let body = format!(
        "```rust
{}
```
",
        "let x = 1;
"
        .repeat(500)
    );
    let doc_path = root.join("doc.md");
    std::fs::write(&doc_path, body).expect("doc");
    let setup = cpui_test::Setup::new()
        .size(1100, 800)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.settle();
    load_ready(&mut harness);
    let rect = harness.get(cpui_test::Role::Button, "doc").rect();
    // 24 行 × ~18px 行高 ≈ 440px；500 行全量声明会是 ~9000px。
    assert!(
        rect.h < 1600.,
        "thumbnail card must stay bounded, got height {}",
        rect.h
    );
    std::fs::remove_dir_all(&root).ok();
}

/// 缩略内 SVG 画布/链接/文本全部不抢命中，点击仍落在卡片并打开文档。
#[test]
fn thumbnail_content_is_static_and_clicks_open_the_document() {
    let root = temp_root("click");
    std::fs::write(
        root.join("dot.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"><rect width="400" height="300" fill="#f00"/></svg>"##,
    )
    .expect("svg");
    let text = format!("![dot](dot.svg)\n\n{}\n", "[链接](#anchor) ".repeat(40));
    let doc_path = root.join("doc.md");
    std::fs::write(&doc_path, text).expect("doc");
    let setup = cpui_test::Setup::new()
        .size(1100, 800)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
    );
    crate::boot_offscreen::wait_idle(&mut harness, 30_000);
    harness.settle();
    load_ready(&mut harness);
    let rect = harness.get(cpui_test::Role::Button, "doc").rect();
    harness.click_at((rect.x + rect.w / 2., rect.y + rect.h * 0.45));
    harness.settle();
    assert!(matches!(
        harness.app.main_view,
        crate::app::MainView::Document
    ));
    std::fs::remove_dir_all(&root).ok();
}

struct RemoteThumbProbe {
    store: ThumbStore,
    remote: crate::md_base::remote::RemoteImages,
    path: PathBuf,
}

impl cpui::App for RemoteThumbProbe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        let params = ThumbParams {
            style: crate::preview::document_theme::ReadingStyle::new(false, 16, 1.625),
            column: 820.,
        };
        let now = ui.elapsed();
        let area = Rect::new(10., 10., 220., 260.);
        let mut remote = std::mem::take(&mut self.remote);
        let _ = self.store.render(
            ui,
            &self.path,
            area,
            &params,
            now,
            false,
            false,
            Some(&mut remote),
        );
        self.remote = remote;
    }
}

/// 缩略图首页的远程徽标：从本地 `cache/remote-images` 磁盘缓存读入、按缩略显示尺寸解码并
/// 注入本缩略文档缓存，重排后绘制出来（之前缩略排版不消费 `remote_wanted`，徽标永远不显示）。
#[test]
fn remote_badge_loads_from_disk_cache_and_paints_in_thumbnail() {
    let root = temp_root("remote-badge");
    let url = "https://img.example.test/badge.svg";
    let cache_root = root.join("cache_root");
    let cache_file = aimio_update::remote_image_cache_path(&cache_root, url);
    std::fs::create_dir_all(cache_file.parent().expect("cache dir")).expect("cache dir");
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="28"><rect width="480" height="28" fill="#ff0000"/></svg>"##;
    std::fs::write(&cache_file, svg).expect("cache image");
    let path = root.join("doc.md");
    std::fs::write(
        &path,
        format!(
            "# Repo\n\n<img src=\"{url}\" width=\"480\" height=\"28\" alt=\"Badge\">\n\n正文段落\n"
        ),
    )
    .expect("doc");
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut store = ThumbStore::default();
    store.insert_prefetched(
        path.clone(),
        modified,
        parse_document(&path),
        Duration::ZERO,
    );
    let mut remote = crate::md_base::remote::RemoteImages::default();
    remote.configure(None, Some(cache_root.clone()));
    let setup = cpui_test::Setup::new()
        .size(320, 320)
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        RemoteThumbProbe {
            store,
            remote,
            path: path.clone(),
        },
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut red_pixels = 0usize;
    while Instant::now() < deadline {
        harness.advance(Duration::from_millis(5));
        let snapshot = harness.snapshot();
        red_pixels = snapshot
            .pixels
            .iter()
            .filter(|&&pixel| {
                let pixel = pixel & 0x00ff_ffff;
                let (r, g, b) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
                r > 150 && r > g + 40 && r > b + 40
            })
            .count();
        if red_pixels > 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        red_pixels > 0,
        "cached remote badge must paint in the thumbnail after injection"
    );
    let _ = std::fs::remove_dir_all(&root);
}
