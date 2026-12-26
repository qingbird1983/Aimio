//! Phase-23 结构守卫（ADR-0023）：单一活文档、预览唯一基准、统一视口、
//! 译文结构投影与分栏锚点同步的旧链路不得回潮。

use std::fs;
use std::path::{Path, PathBuf};

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read_app(rel: &str) -> String {
    let path = crate_root().join("src").join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn read_repo(rel: &str) -> String {
    let path = crate_root().join("../..").join(rel);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn collect_app_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .expect("read_dir")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_app_sources(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !name.starts_with("tests") {
                out.push(path);
            }
        }
    }
}

#[test]
fn retired_page_private_pipelines_do_not_come_back() {
    let mut files = Vec::new();
    collect_app_sources(&crate_root().join("src"), &mut files);
    for file in files {
        let rel = file
            .strip_prefix(crate_root())
            .unwrap()
            .display()
            .to_string();
        let code = fs::read_to_string(&file).expect("source");
        for needle in [
            "preview_scroll_reset",
            "preview_scroll",
            "translation_scroll",
            "translation_rows",
            "render_blocks",
            "render_blocks_for_key",
            "layout_row",
            "row_spacing",
            "estimate_row",
            "take_restore_offset",
            "rich_editor.cache",
        ] {
            assert!(
                !code.contains(needle),
                "app {rel} contains retired Phase-23 pipeline `{needle}`"
            );
        }
    }
}

#[test]
fn base_and_viewport_invariants_have_single_implementations() {
    let cache = read_repo("crates/aimio-markdown/src/typeset/cache.rs");
    assert!(
        !cache.contains("only_definitions"),
        "definitions share base geometry"
    );
    assert!(
        cache.contains("block: block.id"),
        "BlockCacheKey includes BlockId"
    );

    let layout = read_repo("crates/aimio-markdown/src/typeset/layout.rs");
    assert!(
        layout.contains("LayoutFamily::Definition { raw }")
            && layout.contains("layout_editable_source"),
        "Definition source box is laid on the shared base in every page mode"
    );

    let scroll_sync = read_app("workspace/scroll_sync.rs");
    assert!(!scroll_sync.contains("progress()") && !scroll_sync.contains("metrics.progress"));
    assert!(scroll_sync.contains("byte_to_anchor") && scroll_sync.contains("anchor_to_byte"));
    assert!(
        scroll_sync.contains("set_scroll_offset(&right, target.0)")
            && !scroll_sync.contains("viewport.pending_anchor = Some"),
        "split sync writes the right scroll in the same pass, not through pending_anchor"
    );
    assert!(scroll_sync.contains("editor_echo") && scroll_sync.contains("right_echo"));

    let bridge = read_app("richtext/bridge.rs");
    assert!(bridge.contains("install_parsed_rich"));
    assert!(bridge.contains("viewport.keep_anchor()"));
    assert!(!bridge.contains("scroll_to") && !bridge.contains("source_rich"));

    let viewport = read_app("workspace/doc_viewport.rs");
    assert!(viewport.contains("pending_anchor"));
    assert!(viewport.contains("query::scroll_anchor"));

    let translate = read_app("translate/translate_base.rs");
    assert!(!translate.contains("parse_rich"));
    assert!(!translate.contains("rows.join"));
    assert!(translate.contains("translation_projection"));
    let translate_view = read_app("translate/translate_view.rs");
    assert!(!translate_view.contains("estimate_row"));
    let projection = read_repo("crates/aimio-translate/src/projection.rs");
    assert!(projection.contains("semantic_hash(block)"));
    assert!(projection.contains("BlockKind::Table"));
}
