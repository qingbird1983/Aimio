//! Q-205-B：`edit` / `export` / `batch` 三命令契约测试。

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{Value, json};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "aimio-core-q205b-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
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

fn top_blocks(path: &Path) -> Vec<(u64, String)> {
    let value = run_ok(&["document", "--input", path.to_str().unwrap()], None);
    value["data"]["blocks"]
        .as_array()
        .expect("blocks")
        .iter()
        .map(|block| {
            (
                block["id"].as_u64().expect("id"),
                block["kind"].as_str().expect("kind").to_owned(),
            )
        })
        .collect()
}

fn ops_arg(ops: &Value) -> String {
    serde_json::to_string(ops).expect("serialize ops")
}

/// 首个未勾选 task item 的块 id（任务项是 `list` 顶层块的 `list_item` 子块）。
fn first_task_item_id(path: &Path) -> u64 {
    let value = run_ok(&["document", "--input", path.to_str().unwrap()], None);
    for block in value["data"]["blocks"].as_array().expect("blocks") {
        for child in block["children"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[])
        {
            if child["kind"] == "list_item" {
                return child["id"].as_u64().expect("id");
            }
        }
    }
    panic!("no task list item in the document");
}

#[test]
fn edit_applies_sequence_of_format_block_and_query_ops() {
    let path = temp_file(
        "edit-seq.md",
        b"# Title\n\nalpha beta gamma\n\nsecond\n\nthird\n",
    );
    let blocks = top_blocks(&path);
    let heading = blocks[0].0;
    let paragraph = blocks[1].0;
    let second = blocks[2].0;
    let third = blocks[3].0;
    let ops = json!([
        {"op": "replace_all", "query": "beta", "replacement": "BETA"},
        {"op": "toggle_format", "mark": "bold", "selection": {
            "anchor": {"block": paragraph, "offset": 0},
            "caret": {"block": paragraph, "offset": 5}
        }},
        {"op": "set_link", "url": "https://example.com", "selection": {
            "anchor": {"block": paragraph, "offset": 6},
            "caret": {"block": paragraph, "offset": 10}
        }},
        {"op": "set_block_kind", "block": second, "target": "heading-2"},
        {"op": "move_block", "block": third, "direction": "up"},
        {"op": "block_markdown", "block": heading}
    ]);
    let value = run_ok(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_arg(&ops),
        ],
        None,
    );
    assert_eq!(value["schema"], "aimio.core/v1");
    assert_eq!(value["command"], "edit");
    assert_eq!(value["data"]["changed"], true);
    assert_eq!(value["data"]["ops_applied"], 6);
    let expected = "# Title\n\n**alpha** [BETA](https://example.com) gamma\n\nthird\n\n## second";
    assert_eq!(value["data"]["markdown"], expected);
    assert_eq!(value["data"]["block_count"], 4);
    let results = value["data"]["results"].as_array().expect("results");
    assert_eq!(results.len(), 6);
    assert_eq!(results[5]["op"], "block_markdown");
    assert_eq!(results[5]["outputs"]["markdown"], "# Title");
    assert_eq!(results[0]["changed"], true);

    let text = run_text(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_arg(&ops),
            "--format",
            "text",
        ],
        None,
    );
    assert_eq!(text.trim_end(), expected);
}

#[test]
fn edit_supports_inline_edits_and_block_ops() {
    let path = temp_file("edit-inline.md", b"abc\n\nkeep\n\ndrop\n");
    let blocks = top_blocks(&path);
    let (first, drop_block) = (blocks[0].0, blocks[2].0);
    let select = |start: u64, end: u64| {
        json!({
            "anchor": {"block": first, "offset": start},
            "caret": {"block": first, "offset": end}
        })
    };
    let cases = [
        (
            json!({"op": "insert_text", "text": "X", "selection": select(1, 1)}),
            "aXbc",
        ),
        (
            json!({"op": "delete_selection", "selection": select(0, 1)}),
            "bc",
        ),
        (
            json!({"op": "paste", "text": "XY", "selection": select(0, 0)}),
            "XYabc",
        ),
        (
            json!({"op": "apply_link", "text": "site", "url": "https://x.test", "selection": select(0, 3)}),
            "[site](https://x.test)",
        ),
        (
            json!({"op": "set_link", "url": null, "selection": select(0, 3)}),
            "abc",
        ),
    ];
    for (op, expected_fragment) in cases {
        let value = run_ok(
            &[
                "edit",
                "--input",
                path.to_str().unwrap(),
                "--ops",
                &ops_arg(&json!([op])),
            ],
            None,
        );
        let markdown = value["data"]["markdown"].as_str().expect("markdown");
        assert!(
            markdown.contains(expected_fragment),
            "op {op} => {markdown}"
        );
    }
    let value = run_ok(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_arg(&json!([{"op": "delete_block", "block": drop_block}])),
        ],
        None,
    );
    let markdown = value["data"]["markdown"].as_str().expect("markdown");
    assert!(markdown.contains("abc"));
    assert!(!markdown.contains("drop"));
}

#[test]
fn edit_supports_source_table_and_callout_ops() {
    let path = temp_file(
        "edit-blocks.md",
        b"> [!NOTE] Old\n> body\n\n```rust\nfn main() {}\n```\n\n$$\nx^2\n$$\n\n| A | B |\n|---|---|\n| 1 | 2 |\n",
    );
    let blocks = top_blocks(&path);
    let kinds: Vec<&str> = blocks.iter().map(|(_, kind)| kind.as_str()).collect();
    assert_eq!(kinds, ["blockquote", "code_block", "math_block", "table"]);
    let (quote, code, math, table) = (blocks[0].0, blocks[1].0, blocks[2].0, blocks[3].0);
    let ops = json!([
        {"op": "set_callout_head", "block": quote, "kind": "warning", "title": "New"},
        {"op": "set_code_language", "block": code, "lang": "python"},
        {"op": "edit_source_block", "block": math, "text": "y^2"},
        {"op": "table_edit", "block": table, "row": 0, "col": 0, "action": "set-align", "align": "center"},
        {"op": "table_edit", "block": table, "row": 0, "col": 0, "action": "insert-row-below"}
    ]);
    let value = run_ok(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_arg(&ops),
        ],
        None,
    );
    let markdown = value["data"]["markdown"].as_str().expect("markdown");
    assert!(markdown.contains("> [!WARNING] New"), "{markdown}");
    assert!(markdown.contains("```python"), "{markdown}");
    assert!(
        markdown.contains("y^2") && !markdown.contains("x^2"),
        "{markdown}"
    );
    assert!(markdown.contains(":---:"), "{markdown}");
    assert!(markdown.contains("| 1 | 2 |"), "{markdown}");
    assert_eq!(value["data"]["results"].as_array().unwrap().len(), 5);
}

#[test]
fn edit_writes_only_on_explicit_flags_and_failures_leave_files_untouched() {
    let path = temp_file("edit-write.md", b"# T\n\nold\n");
    let ops = ops_arg(&json!([{"op": "replace_all", "query": "old", "replacement": "new"}]));
    let ops_derived =
        ops_arg(&json!([{"op": "replace_all", "query": "new", "replacement": "derived"}]));

    let output = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops,
            "--in-place",
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(0));
    let value = parse_json(&output);
    assert_eq!(value["data"]["in_place"], true);
    assert_eq!(fs::read_to_string(&path).unwrap(), "# T\n\nnew\n");
    let names: Vec<_> = fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        names,
        ["edit-write.md"],
        "in-place write must not leave temp files"
    );

    // --in-place with stdin input / with --output are rejected.
    let stdin_ops = json!([{"op": "replace_all", "query": "new", "replacement": "x"}]);
    let stdin_run = run(
        &[
            "edit",
            "--input",
            "-",
            "--ops",
            &ops_arg(&stdin_ops),
            "--in-place",
        ],
        Some(b"# T\n\nnew\n"),
    );
    assert_error(&stdin_run, 2, "INVALID_ARGUMENT");
    let out_path = path.parent().unwrap().join("out.md");
    let both = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_arg(&stdin_ops),
            "--in-place",
            "--output",
            out_path.to_str().unwrap(),
        ],
        None,
    );
    assert_error(&both, 2, "INVALID_ARGUMENT");

    // --format text --output writes derived markdown; failing op leaves the source unchanged.
    let out_text = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_derived,
            "--format",
            "text",
            "--output",
            out_path.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(out_text.status.code(), Some(0));
    assert!(out_text.stdout.is_empty());
    assert_eq!(fs::read_to_string(&out_path).unwrap(), "# T\n\nderived\n");

    let source_before = fs::read_to_string(&path).unwrap();
    let failing = json!([
        {"op": "replace_all", "query": "new", "replacement": "changed"},
        {"op": "delete_block", "block": 999999}
    ]);
    let failed = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_arg(&failing),
            "--in-place",
        ],
        None,
    );
    let error = assert_error(&failed, 2, "INVALID_INPUT");
    assert_eq!(error["error"]["details"]["op_index"], 1);
    assert_eq!(error["error"]["details"]["op"], "delete_block");
    assert_eq!(error["error"]["details"]["applied_before"], 1);
    assert_eq!(fs::read_to_string(&path).unwrap(), source_before);

    // Ops can be read from stdin when --input is a file.
    let stdin_ops_arg =
        ops_arg(&json!([{"op": "replace_all", "query": "new", "replacement": "final"}]));
    let from_stdin = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            "-",
            "--format",
            "text",
        ],
        Some(stdin_ops_arg.as_bytes()),
    );
    assert_eq!(from_stdin.status.code(), Some(0));
    assert_eq!(
        String::from_utf8(from_stdin.stdout).unwrap().trim_end(),
        "# T\n\nfinal"
    );

    // Invalid argument / input cases.
    let bad_json = run(
        &["edit", "--input", path.to_str().unwrap(), "--ops", "{bad"],
        None,
    );
    assert_error(&bad_json, 2, "INVALID_ARGUMENT");
    let unknown_op = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_arg(&json!([{"op": "bogus"}])),
        ],
        None,
    );
    assert_error(&unknown_op, 2, "INVALID_ARGUMENT");
    let missing_ops = run(&["edit", "--input", path.to_str().unwrap()], None);
    assert_error(&missing_ops, 2, "INVALID_ARGUMENT");
    let missing_input = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            &ops_arg(
                &json!([{"op": "toggle_format", "mark": "bold", "selection": {
                    "anchor": {"block": 1, "offset": 0},
                    "caret": {"block": 1, "offset": 0}
                }}]),
            ),
        ],
        None,
    );
    let error = assert_error(&missing_input, 2, "INVALID_INPUT");
    assert_eq!(error["error"]["details"]["op_index"], 0);
    assert_eq!(error["error"]["details"]["op"], "toggle_format");
}

#[test]
fn export_supports_markdown_text_html_and_protects_the_source() {
    let path = temp_file(
        "export.md",
        b"# Title\n\nHello **bold** [link](https://example.com) `code`.\n\n- one\n- two\n",
    );
    let path_str = path.to_str().unwrap();

    let markdown = run_ok(&["export", "--input", path_str, "--to", "markdown"], None);
    assert_eq!(markdown["command"], "export");
    assert_eq!(markdown["data"]["format"], "markdown");
    assert_eq!(
        markdown["data"]["content"],
        "# Title\n\nHello **bold** [link](https://example.com) `code`.\n\n- one\n- two"
    );

    let text = run_ok(&["export", "--input", path_str, "--to", "text"], None);
    assert_eq!(
        text["data"]["content"],
        "Title\n\nHello bold link code.\n\n- one\n- two"
    );

    let html = run_ok(&["export", "--input", path_str, "--to", "html"], None);
    let content = html["data"]["content"].as_str().unwrap();
    assert!(content.contains("<h1>Title</h1>"), "{content}");
    assert!(content.contains("<strong>bold</strong>"), "{content}");
    assert!(
        content.contains("<a href=\"https://example.com\">link</a>"),
        "{content}"
    );
    assert!(content.contains("<code>code</code>"), "{content}");
    assert!(content.contains("<li><p>one</p></li>"), "{content}");

    let plain = run_text(
        &[
            "export", "--input", path_str, "--to", "text", "--format", "text",
        ],
        None,
    );
    assert_eq!(
        plain.trim_end(),
        "Title\n\nHello bold link code.\n\n- one\n- two"
    );

    let out = path.parent().unwrap().join("out.html");
    let written = run(
        &[
            "export",
            "--input",
            path_str,
            "--to",
            "html",
            "--format",
            "text",
            "--output",
            out.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(written.status.code(), Some(0));
    assert!(written.stdout.is_empty());
    assert!(fs::read_to_string(&out).unwrap().contains("<h1>Title</h1>"));

    let same = run(
        &[
            "export", "--input", path_str, "--to", "text", "--output", path_str,
        ],
        None,
    );
    assert_error(&same, 2, "INVALID_ARGUMENT");
    let missing_to = run(&["export", "--input", path_str], None);
    assert_error(&missing_to, 2, "INVALID_ARGUMENT");
    let bad_to = run(&["export", "--input", path_str, "--to", "pdf"], None);
    assert_error(&bad_to, 2, "INVALID_ARGUMENT");
}

#[test]
fn batch_processes_jsonl_requests_and_isolates_line_errors() {
    let path = temp_file("batch.md", b"# T\n\nalpha beta\n");
    let path_str = path.to_str().unwrap();
    let edit_ops = json!([{"op": "replace_all", "query": "beta", "replacement": "BETA"}]);
    let requests = [
        json!({"id": "a", "command": "parse", "args": {"input": path_str}}).to_string(),
        "{not json".to_owned(),
        json!({"id": "b", "command": "export", "args": {"input": path_str, "to": "text"}})
            .to_string(),
        json!({"id": "c", "command": "edit", "args": {"input": path_str, "ops": edit_ops}})
            .to_string(),
        json!({"id": "d", "command": "does-not-exist"}).to_string(),
        json!({"id": "e", "command": "edit", "args": {"input": path_str, "ops": "not-json"}})
            .to_string(),
        json!({"id": "f", "command": "batch", "args": {"input": path_str}}).to_string(),
        json!({"id": 7, "command": "version"}).to_string(),
    ];
    let input = requests.join("\n") + "\n";

    let output = run(&["batch", "--input", "-"], Some(input.as_bytes()));
    assert_eq!(
        output.status.code(),
        Some(0),
        "batch exits 0 on per-line errors"
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("json line"))
        .collect();
    assert_eq!(lines.len(), 8, "one response per request line");
    assert_eq!(lines[0]["id"], "a");
    assert_eq!(lines[0]["schema"], "aimio.core/v1");
    assert_eq!(lines[0]["ok"], true);
    assert_eq!(lines[0]["command"], "parse");
    assert_eq!(lines[1]["id"], Value::Null);
    assert_eq!(lines[1]["ok"], false);
    assert_eq!(lines[1]["error"]["code"], "INVALID_INPUT");
    assert_eq!(lines[2]["id"], "b");
    assert_eq!(lines[2]["ok"], true);
    assert_eq!(lines[2]["data"]["content"], "T\n\nalpha beta");
    assert_eq!(lines[3]["id"], "c");
    assert_eq!(lines[3]["ok"], true);
    assert!(
        lines[3]["data"]["markdown"]
            .as_str()
            .unwrap()
            .contains("BETA")
    );
    assert_eq!(lines[4]["id"], "d");
    assert_eq!(lines[4]["ok"], false);
    assert_eq!(lines[4]["error"]["code"], "INVALID_ARGUMENT");
    assert_eq!(lines[5]["id"], "e");
    assert_eq!(lines[5]["ok"], false);
    assert_eq!(lines[5]["error"]["code"], "INVALID_ARGUMENT");
    assert_eq!(lines[6]["id"], "f");
    assert_eq!(lines[6]["ok"], false);
    assert_eq!(lines[6]["error"]["code"], "INVALID_ARGUMENT");
    assert_eq!(lines[7]["id"], 7);
    assert_eq!(lines[7]["ok"], true);

    let out = path.parent().unwrap().join("responses.jsonl");
    let written = run(
        &["batch", "--input", "-", "--output", out.to_str().unwrap()],
        Some(input.as_bytes()),
    );
    assert_eq!(written.status.code(), Some(0));
    assert!(written.stdout.is_empty());
    assert_eq!(fs::read_to_string(&out).unwrap(), stdout);

    let bad_format = run(&["batch", "--input", "-", "--format", "text"], Some(b""));
    assert_error(&bad_format, 2, "INVALID_ARGUMENT");
}

#[test]
fn capabilities_schema_and_help_cover_new_commands() {
    let capabilities = run_ok(&["capabilities"], None);
    let features = capabilities["data"]["features"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>();
    for expected in ["edit-ops", "export-markdown-text-html", "batch-jsonl"] {
        assert!(features.contains(&expected), "missing feature {expected}");
    }
    let schema = run_ok(&["schema", "--command", "edit"], None);
    assert_eq!(schema["data"]["input"]["required"], json!(["input", "ops"]));
    assert_eq!(
        schema["data"]["input"]["properties"]["in-place"]["type"],
        "boolean"
    );
    let export = run_ok(&["schema", "--command", "export"], None);
    assert_eq!(export["data"]["input"]["required"], json!(["input", "to"]));
    assert_eq!(
        export["data"]["input"]["properties"]["to"]["enum"],
        json!(["markdown", "text", "html"])
    );
    let batch = run_ok(&["schema", "--command", "batch"], None);
    assert_eq!(batch["data"]["input"]["required"], json!(["input"]));
    assert_eq!(
        batch["data"]["input"]["properties"]["format"]["enum"],
        json!(["jsonl"])
    );
    let help = run_text(&["help", "--format", "text"], None);
    assert!(help.contains("edit"));
    assert!(help.contains("export"));
    assert!(help.contains("batch"));
    assert!(help.contains("--ops"));
    assert!(help.contains("--to"));
    assert!(help.contains("--in-place"));
}

/// 审计 39 Should 4（+ Should 2 残留观察）：零改动 `--in-place` 不重写原文件
/// （mtime 不动），正常完成后目录里不残留任何原子写临时文件。
#[test]
fn edit_in_place_skips_rewrite_when_content_is_unchanged() {
    let dir = temp_dir();
    let path = dir.join("doc.md");
    fs::write(&path, b"# T\n\nalpha beta\n").expect("seed");
    let before = fs::metadata(&path).unwrap().modified().unwrap();

    let value = run_ok(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            "[]",
            "--in-place",
        ],
        None,
    );
    assert_eq!(value["data"]["in_place"], true);
    assert_eq!(fs::read_to_string(&path).unwrap(), "# T\n\nalpha beta\n");
    let after = fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(before, after, "a no-op edit must not rewrite the file");

    let leftovers: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.contains(".tmp-") || name.ends_with(".aimio-tmp")
        })
        .collect();
    assert!(
        leftovers.is_empty(),
        "no temp residue expected: {leftovers:?}"
    );
}

/// 审计 39 Should 4：`--output` 派生文件不得指回源文件（与 export/settings 同一道闸）。
#[test]
fn edit_output_must_not_point_at_source() {
    let path = temp_file("edit-alias.md", b"# T\n");
    let output = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--output",
            path.to_str().unwrap(),
            "--ops",
            "[]",
        ],
        None,
    );
    assert_eq!(
        output.status.code(),
        Some(2),
        "rewriting the source via --output must fail"
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "# T\n",
        "the source file must stay untouched"
    );
}

/// 审计 39 Nice 17：`set_callout_head` 的 `kind` 省略 = 清除 callout 头；
/// 后端 `toggle_task` 接入 op 集（目标块是 list 的 task item 子块）。
#[test]
fn edit_clears_callout_and_toggles_task_via_ops() {
    let path = temp_file(
        "edit-clear-callout.md",
        b"> [!WARNING] Head\n> body\n\n- [ ] todo\n",
    );
    let blocks = top_blocks(&path);
    assert_eq!(blocks.len(), 2);
    let quote = blocks[0].0;
    let task = first_task_item_id(&path);
    let ops = ops_arg(&json!([
        {"op": "set_callout_head", "block": quote},
        {"op": "toggle_task", "block": task}
    ]));
    let value = run_ok(
        &["edit", "--input", path.to_str().unwrap(), "--ops", &ops],
        None,
    );
    let markdown = value["data"]["markdown"].as_str().expect("markdown");
    assert!(
        markdown.contains("> body") && !markdown.contains("[!WARNING]"),
        "the callout head must be cleared: {markdown}"
    );
    assert!(
        markdown.contains("- [x] todo"),
        "toggle_task must check the item: {markdown}"
    );
}

/// 审计 40·5：零 op（state.changed=false）+ roundtrip 不保真原文（setext 标题会被
/// 导出规范化为 ATX）时，--in-place 不得静默改写——「原文仅由真实生效的编辑写回」。
#[test]
fn edit_in_place_with_zero_ops_keeps_unfaithful_source_untouched() {
    let path = temp_file("edit-inplace-noop.md", b"Title\n=====\n\nbody\n");
    let output = run(
        &[
            "edit",
            "--input",
            path.to_str().unwrap(),
            "--ops",
            "[]",
            "--in-place",
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(0));
    let value = parse_json(&output);
    assert_eq!(value["data"]["changed"], false);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "Title\n=====\n\nbody\n",
        "zero ops must not rewrite a roundtrip-unfaithful source"
    );
}

/// 审计 40·7：`--paragraph-spacing` 进入排版（与 app 预览同一 from_reading_with_spacing），
/// layout 输出回显参数且块间距按段距变化。
#[test]
fn layout_paragraph_spacing_changes_block_gap() {
    let path = temp_file("layout-spacing.md", b"P1\n\nP2\n");
    let input = path.to_str().unwrap();
    let top2 = |extra: &[&str]| -> f32 {
        let mut args = vec!["layout", "--input", input];
        args.extend_from_slice(extra);
        let value = run_ok(&args, None);
        let blocks = value["data"]["blocks"].as_array().expect("blocks");
        blocks[1]["top"].as_f64().expect("top") as f32
    };
    let default = top2(&[]);
    let loose = top2(&["--paragraph-spacing", "20"]);
    // 段距 8→20：第二块 top 前移 12（15 号标准档 z=1）。
    assert!(
        (default + 12.0 - loose).abs() < 0.01,
        "gap {default} -> {loose}"
    );
    // 参数回显锁定。
    let echo = run_ok(
        &["layout", "--input", input, "--paragraph-spacing", "3"],
        None,
    );
    assert_eq!(echo["data"]["paragraph_spacing"].as_f64(), Some(3.0));
}

/// 审计 40·8：`--summary` 在 JSONL 流末尾追加一行汇总 envelope；默认流保持纯逐行。
#[test]
fn batch_summary_appends_counts_line() {
    let path = temp_file("batch-summary.md", b"# T\n\nbody\n");
    let input = path.to_str().unwrap();
    let input_json = format!("{input:?}");
    let ok_line = format!(r#"{{"id":1,"command":"document","args":{{"input":{input_json}}}}}"#);
    let bad_line = r#"{"id":2,"command":"edit","args":{"ops":"[]"}}"#;
    let lines = format!("{ok_line}\n{bad_line}\n");
    // 无 --summary：纯逐行流。
    let plain = run(
        &["batch", "--input", "-", "--format", "jsonl"],
        Some(lines.as_bytes()),
    );
    assert_eq!(plain.status.code(), Some(0));
    let plain_text = String::from_utf8(plain.stdout).unwrap();
    assert_eq!(plain_text.lines().count(), 2, "no summary line by default");
    // 带 --summary：第三行汇总。
    let with = run(
        &["batch", "--input", "-", "--format", "jsonl", "--summary"],
        Some(lines.as_bytes()),
    );
    assert_eq!(with.status.code(), Some(0));
    let text = String::from_utf8(with.stdout).unwrap();
    let last = text.lines().last().expect("summary line");
    let value: serde_json::Value = serde_json::from_str(last).expect("json");
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["requests"], 2);
    assert_eq!(value["data"]["ok"], 1);
    assert_eq!(value["data"]["failed"], 1);
}

/// 审计 45·5：只读命令 `--output` 指回 `--input` 必须拒绝，原文不得被覆盖。
#[test]
fn readonly_commands_reject_output_pointing_at_source() {
    let source = "# 标题\n\n正文段落。\n";
    let path = temp_file("readonly-source.md", source.as_bytes());
    let path_str = path.to_str().unwrap();
    for args in [
        vec![
            "translate",
            "--input",
            path_str,
            "--action",
            "plan",
            "--output",
            path_str,
        ],
        vec![
            "translate",
            "--input",
            path_str,
            "--action",
            "render",
            "--output",
            path_str,
        ],
        vec!["parse", "--input", path_str, "--output", path_str],
    ] {
        let output = run(&args, None);
        assert_error(&output, 2, "INVALID_ARGUMENT");
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            source,
            "source stays untouched for {args:?}"
        );
    }
}

#[test]
fn paragraph_spacing_zero_is_accepted() {
    // 审计 45 附录：核心范围 0..=24 / schema minimum 0，CLI 不得拒绝 0。
    let path = temp_file("layout-spacing-zero.md", b"P1\n\nP2\n");
    let input = path.to_str().unwrap();
    let zero = run_ok(
        &["layout", "--input", input, "--paragraph-spacing", "0"],
        None,
    );
    assert_eq!(zero["data"]["paragraph_spacing"].as_f64(), Some(0.0));
    // 负数仍拒绝。
    let error = run(
        &["layout", "--input", input, "--paragraph-spacing", "-1"],
        None,
    );
    assert_error(&error, 2, "INVALID_ARGUMENT");
}

#[test]
fn batch_inner_output_is_rejected_instead_of_silently_ignored() {
    // 审计 45 附录：batch 内层 output 无宿主可写，必须显式拒绝而不是 ok:true 丢文件。
    let dir = temp_dir();
    let src = dir.join("doc.md");
    fs::write(&src, "# 标题\n").unwrap();
    let out = dir.join("inner-out.json");
    let request = json!({
        "id": 7,
        "command": "parse",
        "args": { "input": src.to_str().unwrap(), "output": out.to_str().unwrap() }
    });
    let line = format!("{request}\n");
    let stdout = run_text(&["batch", "--input", "-"], Some(line.as_bytes()));
    let parsed: Value = serde_json::from_str(stdout.lines().next().unwrap()).unwrap();
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["error"]["code"], "INVALID_ARGUMENT");
    assert!(
        !out.exists(),
        "inner output must not silently write or vanish"
    );
}

#[test]
fn schema_and_help_describe_batch_summary_and_help_command() {
    // 审计 45 附录：batch --summary 进入自描述；help --command 被 schema 宣称后实际可用。
    let caps = run_ok(&["capabilities"], None);
    let commands = caps["data"]["commands"].as_array().expect("commands");
    let batch = commands
        .iter()
        .find(|entry| entry["name"] == "batch")
        .expect("batch doc");
    assert!(
        batch["options"]
            .as_array()
            .unwrap()
            .iter()
            .any(|option| option == "--summary"),
        "batch options list --summary: {batch}"
    );
    let schema = run_ok(&["schema", "--command", "batch"], None);
    assert!(
        schema["data"]["input"]["properties"]["summary"].is_object(),
        "batch input schema describes summary: {schema}"
    );
    let help = run_ok(&["help", "--command", "parse"], None);
    assert_eq!(help["data"]["requested_command"], "parse");
}
