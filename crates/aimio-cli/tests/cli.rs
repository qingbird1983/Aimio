use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::Value;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_file(name: &str, contents: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "aimio-core-test-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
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
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(&text).unwrap_or_else(|error| {
        panic!("stdout is not valid JSON: {error}\nstdout: {text}");
    })
}

fn assert_envelope(value: &Value, ok: bool, command: &str) {
    assert_eq!(value["schema"], "aimio.core/v1");
    assert_eq!(value["ok"], ok);
    assert_eq!(value["command"], command);
    assert!(value["warnings"].is_array());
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

const SAMPLE: &str = "\
# 一

## 二

正文 **粗体** [链接](https://example.com) 与引用 [ref][r] 和脚注[^n]。

[r]: https://ref.example \"R\"

[^n]: 脚注正文。

- 项

```rust
fn main() {}
```

![图片](https://example.com/a.png)
";

#[test]
fn capabilities_and_schema_are_machine_discoverable() {
    let output = run(&["capabilities"], None);
    assert_eq!(output.status.code(), Some(0));
    let value = parse_json(&output);
    assert_envelope(&value, true, "capabilities");
    assert_eq!(value["data"]["name"], "aimio-core");
    assert_eq!(value["data"]["schema"], "aimio.core/v1");
    assert_eq!(value["data"]["schema_versions"], serde_json::json!([1]));
    assert!(value["data"]["version"].is_string());
    assert!(value["data"]["limits"]["max_input_bytes"].as_u64().unwrap() > 0);
    assert!(value["data"]["features"].is_array());

    let names: Vec<&str> = value["data"]["commands"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect();
    for expected in [
        "capabilities",
        "schema",
        "parse",
        "document",
        "edit",
        "export",
        "batch",
        "workspace",
        "translate",
        "settings",
        "outline",
        "links",
        "footnotes",
        "layout",
        "scene",
        "validate",
        "version",
        "help",
    ] {
        assert!(names.contains(&expected), "missing command {expected}");
    }

    let schema = run(&["schema", "--command", "parse"], None);
    assert_eq!(schema.status.code(), Some(0));
    let value = parse_json(&schema);
    assert_envelope(&value, true, "schema");
    assert_eq!(value["data"]["command"], "parse");
    assert_eq!(value["data"]["schema_version"], 1);
    assert_eq!(value["data"]["input"]["type"], "object");
    assert_eq!(value["data"]["output"]["type"], "object");
    assert_eq!(
        value["data"]["input"]["required"],
        serde_json::json!(["input"])
    );

    let positional = run(&["schema", "layout"], None);
    assert_eq!(positional.status.code(), Some(0));
    let value = parse_json(&positional);
    assert_eq!(value["data"]["command"], "layout");

    let all = run(&["schema"], None);
    assert_eq!(all.status.code(), Some(0));
    let value = parse_json(&all);
    assert_envelope(&value, true, "schema");
    assert_eq!(
        value["data"]["commands"].as_object().unwrap().len(),
        18,
        "all commands should have schemas"
    );

    let unknown = run(&["schema", "--command", "nope"], None);
    assert_error(&unknown, 2, "INVALID_ARGUMENT");
}

#[test]
fn parse_outline_links_footnotes_document_validate_work() {
    let path = temp_file("sample.md", SAMPLE.as_bytes());
    let path_str = path.to_str().unwrap();

    let parsed = run(&["parse", "--input", path_str], None);
    assert_eq!(parsed.status.code(), Some(0));
    let value = parse_json(&parsed);
    assert_envelope(&value, true, "parse");
    assert_eq!(value["data"]["source_len"], SAMPLE.len());
    assert!(!value["data"]["blocks"].as_array().unwrap().is_empty());
    assert!(!value["data"]["outline"].as_array().unwrap().is_empty());
    assert!(!value["data"]["definitions"].as_array().unwrap().is_empty());
    assert!(value["data"]["node_count"].as_u64().unwrap() > 5);

    // stdin produces the same parse payload as file input.
    let from_stdin = run(&["parse", "--input", "-"], Some(SAMPLE.as_bytes()));
    assert_eq!(from_stdin.status.code(), Some(0));
    assert_eq!(parse_json(&from_stdin)["data"], value["data"]);

    let outline = run(&["outline", "--input", path_str], None);
    assert_eq!(outline.status.code(), Some(0));
    let value = parse_json(&outline);
    assert_envelope(&value, true, "outline");
    assert_eq!(value["data"]["count"], 2);
    assert_eq!(value["data"]["items"][0]["depth"], 1);
    assert_eq!(value["data"]["items"][0]["text"], "一");
    assert_eq!(value["data"]["items"][1]["text"], "二");

    let links = run(&["links", "--input", path_str], None);
    assert_eq!(links.status.code(), Some(0));
    let value = parse_json(&links);
    assert_envelope(&value, true, "links");
    assert_eq!(value["data"]["counts"]["definitions"], 1);
    assert!(value["data"]["counts"]["links"].as_u64().unwrap() >= 2);
    assert_eq!(
        value["data"]["definitions"][0]["url"],
        "https://ref.example"
    );
    let kinds: Vec<&str> = value["data"]["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"link"));
    assert!(kinds.contains(&"reference"));
    assert!(kinds.contains(&"image"));

    let footnotes = run(&["footnotes", "--input", path_str], None);
    assert_eq!(footnotes.status.code(), Some(0));
    let value = parse_json(&footnotes);
    assert_envelope(&value, true, "footnotes");
    assert_eq!(value["data"]["counts"]["definitions"], 1);
    assert_eq!(value["data"]["counts"]["references"], 1);
    assert_eq!(value["data"]["counts"]["unresolved_references"], 0);
    assert_eq!(value["data"]["definitions"][0]["identifier"], "n");
    assert_eq!(value["data"]["definitions"][0]["number"], 1);
    assert_eq!(value["data"]["references"][0]["resolved"], true);
    assert_eq!(value["data"]["references"][0]["number"], 1);

    let document = run(&["document", "--input", path_str], None);
    assert_eq!(document.status.code(), Some(0));
    let value = parse_json(&document);
    assert_envelope(&value, true, "document");
    assert_eq!(value["data"]["eol"], "lf");
    assert!(value["data"]["block_count"].as_u64().unwrap() >= 5);
    assert!(value["data"]["semantic_hash"].is_string());
    assert_eq!(value["data"]["roundtrip"]["checked"], false);

    let roundtrip = run(
        &["document", "--input", path_str, "--check-roundtrip"],
        None,
    );
    assert_eq!(roundtrip.status.code(), Some(0));
    let value = parse_json(&roundtrip);
    assert_eq!(value["data"]["roundtrip"]["checked"], true);
    assert_eq!(value["data"]["roundtrip"]["ok"], true);
    assert_eq!(
        value["data"]["roundtrip"]["original_hash"],
        value["data"]["roundtrip"]["reimport_hash"]
    );

    let validate = run(&["validate", "--input", path_str, "--strict"], None);
    assert_eq!(validate.status.code(), Some(0));
    let value = parse_json(&validate);
    assert_envelope(&value, true, "validate");
    assert_eq!(value["data"]["ok"], true);
    assert_eq!(value["data"]["strict"], true);
    assert_eq!(value["data"]["diagnostics"], serde_json::json!([]));

    let empty = run(&["parse", "--input", "-"], Some(b""));
    assert_eq!(empty.status.code(), Some(0));
    let value = parse_json(&empty);
    assert_envelope(&value, true, "parse");
    assert_eq!(value["data"]["source_len"], 0);
    assert_eq!(value["data"]["blocks"], serde_json::json!([]));
}

#[test]
fn layout_and_scene_work_and_are_deterministic() {
    let path = temp_file("layout.md", SAMPLE.as_bytes());
    let path_str = path.to_str().unwrap();

    let first = run(&["layout", "--input", path_str, "--width", "320"], None);
    assert_eq!(first.status.code(), Some(0));
    let value = parse_json(&first);
    assert_envelope(&value, true, "layout");
    assert_eq!(value["data"]["width"], 320.0);
    assert_eq!(
        value["data"]["block_count"],
        value["data"]["blocks"].as_array().unwrap().len()
    );
    assert!(value["data"]["block_count"].as_u64().unwrap() >= 2);
    assert!(value["data"]["total_height"].as_f64().unwrap() > 0.0);
    for block in value["data"]["blocks"].as_array().unwrap() {
        // 链接引用定义两态零高(Q-241·D2),其余可见块高度恒正。
        assert!(block["height"].as_f64().unwrap() >= 0.0);
        assert!(block["item_count"].is_u64());
    }
    let media = value["data"]["media_requests"].as_array().unwrap();
    assert!(!media.is_empty());
    assert_eq!(media[0]["source"], "https://example.com/a.png");
    assert_eq!(media[0]["origin"], "remote");
    assert_eq!(media[0]["format"], "bitmap");

    let second = run(&["layout", "--input", path_str, "--width", "320"], None);
    assert_eq!(
        first.stdout, second.stdout,
        "layout output must be byte-stable"
    );

    let styled = run(
        &[
            "layout",
            "--input",
            path_str,
            "--width=360",
            "--font-size",
            "20",
            "--line-height",
            "1.8",
            "--dark",
            "--editing",
        ],
        None,
    );
    assert_eq!(styled.status.code(), Some(0));
    let value = parse_json(&styled);
    assert_eq!(value["data"]["width"], 360.0);
    assert_eq!(value["data"]["font_size"], 20);
    assert_eq!(value["data"]["dark"], true);
    assert_eq!(value["data"]["editing"], true);

    let metrics_inline = run(
        &[
            "layout",
            "--input",
            path_str,
            "--width",
            "320",
            "--metrics",
            "{\"cell\":0.7,\"widths\":{\"A\":0.9}}",
        ],
        None,
    );
    assert_eq!(metrics_inline.status.code(), Some(0));
    let metrics_file = temp_file("metrics.json", b"{\"ascent\":0.9,\"descent\":0.25}");
    let metrics_file_run = run(
        &[
            "layout",
            "--input",
            path_str,
            "--metrics",
            metrics_file.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(metrics_file_run.status.code(), Some(0));

    let bad_metrics = run(&["layout", "--input", path_str, "--metrics", "{bad"], None);
    assert_error(&bad_metrics, 2, "INVALID_ARGUMENT");
    let unknown_metrics = run(
        &["layout", "--input", path_str, "--metrics", "{\"bogus\":1}"],
        None,
    );
    assert_error(&unknown_metrics, 2, "INVALID_ARGUMENT");
    let bad_font = run(&["layout", "--input", path_str, "--font-size", "99"], None);
    assert_error(&bad_font, 2, "INVALID_ARGUMENT");

    let scene_first = run(&["scene", "--input", path_str, "--width", "320"], None);
    assert_eq!(scene_first.status.code(), Some(0));
    let value = parse_json(&scene_first);
    assert_envelope(&value, true, "scene");
    assert!(value["data"]["ops"]["count"].as_u64().unwrap() > 0);
    assert!(value["data"]["ops"]["kinds"]["text"].as_u64().unwrap() > 0);
    assert!(value["data"]["a11y"]["count"].as_u64().unwrap() > 0);
    assert!(value["data"]["hits"]["kinds"].is_object());
    assert!(value["data"]["media_requests"].is_array());
    assert_eq!(value["data"]["viewport"]["top"], 0.0);

    let scene_second = run(&["scene", "--input", path_str, "--width", "320"], None);
    assert_eq!(
        scene_first.stdout, scene_second.stdout,
        "scene output must be byte-stable"
    );

    let viewport = run(&["scene", "--input", path_str, "--viewport", "0,100"], None);
    assert_eq!(viewport.status.code(), Some(0));
    let value = parse_json(&viewport);
    assert_eq!(value["data"]["viewport"]["bottom"], 100.0);

    let bad_viewport = run(&["scene", "--input", path_str, "--viewport", "10"], None);
    assert_error(&bad_viewport, 2, "INVALID_ARGUMENT");
}

#[test]
fn errors_and_exit_codes_follow_contract() {
    let path = temp_file("errors.md", b"# ok\n");
    let path_str = path.to_str().unwrap();

    let unknown = run(&["does-not-exist"], None);
    assert_error(&unknown, 2, "INVALID_ARGUMENT");

    let missing_input = run(&["parse"], None);
    assert_error(&missing_input, 2, "INVALID_ARGUMENT");

    let missing_file = run(
        &["parse", "--input", "definitely-not-a-file-aimio.md"],
        None,
    );
    assert_error(&missing_file, 4, "NOT_FOUND");

    let unknown_option = run(&["parse", "--input", path_str, "--bogus"], None);
    assert_error(&unknown_option, 2, "INVALID_ARGUMENT");

    let bad_format = run(&["parse", "--input", path_str, "--format", "xml"], None);
    assert_error(&bad_format, 2, "INVALID_ARGUMENT");

    let bad_utf8 = run(&["parse", "--input", "-"], Some(&[0xff, 0xfe, 0xfd]));
    let value = assert_error(&bad_utf8, 2, "INVALID_INPUT");
    assert_eq!(value["command"], "parse");

    // Known parser panic input must become a stable structured error, not a crash.
    let panic_path = temp_file("panic.md", b"a\n===\n---\nb\n===");
    let panic_run = run(&["parse", "--input", panic_path.to_str().unwrap()], None);
    let value = assert_error(&panic_run, 2, "INVALID_INPUT");
    assert_eq!(value["error"]["details"]["kind"], "panic");

    let validate_bad = run(&["validate", "--input", panic_path.to_str().unwrap()], None);
    let value = assert_error(&validate_bad, 2, "INVALID_INPUT");
    let diagnostics = value["error"]["details"]["diagnostics"]
        .as_array()
        .expect("diagnostics array");
    assert_eq!(diagnostics[0]["code"], "parse_error");
    assert_eq!(value["error"]["details"]["ok"], false);

    let unsupported = run(&["version", "--schema-version", "2"], None);
    assert_error(&unsupported, 3, "UNSUPPORTED");

    let oversized_bytes = vec![b'a'; 16 * 1024 * 1024 + 1];
    let oversized = temp_file("oversized.md", &oversized_bytes);
    let too_large = run(&["parse", "--input", oversized.to_str().unwrap()], None);
    assert_error(&too_large, 3, "INPUT_TOO_LARGE");

    let out_path = temp_file("out.json", b"");
    let output_run = run(
        &[
            "parse",
            "--input",
            path_str,
            "--output",
            out_path.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(output_run.status.code(), Some(0));
    assert!(output_run.stdout.is_empty());
    let written = fs::read_to_string(&out_path).expect("read output file");
    let value: Value = serde_json::from_str(&written).expect("output file is JSON");
    assert_envelope(&value, true, "parse");

    let jsonl = run(&["parse", "--input", path_str, "--format", "jsonl"], None);
    assert_eq!(jsonl.status.code(), Some(0));
    let stdout = String::from_utf8(jsonl.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 1);
    let value: Value = serde_json::from_str(&stdout).unwrap();
    assert_envelope(&value, true, "parse");
}

#[test]
fn version_help_and_text_format() {
    let version = run(&["version"], None);
    assert_eq!(version.status.code(), Some(0));
    let value = parse_json(&version);
    assert_envelope(&value, true, "version");
    assert_eq!(value["data"]["name"], "aimio-core");
    assert_eq!(value["data"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(value["data"]["schema"], "aimio.core/v1");

    let version_text = run(&["version", "--format", "text"], None);
    assert_eq!(version_text.status.code(), Some(0));
    let text = String::from_utf8(version_text.stdout).unwrap();
    assert!(text.starts_with("aimio-core "));
    assert!(!text.starts_with('{'));

    let help = run(&["help"], None);
    assert_eq!(help.status.code(), Some(0));
    let value = parse_json(&help);
    assert_envelope(&value, true, "help");
    assert!(value["data"]["usage"].is_string());
    assert!(value["data"]["text"].as_str().unwrap().contains("Usage:"));

    let help_text = run(&["--help", "--format", "text"], None);
    assert_eq!(help_text.status.code(), Some(0));
    let text = String::from_utf8(help_text.stdout).unwrap();
    assert!(text.contains("Usage:"));

    let sub_help = run(&["parse", "--help"], None);
    assert_eq!(sub_help.status.code(), Some(0));
    let value = parse_json(&sub_help);
    assert_envelope(&value, true, "help");

    let no_args = run(&[], None);
    assert_eq!(no_args.status.code(), Some(0));
    let value = parse_json(&no_args);
    assert_envelope(&value, true, "help");

    let capabilities = run(&["capabilities"], None);
    let capabilities_again = run(&["capabilities"], None);
    assert_eq!(capabilities.stdout, capabilities_again.stdout);
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read src dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.is_dir() {
            collect_rs(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn dependency_guard_no_ui_crates_in_manifest_or_source() {
    let manifest = include_str!("../Cargo.toml").to_lowercase();
    assert!(manifest.contains("name = \"aimio-cli\""));
    assert!(manifest.contains("name = \"aimio-core\""));
    assert!(manifest.contains("publish = false"));
    assert!(manifest.contains("aimio-markdown.workspace = true"));
    assert!(manifest.contains("serde_json.workspace = true"));
    for forbidden in ["cpui", "aimio-app", "aimio_app"] {
        assert!(
            !manifest.contains(forbidden),
            "Cargo.toml must not reference {forbidden}"
        );
    }

    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_rs(&src, &mut files);
    assert!(!files.is_empty());
    for file in files {
        let content = fs::read_to_string(&file)
            .expect("read source file")
            .to_lowercase();
        for forbidden in ["cpui", "aimio-app", "aimio_app"] {
            assert!(
                !content.contains(forbidden),
                "{} must not reference {forbidden}",
                file.display()
            );
        }
    }
}
