//! Phase-29 M3 守卫：旧 `RichEditor` 文档会话与第二份撤销历史已删除，不得回潮。

use std::fs;
use std::path::{Path, PathBuf};

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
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
fn retired_editor_session_and_history_stay_deleted() {
    let root = crate_root().join("src");
    assert!(
        !root.join("document/history").exists(),
        "retired document/history module returned"
    );
    let mut files = Vec::new();
    collect_rs(&root, &mut files);
    for file in files {
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        for needle in [
            "struct RichEditor",
            "pub struct History",
            "MAX_HISTORY_STEPS",
            "MAX_HISTORY_BYTES",
            "fn from_source(source: &str)",
            "fn edit_source_block(",
            "fn reload(",
            "fn undo(",
            "fn redo(",
            "fn release_editing_session(",
        ] {
            assert!(
                !code.contains(needle),
                "aimio-markdown src/{rel} contains retired editor/history symbol `{needle}` (Phase-29 M3)"
            );
        }
    }
    let document = fs::read_to_string(root.join("document/mod.rs")).expect("document/mod.rs");
    assert!(
        document.contains("pub use planner::EditPlanner;"),
        "document exports the pure planner"
    );
    assert!(
        !document.contains("RichEditor") && !document.contains("History"),
        "document must not re-export retired RichEditor/History"
    );
    let display = fs::read_to_string(root.join("typeset/display.rs")).expect("typeset/display.rs");
    assert!(
        display.contains("pub expanded: Option<BlockId>"),
        "SourceDisplay.expanded must stay single-open Option<BlockId>"
    );
    assert!(
        display.contains("pub struct MarkerTransient"),
        "MarkerTransient stays the transient reveal input"
    );
    let types = fs::read_to_string(root.join("typeset/types.rs")).expect("typeset/types.rs");
    assert!(
        types.contains("pub source_fold: Option<u16>"),
        "source card fold animation is a per-block UiState frame, not a second expanded state"
    );
    let source_box =
        fs::read_to_string(root.join("typeset/source_box.rs")).expect("typeset/source_box.rs");
    assert!(
        source_box.contains("ui.source_fold") && source_box.contains("ctx.display.is_expanded"),
        "source card layout reads fold progress and falls back to the shared SourceDisplay"
    );
}
