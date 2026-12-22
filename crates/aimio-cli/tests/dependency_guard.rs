//! Phase-18 守卫：CLI 只依赖后端 crate，零 cpui/aimio-app；不得承载业务实现。

use std::fs;
use std::path::PathBuf;

fn crate_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn collect_rs(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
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
fn cli_manifest_has_no_ui_dependencies() {
    let manifest = fs::read_to_string(crate_root().join("Cargo.toml")).expect("manifest");
    let deps = manifest
        .split("[dependencies]")
        .nth(1)
        .expect("[dependencies] section");
    for forbidden in ["cpui", "aimio-app", "aimio-md", "aimio-richtext"] {
        assert!(
            !deps.contains(forbidden),
            "forbidden dependency `{forbidden}` in aimio-cli"
        );
    }
    assert!(deps.contains("aimio-markdown"), "CLI 只调用后端公开入口");
    assert!(!deps.contains("clap"), "不引入新参数解析依赖");
}

#[test]
fn cli_sources_never_reference_ui_or_app() {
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
