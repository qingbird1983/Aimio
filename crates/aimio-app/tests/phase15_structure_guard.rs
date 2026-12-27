//! Phase-15 结构守卫：P2~P4 下沉的编辑/翻译/宫格/平台纯逻辑只经各自后端公开入口调用，
//! app 不得回潮旧实现或直接做 OS IPC FFI。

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
fn backend_domain_logic_lives_in_extracted_crates() {
    let src = crate_root().join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    let mut all_code = String::new();
    for file in files {
        let rel = file
            .strip_prefix(&src)
            .expect("relative")
            .display()
            .to_string();
        let text = fs::read_to_string(&file).expect("source");
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        all_code.push_str(&code);
        all_code.push('\n');
        for needle in [
            // P2 编辑核心（aimio-editor）
            "fn wrap_plan(",
            "fn link_plan(",
            "fn next_match_after(",
            "fn sync_matches(",
            "fn replacement_edits(",
            "fn source_context(",
            // P3 翻译会话/窗口/导出/探测（aimio-translate）
            "fn translation_targets(",
            "fn parse_units(",
            "fn should_pump_window(",
            "fn select_window_targets(",
            "fn visible_source_blocks(",
            "fn export_is_expected(",
            "fn clear_cache_directory(",
            "fn should_flush_cache(",
            "fn catalog_age_days(",
            "fn catalog_path(",
            "fn load_catalog_cache(",
            "fn fetch_catalog(",
            "fn save_catalog_cache(",
            "fn spawn_session(",
            // P4 宫格预算/装配与平台 IPC（aimio-gallery / aimio-platform）
            "fn card_data(",
            "fn same_spelling(",
            "fn subtree_for(",
            "fn estimate_doc_bytes(",
            "fn plan_tasks(",
            "fn thumb_ratio(",
            "fn thumb_content_width(",
            "CreateMutexW",
            "CreateNamedPipeW",
            "fn acquire_named(",
            "fn listen_loop(",
            "fn send_message(",
        ] {
            assert!(
                !code.contains(needle),
                "app src/{rel} contains backend-domain implementation `{needle}` (Phase-15 structure guard)"
            );
        }
    }
    for entry in [
        "aimio_editor::",
        "aimio_translate::",
        "aimio_gallery::",
        "aimio_platform::",
    ] {
        assert!(
            all_code.contains(entry),
            "app must call {entry} public entries (Phase-15 structure guard)"
        );
    }
    let manifest = fs::read_to_string(crate_root().join("Cargo.toml")).expect("manifest");
    for dep in [
        "aimio-editor",
        "aimio-gallery",
        "aimio-platform",
        "aimio-translate",
    ] {
        assert!(
            manifest.contains(dep),
            "app manifest must depend on `{dep}`"
        );
    }
    for crate_name in ["aimio-editor", "aimio-gallery", "aimio-platform"] {
        let guard = crate_root()
            .join("../")
            .join(crate_name)
            .join("tests/dependency_guard.rs");
        assert!(
            guard.exists(),
            "logic crate {crate_name} must keep tests/dependency_guard.rs"
        );
    }
    // 单实例 App 适配仍保留系统消息框，互斥/命名管道已不在 app。
    let single = fs::read_to_string(src.join("single_instance.rs")).expect("single_instance");
    assert!(single.contains("MessageBoxW"));
    assert!(single.contains("aimio_platform::"));
}

/// 外部打开请求必须在 `App::update` 收取：Windows 上最小化时 cpui 不跑 `ui`，
/// 放回 `ui`（或启动恢复）会让最小化后的双击打开既不恢复窗口也不处理路径。
#[test]
fn external_open_requests_are_polled_in_update_not_ui() {
    let src = crate_root().join("src");
    let app = fs::read_to_string(src.join("app_runner.rs")).expect("app_runner.rs");
    let update = app
        .find("fn update(&mut self, app: &mut cpui::AppControl<'_>)")
        .expect("App::update must exist");
    let after = &app[update..];
    let body_end = after.find("\n    }\n").expect("update body end");
    assert!(
        after[..body_end].contains("single_instance::poll_incoming"),
        "App::update must poll incoming external-open requests"
    );
    // 覆盖 cpui 默认 update 时必须保留「无窗口即退出」，否则关窗后留僵尸进程占着单实例锁。
    assert!(
        after[..body_end].contains("app.windows().is_empty()")
            && after[..body_end].contains("app.quit()"),
        "App::update must keep cpui's default quit when no window remains"
    );
    let boot = fs::read_to_string(src.join("boot.rs")).expect("boot.rs");
    let startup = boot
        .find("pub(crate) fn apply_startup")
        .expect("apply_startup must exist");
    let startup_end = boot[startup..]
        .find("\n}\n")
        .map(|offset| startup + offset)
        .expect("apply_startup body end");
    assert!(
        !boot[startup..startup_end].contains("poll_incoming"),
        "apply_startup (ui path) must not poll incoming: minimized windows never run ui"
    );
    let single = fs::read_to_string(src.join("single_instance.rs")).expect("single_instance.rs");
    assert!(
        single.contains("control.focus_window(route)") && single.contains("fn incoming_route"),
        "incoming paths must focus (restore + raise) the surviving destination window"
    );
    assert!(
        boot.contains("send_focus_to_running()"),
        "second launch without a path must ask the running instance to focus its window"
    );
}
