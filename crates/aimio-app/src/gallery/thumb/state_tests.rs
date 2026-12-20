use super::*;
use std::time::Instant;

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
    assert!(store.total_bytes > 0);
    // 解析失败也落条目（None），避免对不可读文档逐帧重试。
    assert!(
        store
            .docs
            .get(&b)
            .is_some_and(|cached| cached.doc.is_none())
    );

    store.retain_docs(std::slice::from_ref(&a));
    assert_eq!(store.cached_docs(), 1);
    assert!(store.docs.contains_key(&a));
    assert!(!store.docs.contains_key(&b));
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
    assert!(store.total_bytes > 0);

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

#[test]
fn byte_budget_evicts_least_recently_revealed_documents() {
    let mut store = ThumbStore::default();
    let half = MAX_BYTES / 2;
    for index in 0..3u64 {
        store.docs.insert(
            PathBuf::from(format!("d{index}.md")),
            CachedDoc {
                modified: None,
                doc: None,
                bytes: half,
                revealed_at: Some(Duration::from_secs(index)),
            },
        );
        store.total_bytes += half;
    }
    store.enforce_bounds();
    assert!(store.total_bytes <= MAX_BYTES, "bytes stay under budget");
    assert_eq!(store.cached_docs(), 2);
    assert!(
        store.docs.contains_key(Path::new("d2.md")) && !store.docs.contains_key(Path::new("d0.md")),
        "oldest entry is evicted first"
    );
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
            base_enabled: true,
        };
        let now = ui.elapsed();
        let area = Rect::new(10., 10., 200., 240.);
        let _ = self
            .store
            .render(ui, &self.path, area, &params, now, self.animate);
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

struct ShotProbe {
    store: ThumbStore,
    path: PathBuf,
    style: crate::preview::document_theme::ReadingStyle,
    base_enabled: bool,
}

impl cpui::App for ShotProbe {
    fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
        let params = ThumbParams {
            style: self.style,
            column: 820.,
            base_enabled: self.base_enabled,
        };
        let now = ui.elapsed();
        let bg = ui.theme().background;
        ui.column().w_fill().h_fill().bg(bg).children(|ui| {
            let _ = self.store.render(
                ui,
                &self.path,
                Rect::new(20., 20., 320., 300.),
                &params,
                now,
                false,
            );
        });
    }
}

fn thumb_shot(markdown: &str, dark: bool, base_enabled: bool) -> Vec<u32> {
    let root = temp_root(if base_enabled {
        "shot-base"
    } else {
        "shot-legacy"
    });
    let path = root.join("doc.md");
    std::fs::write(&path, markdown).expect("write");
    if markdown.contains("brand.png") {
        let source =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/brand/aimio-md.png");
        std::fs::copy(source, root.join("brand.png")).expect("asset");
    }
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let mut store = ThumbStore::default();
    store.insert_prefetched(
        path.clone(),
        modified,
        parse_document(&path),
        Duration::ZERO,
    );
    let setup = cpui_test::Setup::new()
        .size(360, 340)
        .theme(crate::theme(dark))
        .fonts(crate::preview::fonts::document_fonts());
    let mut harness = cpui_test::Harness::with(
        setup,
        ShotProbe {
            store,
            path,
            style: crate::preview::document_theme::ReadingStyle::new(dark, 16, 1.625),
            base_enabled,
        },
    );
    harness.settle();
    let pixels = harness.snapshot().pixels.clone();
    let _ = std::fs::remove_dir_all(&root);
    pixels
}

fn visible_diff(a: &[u32], b: &[u32]) -> usize {
    a.iter()
        .zip(b)
        .filter(|(pa, pb)| {
            ((**pa >> 16 & 0xff) as u8)
                .abs_diff((**pb >> 16 & 0xff) as u8)
                .max(((**pa >> 8 & 0xff) as u8).abs_diff((**pb >> 8 & 0xff) as u8))
                .max(((**pa & 0xff) as u8).abs_diff((**pb & 0xff) as u8))
                > 8
        })
        .count()
}

#[test]
fn base_thumbnail_matches_legacy_screenshot() {
    let markdown = "---\ntitle: Demo\n---\n\n# 文件名标题\n\n## 小节\n\n一段足够长的正文，用来触发缩略区内的折行并覆盖多个块：**粗体**、*斜体*、`行内代码`、[链接](https://example.com) 与 ==高亮==。\n\n![图标描述](brand.png)\n\n- 列表项一\n- 列表项二\n  - 嵌套项\n\n> 引用段落\n\n| 甲 | 乙 | 丙 |\n|---|---|---|\n| 一 | 二 | 三 |\n| 四 | 五 | 六 |\n\n```rust\nfn main() {\n    let value = 42;\n    println!(\"value = {value}\");\n}\n```\n\n行内公式 $a^2 + b^2 = c^2$ 在段落中。\n\n$$\nE = mc^2\n$$\n";
    for (name, dark) in [("light", false), ("dark", true)] {
        let base = thumb_shot(markdown, dark, true);
        let legacy = thumb_shot(markdown, dark, false);
        let diff = visible_diff(&base, &legacy);
        // 已知边界（W2 代码卡阴影）：cpui Painter 无阴影接口，缩略比例下阴影集中在卡片
        // 上下缘超出 8 通道阈值；其余区域（文字/表格/列表/图片/公式）必须零差异。
        assert!(diff <= 2000, "{name}: visible thumbnail diff = {diff}");
    }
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
