use super::*;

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
fn idle_cache_expires_and_releases_aux_state() {
    let root = temp_root("idle");
    let path = root.join("doc.md");
    std::fs::write(&path, "# A\n\nbody\n").expect("write");
    let mut store = ThumbStore::default();
    assert!(store.load(&path).is_some());
    assert_eq!(store.cached_docs(), 1);
    assert!(store.total_bytes > 0, "cache tracks estimated bytes");

    // 文档空闲超过 TTL：文档条目释放，但辅助会话整体空闲未到 AUX TTL 仍保留。
    let later = Instant::now() + DOC_IDLE_TTL + Duration::from_secs(1);
    store.evict_idle(later);
    assert_eq!(store.cached_docs(), 0);
    assert_eq!(store.total_bytes, 0);
    assert!(!store.aux_cleared());

    // 整体空闲达到 AUX TTL：辅助渲染会话缓存一并释放。
    let later = Instant::now() + AUX_IDLE_TTL + Duration::from_secs(1);
    store.evict_idle(later);
    assert!(store.aux_cleared());
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn byte_budget_evicts_least_recently_used_documents() {
    let mut store = ThumbStore::default();
    let now = Instant::now();
    store.last_activity = Some(now);
    let half = MAX_BYTES / 2;
    for index in 0..3 {
        store.docs.insert(
            PathBuf::from(format!("d{index}.md")),
            CachedDoc {
                modified: None,
                doc: None,
                last_used: index,
                last_used_at: now,
                bytes: half,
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

#[test]
fn document_cache_survives_repeated_loads_and_evicts_oldest() {
    let root = temp_root("cache");
    let path = root.join("doc.md");
    std::fs::write(&path, "# A\n\nbody\n").expect("write");
    let mut store = ThumbStore::default();
    let first = store.load(&path).expect("first parse");
    let second = store.load(&path).expect("cache hit");
    assert!(Rc::ptr_eq(&first, &second), "same mtime reuses parsed doc");
    for index in 0..=MAX_DOCS {
        let p = root.join(format!("d{index}.md"));
        std::fs::write(&p, "# D\n\nbody\n").expect("write");
        store.load(&p);
    }
    assert!(store.docs.len() <= MAX_DOCS, "cache stays bounded");
    assert_eq!(store.cached_docs(), MAX_DOCS);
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
    harness.settle();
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
    let rect = harness.get(cpui_test::Role::Button, "doc").rect();
    harness.click_at((rect.x + rect.w / 2., rect.y + rect.h * 0.45));
    harness.settle();
    assert!(matches!(
        harness.app.main_view,
        crate::app::MainView::Document
    ));
    std::fs::remove_dir_all(&root).ok();
}
