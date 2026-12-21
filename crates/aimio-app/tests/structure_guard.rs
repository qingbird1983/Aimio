//! Phase-12 M2c 结构守卫初版（app 侧）：覆盖层只消费核心 `Scene`/`query`，不自绘块外观、
//! 不保存第二套查询/排版几何；图片绘制只在 `md_base` 的 `PaintBackend` 适配器。
//!
//! 旧 `preview/`（冻结回退路径）与 `#[cfg(test)]` 文件不在本守卫范围。

use std::fs;
use std::path::{Path, PathBuf};

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(rel: &str) -> String {
    let path = crate_root().join("src").join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn assert_absent(rel: &str, text: &str, forbidden: &[&str]) {
    for needle in forbidden {
        assert!(
            !text.contains(needle),
            "{rel} contains forbidden `{needle}` (Phase-12 M2c structure guard)"
        );
    }
}

#[test]
fn md_base_has_no_second_layout_or_query_implementation() {
    let root = crate_root().join("src/md_base");
    assert!(
        !root.join("query.rs").exists(),
        "app query module must stay deleted (core `aimio_markdown::query` owns queries)"
    );
    for name in ["mod.rs", "cache.rs", "paint.rs", "types.rs"] {
        let rel = format!("md_base/{name}");
        let text = read(&rel);
        assert_absent(
            &rel,
            &text,
            &[
                "mod query;",
                "fn hit_test(",
                "fn caret_rect(",
                "fn selection_rects(",
                "fn text_selection_rects(",
                "fn lines_between(",
                "fn word_range(",
                "fn word_range_hit(",
                "fn leaf_range_hit(",
                "fn interactive_block_at(",
                "fn outline_tops(",
                "fn jump_geometry(",
                "fn hover_block(",
                "fn hit_line(",
                "fn measure_range(",
            ],
        );
    }
}

#[test]
fn old_image_layout_and_duplicate_html_parsing_stay_deleted() {
    let core_src = crate_root().join("../aimio-markdown/src");
    for gone in [
        "typeset/html",
        "typeset/html_layout.rs",
        "typeset/html_table.rs",
    ] {
        assert!(
            !core_src.join(gone).exists(),
            "duplicate HTML/image layout module returned: {gone}"
        );
    }
    let mut files = Vec::new();
    collect_rs(&core_src, &mut files);
    for file in files {
        let rel = file
            .strip_prefix(&core_src)
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        for needle in [
            "fn layout_paragraph_with_images",
            "fn layout_mixed_paragraph",
            "fn layout_html(",
            "fn layout_image_flow",
            "fn layout_block_top",
            "typeset::html",
            "crate::typeset::html",
        ] {
            assert!(
                !text.contains(needle),
                "core src/{rel} contains retired M3 layout/HTML symbol `{needle}`"
            );
        }
    }
    let mut app_files = Vec::new();
    collect_rs(&crate_root().join("src"), &mut app_files);
    for file in app_files {
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        assert!(
            !text.contains("typeset::html"),
            "app src/{rel} still depends on deleted `typeset::html` (use semantic::html)"
        );
    }
    let semantic_html =
        fs::read_to_string(crate_root().join("../aimio-markdown/src/semantic/html/mod.rs"))
            .expect("read semantic/html/mod.rs");
    assert!(
        semantic_html.contains("pub struct HtmlCache")
            && semantic_html.contains("pub fn html_blocks"),
        "semantic::html owns the single HTML parse/cache implementation"
    );
    let app_html = read("preview/html/mod.rs");
    assert!(
        app_html.contains("semantic::html"),
        "legacy preview consumes semantic::html"
    );
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn reading_and_thumb_overlays_only_consume_core_scene_and_query() {
    let overlays = [
        "workspace/reading_base/mod.rs",
        "workspace/reading_base/overlay.rs",
        "gallery/thumb/base_render.rs",
    ];
    for rel in overlays {
        let text = read(rel);
        assert_absent(
            rel,
            &text,
            &[
                "Item::",
                "MediaHandle",
                "downcast::<",
                "ImageContent",
                "draw_image",
                "draw_static",
                "item_static",
                "svg::paint",
                "paint_doc",
            ],
        );
    }
    // 阅读/缩略图入口经核心 Scene 与 PaintBackend；覆盖层经 scene.hits/a11y 与 core query。
    let reading = read("workspace/reading_base/mod.rs");
    assert!(reading.contains("md_base::scene("));
    assert!(reading.contains("PaintBackend::paint("));
    assert!(reading.contains("OutlineMap"));
    let overlay = read("workspace/reading_base/overlay.rs");
    assert!(overlay.contains("scene.hits"));
    assert!(overlay.contains("scene.a11y"));
    assert!(overlay.contains("aimio_markdown::query") || overlay.contains("query::"));
    assert_absent(
        "workspace/reading_base/overlay.rs",
        &overlay,
        &[
            "fn word_range",
            "fn leaf_range_hit",
            "fn word_range_hit",
            "fn on_control",
            "block.scrolls",
            "block.leaves",
            ".items",
        ],
    );
    let overlay_mod = read("workspace/reading_base/mod.rs");
    assert_absent(
        "workspace/reading_base/mod.rs",
        &overlay_mod,
        &[
            "fn interactive_kind",
            "fn word_range(",
            "fn hover_block(",
            "fn word_range_hit(",
            "fn leaf_range_hit(",
        ],
    );
    let thumb = read("gallery/thumb/base_render.rs");
    assert!(thumb.contains("md_base::scene("));
    assert!(thumb.contains("md_base::CpuiPaint"));
    assert!(thumb.contains("scene.a11y"));
    let translate = read("translate/translate_base.rs");
    assert_absent(
        "translate/translate_base.rs",
        &translate,
        &["Item::", "paint_doc", "md_base::query"],
    );
    assert!(!Path::new(&crate_root().join("src/md_base/query.rs")).exists());
}
