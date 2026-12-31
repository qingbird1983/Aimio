//! Phase-12 M1 依赖守卫：`aimio-markdown` 零 UI/cpui/aimio-app，层级单向不越界。
//!
//! 可重复检查：`cargo test -p aimio-markdown --test dependency_guard`；
//! 另以 `cargo tree -p aimio-markdown` 人工/CI 复核无 cpui/aimio-app 传递依赖。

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
fn manifest_has_no_ui_dependencies() {
    let manifest = fs::read_to_string(crate_root().join("Cargo.toml")).expect("manifest");
    let deps = manifest
        .split("[dependencies]")
        .nth(1)
        .expect("[dependencies] section");
    for forbidden in ["cpui", "aimio-app", "aimio-translate"] {
        assert!(
            !deps.contains(forbidden),
            "forbidden dependency `{forbidden}` in aimio-markdown"
        );
    }
    assert!(deps.contains("markdown"), "parse 依赖 markdown 解析库");
}

#[test]
fn source_never_imports_ui_or_app_modules() {
    let mut files = Vec::new();
    collect_rs(&crate_root().join("src"), &mut files);
    for file in files {
        let text = fs::read_to_string(&file).expect("source");
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        for forbidden in [
            "cpui::",
            "use cpui",
            "aimio_app",
            "crate::preview",
            "crate::workspace",
            "crate::translate",
        ] {
            assert!(
                !text.contains(forbidden),
                "{rel} contains forbidden `{forbidden}`"
            );
        }
    }
}

/// 迁移期门面 crate（`aimio-md` / `aimio-richtext`）已迁入 `parse`/`document` 并删除，不得重建。
#[test]
fn migrated_facade_crates_stay_deleted() {
    let crates_path = crate_root();
    let crates_dir = crates_path.parent().expect("crates dir");
    for gone in ["aimio-md", "aimio-richtext"] {
        assert!(
            !crates_dir.join(gone).exists(),
            "migrated facade crate returned to workspace: crates/{gone}"
        );
    }
}

/// Phase-18：所有逻辑 crate（后端 + CLI）manifest 与源码不得依赖/引用 UI 栈（cpui/aimio-app）。
#[test]
fn logical_crates_never_depend_on_ui_stack() {
    let crates_path = crate_root();
    let crates_dir = crates_path.parent().expect("crates dir");
    let logical = [
        "aimio-markdown",
        "aimio-workspace",
        "aimio-editor",
        "aimio-gallery",
        "aimio-platform",
        "aimio-translate",
        "aimio-config",
        "aimio-i18n",
        "aimio-update",
        "aimio-cli",
    ];
    for name in logical {
        let dir = crates_dir.join(name);
        let manifest = fs::read_to_string(dir.join("Cargo.toml"))
            .unwrap_or_else(|error| panic!("read {name}/Cargo.toml: {error}"));
        for line in manifest.lines() {
            let trimmed = line.trim_start();
            assert!(
                !trimmed.starts_with("cpui") && !trimmed.starts_with("aimio-app"),
                "{name}/Cargo.toml depends on UI stack: `{line}`"
            );
        }
        let mut files = Vec::new();
        collect_rs(&dir.join("src"), &mut files);
        for file in files {
            let text = fs::read_to_string(&file).expect("source");
            let rel = file
                .strip_prefix(crates_dir)
                .expect("relative")
                .display()
                .to_string();
            for forbidden in ["cpui::", "use cpui", "aimio_app", "crate::preview"] {
                assert!(
                    !text.contains(forbidden),
                    "logical crate source {rel} contains forbidden `{forbidden}`"
                );
            }
        }
    }
}

#[test]
fn semantic_scene_and_ports_do_not_read_parse_ast() {
    let root = crate_root().join("src");
    let mut files = Vec::new();
    for sub in [
        "semantic", "render", "typeset", "scene", "query", "ports.rs",
    ] {
        let path = root.join(sub);
        if path.is_dir() {
            collect_rs(&path, &mut files);
        } else {
            files.push(path);
        }
    }
    for file in files {
        let text = fs::read_to_string(&file).expect("source");
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        assert!(
            !text.contains("crate::parse"),
            "{rel} reads parse AST (`crate::parse`); only document/RichDoc boundary allowed"
        );
    }
}

fn code_lines(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn typeset_never_reads_source_forms() {
    let mut files = Vec::new();
    collect_rs(&crate_root().join("src/typeset"), &mut files);
    for file in files {
        let text = code_lines(&fs::read_to_string(&file).expect("source"));
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        for forbidden in [
            "RawHtml",
            "OBJECT_CHAR",
            "InlineObject",
            "BlockKind",
            "HtmlBlock",
            ".runs",
            "RichText",
            "crate::parse",
            "crate::typeset::html",
        ] {
            assert!(
                !text.contains(forbidden),
                "{rel} reads source form `{forbidden}`; L3 must consume L1 `FlatInline`/`LayoutGroup` only"
            );
        }
    }
}

#[test]
fn semantic_does_not_depend_on_l3_or_scene() {
    let mut files = Vec::new();
    collect_rs(&crate_root().join("src/semantic"), &mut files);
    for file in files {
        if file.to_string_lossy().contains("build_tests") {
            continue;
        }
        let text = code_strings(&fs::read_to_string(&file).expect("source"));
        let rel = file
            .strip_prefix(crate_root())
            .expect("relative")
            .display()
            .to_string();
        for forbidden in [
            "crate::typeset",
            "crate::scene",
            "crate::query",
            "crate::render",
        ] {
            assert!(
                !text.contains(forbidden),
                "{rel} depends on upper layer `{forbidden}`"
            );
        }
    }
}

fn code_strings(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn editing_flag_stays_out_of_semantic_and_geometry_layout() {
    let root = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&root.join("semantic"), &mut files);
    collect_rs(&root.join("typeset"), &mut files);
    // 仍允许的非几何交互覆盖层：CalloutEdit/CodeLanguage 命中与零高空锚点。
    let allowed = [
        "typeset/display.rs",
        "typeset/blocks.rs",
        "typeset/code_card.rs",
        "typeset/table_layout.rs",
    ];
    for file in files {
        let rel = file
            .strip_prefix(&root)
            .expect("relative")
            .display()
            .to_string()
            .replace('\\', "/");
        if allowed.contains(&rel.as_str()) {
            continue;
        }
        let code = code_strings(&fs::read_to_string(&file).expect("source"));
        assert!(
            !code.contains("editing"),
            "{rel} reads editing view flag; geometry/source cards must use shared SourceDisplay"
        );
    }
}

#[test]
fn parse_and_document_respect_layer_direction() {
    let mut parse_files = Vec::new();
    collect_rs(&crate_root().join("src/parse"), &mut parse_files);
    for file in parse_files {
        let text = fs::read_to_string(&file).expect("source");
        for forbidden in [
            "crate::document",
            "crate::semantic",
            "crate::scene",
            "crate::ports",
        ] {
            assert!(
                !text.contains(forbidden),
                "parse layer depends on upper layer `{forbidden}`: {}",
                file.display()
            );
        }
    }
    let mut doc_files = Vec::new();
    collect_rs(&crate_root().join("src/document"), &mut doc_files);
    for file in doc_files {
        let text = fs::read_to_string(&file).expect("source");
        for forbidden in ["crate::semantic", "crate::scene", "crate::ports"] {
            assert!(
                !text.contains(forbidden),
                "document layer depends on upper layer `{forbidden}`: {}",
                file.display()
            );
        }
    }
}
