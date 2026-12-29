//! Q-206：`workspace` / `translate` / `settings` T2 域命令契约与动作表面守卫。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "aimio-core-q206-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn temp_file(name: &str, contents: &[u8]) -> PathBuf {
    let dir = temp_dir();
    let path = dir.join(name);
    fs::write(&path, contents).expect("write temp file");
    path
}

fn run(args: &[&str], stdin: Option<&[u8]>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_aimio-core"));
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if stdin.is_some() {
        command.stdin(Stdio::piped());
    } else {
        command.stdin(Stdio::null());
    }
    let mut child = command.spawn().expect("spawn aimio-core");
    if let Some(bytes) = stdin {
        let mut handle = child.stdin.take().expect("stdin pipe");
        handle.write_all(bytes).expect("write stdin");
    }
    child.wait_with_output().expect("wait for aimio-core")
}

fn parse_json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "stdout is not valid JSON: {error}\nstdout: {}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

fn run_ok(args: &[&str], stdin: Option<&[u8]>) -> Value {
    let output = run(args, stdin);
    assert_eq!(
        output.status.code(),
        Some(0),
        "expected success for {args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    parse_json(&output)
}

fn run_text(args: &[&str], stdin: Option<&[u8]>) -> String {
    let output = run(args, stdin);
    assert_eq!(
        output.status.code(),
        Some(0),
        "expected success for {args:?}\nstdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8(output.stdout).expect("utf-8 stdout")
}

fn assert_error(output: &Output, exit: i32, code: &str) -> Value {
    assert_eq!(output.status.code(), Some(exit));
    let value = parse_json(output);
    assert_eq!(value["schema"], "aimio.core/v1");
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["code"], code);
    assert!(value["error"]["message"].is_string());
    assert!(value["error"]["details"].is_object());
    assert!(value["warnings"].is_array());
    value
}

fn file_name(value: &Value) -> Option<&str> {
    value
        .as_str()
        .and_then(|path| Path::new(path).file_name()?.to_str())
}

#[test]
fn workspace_scan_path_and_link_are_read_only_and_stable() {
    let root = temp_dir();
    fs::write(root.join("a.md"), "# A\n").unwrap();
    fs::write(root.join("notes.txt"), "not markdown").unwrap();
    let sub = root.join("sub");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("b.md"), "# B\n\n## Sec\n").unwrap();
    let root_str = root.to_str().unwrap();

    let scan = run_ok(&["workspace", "--input", root_str], None);
    assert_eq!(scan["command"], "workspace");
    assert_eq!(scan["data"]["action"], "scan");
    assert_eq!(scan["data"]["truncated"], false);
    // Phase-28：扫描收已开放格式（.txt 等文本类），“只在目录里的 md” 不再是唯一口径。
    assert_eq!(scan["data"]["counts"]["files"], 3);
    let entries = scan["data"]["entries"].as_array().unwrap();
    let names: Vec<&str> = entries
        .iter()
        .map(|entry| entry["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["sub", "a.md", "notes.txt"]);
    assert_eq!(entries[0]["kind"], "directory");
    assert_eq!(entries[0]["children"][0]["name"], "b.md");
    assert_eq!(entries[2]["kind"], "file");

    let text = run_text(
        &["workspace", "--input", root_str, "--format", "text"],
        None,
    );
    assert!(text.contains("a.md"));
    assert!(text.contains("b.md"));
    assert!(text.contains("notes.txt"));

    let missing = run(
        &["workspace", "--input", root.join("nope").to_str().unwrap()],
        None,
    );
    assert_error(&missing, 4, "NOT_FOUND");
    let not_dir = run(
        &["workspace", "--input", root.join("a.md").to_str().unwrap()],
        None,
    );
    assert_error(&not_dir, 2, "INVALID_INPUT");
    let unknown = run(
        &["workspace", "--input", root_str, "--action", "nope"],
        None,
    );
    assert_error(&unknown, 2, "INVALID_ARGUMENT");
    let missing_input = run(&["workspace"], None);
    assert_error(&missing_input, 2, "INVALID_ARGUMENT");

    let a = root.join("a.md");
    let a_str = a.to_str().unwrap();
    let path = run_ok(
        &[
            "workspace",
            "--action",
            "path",
            "--input",
            a_str,
            "--root",
            root_str,
            "--compare",
            a_str,
        ],
        None,
    );
    assert_eq!(path["data"]["action"], "path");
    assert_eq!(path["data"]["exists"], true);
    assert_eq!(path["data"]["relative"], "a.md");
    assert_eq!(path["data"]["same"], true);
    assert_eq!(path["data"]["same_resolved"], true);
    let other = run_ok(
        &[
            "workspace",
            "--action",
            "path",
            "--input",
            sub.join("b.md").to_str().unwrap(),
            "--root",
            root_str,
            "--compare",
            a_str,
        ],
        None,
    );
    assert_eq!(
        other["data"]["relative"]
            .as_str()
            .unwrap()
            .replace('\\', "/"),
        "sub/b.md"
    );
    assert_eq!(other["data"]["same"], false);

    let anchor = run_ok(
        &[
            "workspace",
            "--action",
            "link",
            "--input",
            a_str,
            "--link",
            "#Hello World",
        ],
        None,
    );
    assert_eq!(anchor["data"]["resolve"]["kind"], "anchor");
    assert_eq!(anchor["data"]["resolve"]["anchor"], "hello world");
    assert_eq!(anchor["data"]["open"]["kind"], "anchor");

    let doc_link = run_ok(
        &[
            "workspace",
            "--action",
            "link",
            "--input",
            a_str,
            "--link",
            "sub/b.md#Sec",
        ],
        None,
    );
    assert_eq!(doc_link["data"]["resolve"]["kind"], "document");
    assert_eq!(doc_link["data"]["resolve"]["anchor"], "sec");
    assert_eq!(doc_link["data"]["open"]["kind"], "document");
    assert_eq!(file_name(&doc_link["data"]["open"]["path"]), Some("b.md"));

    let url = run_ok(
        &[
            "workspace",
            "--action",
            "link",
            "--input",
            a_str,
            "--link",
            "https://example.com/x",
        ],
        None,
    );
    assert_eq!(url["data"]["open"]["kind"], "url");
    let ignored = run_ok(
        &[
            "workspace",
            "--action",
            "link",
            "--input",
            a_str,
            "--link",
            "javascript:alert(1)",
        ],
        None,
    );
    assert_eq!(ignored["data"]["resolve"]["kind"], "unsupported");
    assert_eq!(ignored["data"]["open"]["kind"], "ignored");
    let local = run_ok(
        &[
            "workspace",
            "--action",
            "link",
            "--input",
            a_str,
            "--link",
            "notes.txt",
        ],
        None,
    );
    // 审计 40·11：notes.txt 是应用内已开放格式（文本查看器），升级为 document。
    assert_eq!(local["data"]["resolve"]["kind"], "document");
    assert_eq!(local["data"]["open"]["kind"], "document");
    assert_eq!(file_name(&local["data"]["open"]["path"]), Some("notes.txt"));

    let missing_link = run(&["workspace", "--action", "link", "--input", a_str], None);
    assert_error(&missing_link, 2, "INVALID_ARGUMENT");
}

#[test]
fn workspace_rows_and_file_action_plans_work() {
    let root = temp_dir();
    fs::write(root.join("a.md"), "# A\n").unwrap();
    let sub = root.join("sub");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("b.md"), "# B\n").unwrap();
    let root_str = root.to_str().unwrap();

    let rows = run_ok(
        &["workspace", "--action", "rows", "--input", root_str],
        None,
    );
    assert_eq!(rows["data"]["action"], "rows");
    let row_kinds = |value: &Value| -> Vec<String> {
        value["data"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["kind"]["type"].as_str().unwrap().to_owned())
            .collect()
    };
    let entry_names = |value: &Value| -> Vec<String> {
        value["data"]["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["kind"]["type"] == "entry")
            .filter_map(|row| row["kind"]["name"].as_str().map(str::to_owned))
            .collect()
    };
    let kinds = row_kinds(&rows);
    assert!(!kinds.contains(&"section-home".to_owned()));
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| *kind == "section-library")
            .count(),
        1
    );
    assert_eq!(kinds.iter().filter(|kind| *kind == "workspace").count(), 1);
    assert!(
        entry_names(&rows).is_empty(),
        "library list shows workspace names only, no file tree"
    );
    let workspace_row = rows["data"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["kind"]["type"] == "workspace")
        .unwrap();
    let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(workspace_row["kind"]["label"], root_name);
    assert!(workspace_row["kind"].get("expanded").is_none());

    let spec_path = root.join("rows.json");
    let spec = json!({
        "workspaces": [root_str],
        "expanded": [root_str, sub.to_str().unwrap()],
        "formats": ["md"]
    });
    fs::write(&spec_path, spec.to_string()).unwrap();
    let expanded = run_ok(
        &[
            "workspace",
            "--action",
            "rows",
            "--input",
            spec_path.to_str().unwrap(),
        ],
        None,
    );
    assert!(
        entry_names(&expanded).is_empty(),
        "expanded entries no longer produce a file tree in the library list"
    );

    let empty_spec = root.join("rows-empty.json");
    fs::write(
        &empty_spec,
        json!({"workspaces": [root_str], "formats": []}).to_string(),
    )
    .unwrap();
    let empty = run_ok(
        &[
            "workspace",
            "--action",
            "rows",
            "--input",
            empty_spec.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(empty["data"]["formats_empty"], true);
    assert!(row_kinds(&empty).contains(&"library-format-empty".to_owned()));

    let bad_spec = root.join("rows-bad.json");
    fs::write(&bad_spec, "{not json").unwrap();
    let bad = run(
        &[
            "workspace",
            "--action",
            "rows",
            "--input",
            bad_spec.to_str().unwrap(),
        ],
        None,
    );
    assert_error(&bad, 2, "INVALID_INPUT");
    let bad_shape = root.join("rows-shape.json");
    fs::write(&bad_shape, r#"{"workspaces": 1}"#).unwrap();
    let bad_shape = run(
        &[
            "workspace",
            "--action",
            "rows",
            "--input",
            bad_shape.to_str().unwrap(),
        ],
        None,
    );
    assert_error(&bad_shape, 2, "INVALID_INPUT");

    let draft = root.join("draft");
    let free = run_ok(
        &[
            "workspace",
            "--action",
            "save-as",
            "--input",
            draft.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(free["data"]["valid"], true);
    let target = free["data"]["target"].as_str().unwrap().to_owned();
    assert_eq!(
        Path::new(&target).extension().and_then(|ext| ext.to_str()),
        Some("md")
    );
    fs::write(&target, "x").unwrap();
    let conflict = run_ok(
        &[
            "workspace",
            "--action",
            "save-as",
            "--input",
            draft.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(conflict["data"]["valid"], false);
    assert_eq!(conflict["data"]["conflict"], "target-exists");
    assert!(conflict["data"]["target"].is_null());

    let valid = run_ok(
        &[
            "workspace",
            "--action",
            "validate-name",
            "--name",
            "Good name.md",
        ],
        None,
    );
    assert_eq!(valid["data"]["valid"], true);
    let invalid = run_ok(
        &[
            "workspace",
            "--action",
            "validate-name",
            "--name",
            "bad/name",
        ],
        None,
    );
    assert_eq!(invalid["data"]["valid"], false);
    let missing_name = run(&["workspace", "--action", "validate-name"], None);
    assert_error(&missing_name, 2, "INVALID_ARGUMENT");

    fs::write(root.join("note.md"), "x").unwrap();
    let next = run_ok(
        &[
            "workspace",
            "--action",
            "next-path",
            "--input",
            root_str,
            "--base",
            "note",
            "--ext",
            "md",
        ],
        None,
    );
    assert_eq!(file_name(&next["data"]["path"]), Some("note 2.md"));
    let next_err = run(
        &[
            "workspace",
            "--action",
            "next-path",
            "--input",
            root.join("missing").to_str().unwrap(),
            "--base",
            "x",
        ],
        None,
    );
    assert_error(&next_err, 4, "NOT_FOUND");

    let targets = run_ok(
        &["workspace", "--action", "targets", "--input", root_str],
        None,
    );
    let docs: Vec<&str> = targets["data"]["markdown_targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(docs.iter().any(|path| path.ends_with("a.md")));
    assert!(docs.iter().any(|path| path.ends_with("b.md")));
    let moves: Vec<&str> = targets["data"]["move_targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(moves.len(), 2);
    assert!(
        moves
            .iter()
            .any(|path| Path::new(path).file_name().and_then(|n| n.to_str()) == Some("sub"))
    );
}

#[test]
fn translate_plans_renders_and_exports_with_cache() {
    let source = "# Title\n\nHello paragraph.\n\n```rust\nfn main() {}\n```\n";
    let path = temp_file("doc.md", source.as_bytes());
    let path_str = path.to_str().unwrap();

    let plan = run_ok(&["translate", "--input", path_str], None);
    assert_eq!(plan["data"]["action"], "plan");
    assert_eq!(plan["data"]["units_count"], 3);
    assert_eq!(plan["data"]["translatable_count"], 2);
    let units = plan["data"]["units"].as_array().unwrap();
    assert_eq!(units[0]["kind"], "heading");
    assert_eq!(units[0]["translatable"], true);
    assert_eq!(units[1]["kind"], "paragraph");
    assert_eq!(units[2]["kind"], "verbatim");
    assert_eq!(units[2]["translatable"], false);
    let missing: Vec<u64> = plan["data"]["plan"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_u64().unwrap())
        .collect();
    assert_eq!(missing, vec![0, 1]);
    assert!(plan["data"]["plan"]["hits"].as_array().unwrap().is_empty());
    let paragraph_key = units[1]["key"].as_str().unwrap().to_owned();

    let cache_path = path.with_file_name("cache.json");
    fs::write(
        &cache_path,
        json!({
            "version": 1,
            "entries": { paragraph_key: "Translated paragraph." }
        })
        .to_string(),
    )
    .unwrap();
    let cache_str = cache_path.to_str().unwrap();
    let cached = run_ok(
        &["translate", "--input", path_str, "--cache", cache_str],
        None,
    );
    let hits: Vec<u64> = cached["data"]["plan"]["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_u64().unwrap())
        .collect();
    assert_eq!(hits, vec![1]);
    let missing: Vec<u64> = cached["data"]["plan"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_u64().unwrap())
        .collect();
    assert_eq!(missing, vec![0]);
    assert_eq!(cached["data"]["cache"], cache_str);

    let bad_cache = path.with_file_name("bad-cache.json");
    fs::write(&bad_cache, r#"{"version": 99, "entries": {}}"#).unwrap();
    let bad = run(
        &[
            "translate",
            "--input",
            path_str,
            "--cache",
            bad_cache.to_str().unwrap(),
        ],
        None,
    );
    assert_error(&bad, 2, "INVALID_INPUT");

    let render = run_ok(
        &[
            "translate",
            "--input",
            path_str,
            "--cache",
            cache_str,
            "--action",
            "render",
            "--view",
            "translation",
        ],
        None,
    );
    assert_eq!(render["data"]["view"], "translation");
    let content = render["data"]["content"].as_str().unwrap();
    assert!(content.contains("Translated paragraph."));
    assert!(content.contains("# Title"));
    let both = run_text(
        &[
            "translate",
            "--input",
            path_str,
            "--cache",
            cache_str,
            "--action",
            "render",
            "--view",
            "both",
            "--format",
            "text",
        ],
        None,
    );
    assert!(both.contains("Hello paragraph."));
    assert!(both.contains("Translated paragraph."));
    let source_view = run_ok(
        &[
            "translate",
            "--input",
            path_str,
            "--action",
            "render",
            "--view",
            "source",
        ],
        None,
    );
    assert_eq!(source_view["data"]["content"], source);
    let bad_view = run(
        &[
            "translate",
            "--input",
            path_str,
            "--action",
            "render",
            "--view",
            "nope",
        ],
        None,
    );
    assert_error(&bad_view, 2, "INVALID_ARGUMENT");

    let export = run_ok(
        &[
            "translate",
            "--input",
            path_str,
            "--action",
            "export",
            "--cache",
            cache_str,
        ],
        None,
    );
    assert_eq!(export["data"]["action"], "export");
    assert!(
        export["data"]["content"]
            .as_str()
            .unwrap()
            .contains("Translated paragraph.")
    );
    assert_eq!(
        file_name(&export["data"]["derived_path"]),
        Some("doc.zh.md")
    );

    let out = path.with_file_name("doc.zh.md");
    let written = run(
        &[
            "translate",
            "--input",
            path_str,
            "--action",
            "export",
            "--cache",
            cache_str,
            "--format",
            "text",
            "--output",
            out.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(
        written.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&written.stderr)
    );
    let exported = fs::read_to_string(&out).unwrap();
    assert!(exported.contains("Translated paragraph."));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        source,
        "source must stay untouched"
    );
    let refuse = run(
        &[
            "translate",
            "--input",
            path_str,
            "--action",
            "export",
            "--output",
            path_str,
        ],
        None,
    );
    assert_error(&refuse, 2, "INVALID_ARGUMENT");
    assert_eq!(fs::read_to_string(&path).unwrap(), source);
    let bad_action = run(
        &["translate", "--input", path_str, "--action", "nope"],
        None,
    );
    assert_error(&bad_action, 2, "INVALID_ARGUMENT");
}

#[test]
fn settings_shows_redacted_config_and_never_writes_it() {
    let config = temp_file(
        "config.json",
        br#"{"version":7,"theme":"dark","providers":[{"id":"p1","name":"P1","api_key":"sk-secret-12345","key_env":"OTHER_KEY"}],"workspaces":["C:\\ws"],"shortcuts":{"save":"mod-shift-x"}}"#,
    );
    let config_str = config.to_str().unwrap();
    let show = run_ok(&["settings", "--input", config_str], None);
    assert_eq!(show["data"]["action"], "show");
    assert_eq!(show["data"]["valid"], true);
    assert_eq!(show["data"]["exists"], true);
    assert_eq!(show["data"]["redacted"], true);
    assert_eq!(
        show["data"]["config"]["providers"][0]["api_key"],
        "<redacted>"
    );
    assert_eq!(show["data"]["config"]["providers"][0]["api_key_set"], true);
    assert_eq!(
        show["data"]["config"]["providers"][0]["key_env"],
        "OTHER_KEY"
    );
    assert!(
        !serde_json::to_string(&show)
            .unwrap()
            .contains("sk-secret-12345")
    );

    let text_output = run(
        &["settings", "--input", config_str, "--format", "text"],
        None,
    );
    assert_eq!(text_output.status.code(), Some(0));
    let text = String::from_utf8(text_output.stdout).unwrap();
    assert!(!text.contains("sk-secret-12345"));
    assert!(text.contains("<redacted>"));

    let validate = run_ok(
        &["settings", "--action", "validate", "--input", config_str],
        None,
    );
    assert_eq!(validate["data"]["valid"], true);
    assert_eq!(validate["data"]["providers"], 1);
    assert_eq!(validate["data"]["shortcuts"], 1);
    assert!(validate["data"].get("config").is_none());
    assert!(
        !serde_json::to_string(&validate)
            .unwrap()
            .contains("sk-secret-12345")
    );

    let missing = config.with_file_name("missing-config.json");
    let path_out = run_ok(
        &[
            "settings",
            "--action",
            "path",
            "--input",
            missing.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(path_out["data"]["path"], missing.to_str().unwrap());
    assert_eq!(path_out["data"]["exists"], false);
    let missing_out = run(&["settings", "--input", missing.to_str().unwrap()], None);
    assert_error(&missing_out, 4, "NOT_FOUND");

    let bad = temp_file("bad-config.json", b"{oops");
    let bad_out = run(&["settings", "--input", bad.to_str().unwrap()], None);
    assert_error(&bad_out, 2, "INVALID_INPUT");

    let stdin = run(&["settings", "--input", "-"], Some(b"{}"));
    assert_error(&stdin, 2, "INVALID_ARGUMENT");

    let before = fs::read_to_string(&config).unwrap();
    let refuse = run(
        &["settings", "--input", config_str, "--output", config_str],
        None,
    );
    assert_error(&refuse, 2, "INVALID_ARGUMENT");
    assert_eq!(fs::read_to_string(&config).unwrap(), before);

    let bad_action = run(
        &["settings", "--input", config_str, "--action", "nope"],
        None,
    );
    assert_error(&bad_action, 2, "INVALID_ARGUMENT");
}

/// 审计 39 Should 3：代理地址支持认证 userinfo（`scheme://user:pass@host:port`），
/// show 是「脱敏」命令——凭据段必须打码，无 userinfo 的地址原样保留。
#[test]
fn settings_show_redacts_proxy_userinfo_credentials() {
    let config = temp_file(
        "config-proxy-userinfo.json",
        br#"{"version":7,"theme":"dark","proxy":{"enabled":true,"mode":"manual","address":"socks5://alice:s3cret-pw@proxy.local:1080"},"providers":[],"workspaces":[],"shortcuts":{}}"#,
    );
    let show = run_ok(&["settings", "--input", config.to_str().unwrap()], None);
    let rendered = serde_json::to_string(&show).unwrap();
    assert!(
        !rendered.contains("alice:s3cret-pw"),
        "proxy credentials must not leak: {rendered}"
    );
    assert_eq!(
        show["data"]["config"]["proxy"]["address"],
        "socks5://<redacted>@proxy.local:1080"
    );

    let plain = temp_file(
        "config-proxy-plain.json",
        br#"{"version":7,"theme":"dark","proxy":{"enabled":true,"mode":"manual","address":"http://127.0.0.1:7890"},"providers":[],"workspaces":[],"shortcuts":{}}"#,
    );
    let show_plain = run_ok(&["settings", "--input", plain.to_str().unwrap()], None);
    assert_eq!(
        show_plain["data"]["config"]["proxy"]["address"], "http://127.0.0.1:7890",
        "an address without userinfo stays untouched"
    );
}

#[test]
fn capabilities_schema_help_and_registry_guard_cover_domain_commands() {
    let capabilities = run_ok(&["capabilities"], None);
    let names: Vec<&str> = capabilities["data"]["commands"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect();
    for expected in ["workspace", "translate", "settings"] {
        assert!(names.contains(&expected), "missing command {expected}");
    }
    assert_eq!(names.len(), 18);
    let features: Vec<&str> = capabilities["data"]["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for expected in [
        "workspace-scan-rows-path",
        "translate-units-cache-export",
        "settings-config-validate",
    ] {
        assert!(features.contains(&expected), "missing feature {expected}");
    }
    assert_eq!(capabilities["data"]["security"]["network"], false);

    let workspace = run_ok(&["schema", "--command", "workspace"], None);
    assert_eq!(
        workspace["data"]["input"]["properties"]["action"]["enum"],
        json!([
            "scan",
            "rows",
            "path",
            "link",
            "save-as",
            "validate-name",
            "next-path",
            "targets"
        ])
    );
    let translate = run_ok(&["schema", "--command", "translate"], None);
    assert_eq!(translate["data"]["input"]["required"], json!(["input"]));
    assert_eq!(
        translate["data"]["input"]["properties"]["view"]["enum"],
        json!(["both", "translation", "source"])
    );
    let settings = run_ok(&["schema", "--command", "settings"], None);
    assert_eq!(
        settings["data"]["input"]["properties"]["action"]["enum"],
        json!(["show", "validate", "path"])
    );
    let help = run_text(&["help", "--format", "text"], None);
    for needle in [
        "workspace",
        "translate",
        "settings",
        "--action",
        "--cache",
        "--view",
    ] {
        assert!(help.contains(needle), "help missing {needle}");
    }

    // 动作注册表每个 Core(cmd) 都必须落到已实现的 CLI 命令（Q-206 自动检查）。
    for spec in aimio_actions::ACTIONS {
        if let aimio_actions::CliSurface::Core(command) = spec.cli {
            assert!(
                names.contains(&command),
                "action `{}` maps to missing CLI command `{command}`",
                spec.id
            );
        }
    }
    for id in aimio_actions::GUI_BRIDGE_ACTIONS {
        let spec = aimio_actions::action(id).expect("bridge action in registry");
        assert!(
            matches!(spec.cli, aimio_actions::CliSurface::GuiOnly(_)),
            "bridge action `{id}` must stay GuiOnly"
        );
    }
}

/// 审计 40·9：`--base` 非单路径组件直接拒绝（`valid_component` 守卫的回归锁；
/// Windows 11 放开保留名，`con` 类名字合法不在此列）。
#[test]
fn next_path_rejects_base_that_is_not_a_single_component() {
    let root = temp_dir();
    let root_str = root.to_str().unwrap().to_owned();
    for base in ["../evil", "a/b", "x:y"] {
        let output = run(
            &[
                "workspace",
                "--action",
                "next-path",
                "--input",
                &root_str,
                "--base",
                base,
            ],
            None,
        );
        let value = assert_error(&output, 2, "INVALID_ARGUMENT");
        let message = value["error"]["message"].as_str().unwrap_or("");
        assert!(
            message.contains("single path component"),
            "base `{base}` must be rejected: {message}"
        );
    }
    let _ = fs::remove_dir_all(&root);
}

/// 审计 40·9：rows 对不存在的工作区路径渲染空行并带 warnings（脚本可见）。
#[test]
fn rows_warns_when_a_workspace_does_not_exist() {
    let root = temp_dir();
    fs::write(root.join("a.md"), "# a\n").unwrap();
    let missing = root.join("missing-workspace");
    let spec = format!(
        r#"{{"workspaces":["{}","{}"]}}"#,
        root.to_str().unwrap().replace('\\', "\\\\"),
        missing.to_str().unwrap().replace('\\', "\\\\")
    );
    let output = run_ok(
        &["workspace", "--action", "rows", "--input", "-"],
        Some(spec.as_bytes()),
    );
    assert_eq!(output["data"]["action"], "rows");
    let warnings: Vec<String> = output["warnings"]
        .as_array()
        .expect("warnings")
        .iter()
        .map(|w| w.as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("does not exist") && w.contains("missing-workspace")),
        "missing workspace surfaces a warning: {warnings:?}"
    );
    let _ = fs::remove_dir_all(&root);
}
