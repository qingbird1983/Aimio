//! Phase-15 P4 依赖守卫：`aimio-gallery` / `aimio-platform` 零 UI/cpui/aimio-app。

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
    for forbidden in ["cpui", "aimio-app"] {
        assert!(
            !deps.contains(forbidden),
            "forbidden dependency `{forbidden}` in aimio-gallery"
        );
    }
    assert!(deps.contains("aimio-workspace"));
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
        for forbidden in ["cpui::", "use cpui", "aimio_app"] {
            assert!(
                !text.contains(forbidden),
                "{rel} contains forbidden `{forbidden}`"
            );
        }
    }
}
