//! `workspace`：工作区扫描 / 侧栏行 / 路径 / 链接 / 文件动作计划的只读域命令（Q-206）。
//!
//! CLI 只做参数解析、规格校验与序列化；扫描、侧栏行、路径与链接规则全部复用
//! `aimio-workspace` 公开入口，不写盘、不改文件。

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use aimio_config::ContentFormat;
use aimio_workspace::{
    Entry, Kind as EntryKind, LinkTarget, OpenTarget, RowKey, RowKind, SaveAsError, ScanOutcome,
    SectionId, absolute, build_rows, filter_outcome, markdown_targets, move_targets, native,
    next_path, open_target, plain, plan_save_as, relative_under, resolve_link, root_label,
    same_path, same_path_resolved, scan, valid_component,
};
use serde_json::{Map, Value, json};

use super::{Response, json_f32, read_input};
use crate::args::ParsedArgs;
use crate::error::{CliError, ErrorCode, io_error};

fn require_dir(input: &str) -> Result<PathBuf, CliError> {
    let path = PathBuf::from(input);
    match std::fs::metadata(&path) {
        Ok(metadata) if metadata.is_dir() => Ok(path),
        Ok(_) => Err(CliError::new(
            ErrorCode::InvalidInput,
            format!("workspace input is not a directory: {input}"),
        )),
        Err(error) => Err(io_error("read workspace directory", &error)),
    }
}

fn entry_kind(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Directory => "directory",
        EntryKind::File => "file",
    }
}

fn entry_json(entry: &Entry) -> Value {
    let mut node = Map::new();
    node.insert("name".to_owned(), json!(entry.name));
    node.insert("path".to_owned(), json!(entry.path.to_string_lossy()));
    node.insert("kind".to_owned(), json!(entry_kind(entry.kind)));
    node.insert("modified".to_owned(), json!(entry.modified));
    node.insert("created".to_owned(), json!(entry.created));
    node.insert("unloaded".to_owned(), json!(entry.unloaded));
    if entry.kind == EntryKind::Directory {
        let children: Vec<Value> = entry.children.iter().map(entry_json).collect();
        node.insert("children".to_owned(), Value::Array(children));
    }
    Value::Object(node)
}

fn count_entries(entries: &[Entry]) -> (usize, usize) {
    let mut total = 0;
    let mut files = 0;
    for entry in entries {
        total += 1;
        match entry.kind {
            EntryKind::File => files += 1,
            EntryKind::Directory => {
                let (child_total, child_files) = count_entries(&entry.children);
                total += child_total;
                files += child_files;
            }
        }
    }
    (total, files)
}

fn collect_files(entries: &[Entry], out: &mut Vec<String>) {
    for entry in entries {
        match entry.kind {
            EntryKind::File => out.push(entry.path.to_string_lossy().into_owned()),
            EntryKind::Directory => collect_files(&entry.children, out),
        }
    }
}

fn scan_action(input: &str) -> Result<Response, CliError> {
    let dir = require_dir(input)?;
    let abs = absolute(&native(&dir));
    let outcome = scan(&dir);
    let (entries, files) = count_entries(&outcome.entries);
    let mut text = Vec::new();
    collect_files(&outcome.entries, &mut text);
    let data = json!({
        "action": "scan",
        "root": abs.to_string_lossy(),
        "label": root_label(&abs),
        "truncated": outcome.truncated,
        "counts": {
            "entries": entries,
            "files": files,
            "directories": entries.saturating_sub(files)
        },
        "entries": outcome.entries.iter().map(entry_json).collect::<Vec<_>>()
    });
    Ok(Response::json(data).plain(text.join("\n")))
}

struct RowsSpec {
    workspaces: Vec<PathBuf>,
    expanded: BTreeSet<PathBuf>,
    library_expanded: bool,
    library_share: f32,
    formats: Option<Vec<ContentFormat>>,
}

fn parse_rows_spec(input: &str) -> Result<RowsSpec, CliError> {
    let path = Path::new(input);
    if input != "-" && path.is_dir() {
        let root = absolute(&native(path));
        let mut expanded = BTreeSet::new();
        expanded.insert(root.clone());
        return Ok(RowsSpec {
            workspaces: vec![root],
            expanded,
            library_expanded: true,
            library_share: 1.0,
            formats: None,
        });
    }
    let text = read_input(input)?;
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        CliError::new(
            ErrorCode::InvalidInput,
            format!("workspace rows spec is not valid JSON: {error}"),
        )
        .with_details(json!({ "line": error.line(), "column": error.column() }))
    })?;
    let object = value.as_object().ok_or_else(|| {
        CliError::new(
            ErrorCode::InvalidInput,
            "workspace rows spec must be a JSON object",
        )
    })?;
    let workspaces = object
        .get("workspaces")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            CliError::new(
                ErrorCode::InvalidInput,
                "workspace rows spec requires a `workspaces` array",
            )
        })?
        .iter()
        .map(|item| {
            item.as_str()
                .map(|raw| absolute(&native(Path::new(raw))))
                .ok_or_else(|| {
                    CliError::new(
                        ErrorCode::InvalidInput,
                        "workspace rows spec `workspaces` must contain path strings",
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let expanded = match object.get("expanded") {
        None | Some(Value::Null) => BTreeSet::new(),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(|raw| absolute(&native(Path::new(raw))))
                    .ok_or_else(|| {
                        CliError::new(
                            ErrorCode::InvalidInput,
                            "workspace rows spec `expanded` must contain path strings",
                        )
                    })
            })
            .collect::<Result<BTreeSet<_>, _>>()?,
        Some(_) => {
            return Err(CliError::new(
                ErrorCode::InvalidInput,
                "workspace rows spec `expanded` must be an array of path strings",
            ));
        }
    };
    let library_expanded = object
        .get("library_expanded")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let library_share = match object.get("library_share") {
        None | Some(Value::Null) => 1.0,
        Some(Value::Number(number)) => {
            number.as_f64().map(|value| value as f32).ok_or_else(|| {
                CliError::new(
                    ErrorCode::InvalidInput,
                    "workspace rows spec `library_share` must be a number",
                )
            })?
        }
        Some(_) => {
            return Err(CliError::new(
                ErrorCode::InvalidInput,
                "workspace rows spec `library_share` must be a number",
            ));
        }
    };
    let formats = match object.get("formats") {
        None | Some(Value::Null) => None,
        Some(Value::Array(items)) => {
            let mut formats = Vec::new();
            for item in items {
                match item.as_str() {
                    Some("md") => {
                        if !formats.contains(&ContentFormat::Md) {
                            formats.push(ContentFormat::Md);
                        }
                    }
                    _ => {
                        return Err(CliError::new(
                            ErrorCode::InvalidInput,
                            "workspace rows spec `formats` supports only \"md\"",
                        ));
                    }
                }
            }
            Some(formats)
        }
        Some(_) => {
            return Err(CliError::new(
                ErrorCode::InvalidInput,
                "workspace rows spec `formats` must be an array",
            ));
        }
    };
    Ok(RowsSpec {
        workspaces,
        expanded,
        library_expanded,
        library_share,
        formats,
    })
}

fn row_key_json(key: &RowKey) -> Value {
    match key {
        RowKey::Section(SectionId::Home) => json!({ "kind": "section", "id": "home" }),
        RowKey::Section(SectionId::Library) => json!({ "kind": "section", "id": "library" }),
        RowKey::Workspace(path) => {
            json!({ "kind": "workspace", "path": path.to_string_lossy() })
        }
        RowKey::Entry(path) => json!({ "kind": "entry", "path": path.to_string_lossy() }),
        RowKey::LibraryEmpty => json!({ "kind": "library-empty" }),
    }
}

fn row_kind_json(kind: &RowKind) -> Value {
    match kind {
        RowKind::SectionHome => json!({ "type": "section-home" }),
        RowKind::SectionLibrary => json!({ "type": "section-library" }),
        RowKind::LibraryEmpty => json!({ "type": "library-empty" }),
        RowKind::LibraryFormatEmpty => json!({ "type": "library-format-empty" }),
        RowKind::Workspace {
            root,
            label,
            expanded,
            truncated,
        } => json!({
            "type": "workspace",
            "root": root.to_string_lossy(),
            "label": label,
            "expanded": expanded,
            "truncated": truncated
        }),
        RowKind::WorkspaceDetailRoot {
            root,
            label,
            truncated,
        } => json!({
            "type": "workspace-detail-root",
            "root": root.to_string_lossy(),
            "label": label,
            "truncated": truncated
        }),
        RowKind::Entry {
            path,
            name,
            kind,
            expanded,
        } => json!({
            "type": "entry",
            "path": path.to_string_lossy(),
            "name": name,
            "kind": entry_kind(*kind),
            "expanded": expanded
        }),
    }
}

fn row_text(kind: &RowKind) -> String {
    match kind {
        RowKind::SectionHome => "Home".to_owned(),
        RowKind::SectionLibrary => "Library".to_owned(),
        RowKind::LibraryEmpty | RowKind::LibraryFormatEmpty => "(empty)".to_owned(),
        RowKind::Workspace { label, .. } | RowKind::WorkspaceDetailRoot { label, .. } => {
            label.clone()
        }
        RowKind::Entry { name, .. } => name.clone(),
    }
}

fn rows_action(input: &str) -> Result<Response, CliError> {
    let spec = parse_rows_spec(input)?;
    let formats_empty = matches!(&spec.formats, Some(formats) if formats.is_empty());
    // 不存在的工作区路径仍按 GUI 口径渲染空行（失效工作区显示灰行），但通过
    // warnings 让脚本可见（审计 39 未编号项：此前完全静默,与 scan 的 NOT_FOUND
    // 可发现性不对齐）。
    let warnings: Vec<String> = spec
        .workspaces
        .iter()
        .filter(|root| !root.exists())
        .map(|root| {
            format!(
                "workspace `{}` does not exist; its rows render empty",
                root.display()
            )
        })
        .collect();
    let scanned: Vec<(PathBuf, ScanOutcome)> = spec
        .workspaces
        .iter()
        .map(|root| {
            let outcome = scan(root);
            let outcome = match &spec.formats {
                Some(formats) => filter_outcome(&outcome, formats, &[]),
                None => outcome,
            };
            (root.clone(), outcome)
        })
        .collect();
    let rows = build_rows(
        &spec.workspaces,
        &scanned,
        &spec.expanded,
        spec.library_expanded,
        spec.library_share,
        &HashMap::new(),
        formats_empty,
    );
    let mut text = Vec::new();
    let rows_json: Vec<Value> = rows
        .iter()
        .map(|row| {
            text.push(format!("{}{}", "  ".repeat(row.depth), row_text(&row.kind)));
            json!({
                "depth": row.depth,
                "scale": json_f32(row.scale),
                "guides": row
                    .guides
                    .iter()
                    .map(|(depth, progress)| json!([depth, json_f32(*progress)]))
                    .collect::<Vec<_>>(),
                "key": row_key_json(&row.key),
                "kind": row_kind_json(&row.kind)
            })
        })
        .collect();
    let data = json!({
        "action": "rows",
        "workspaces": spec.workspaces.iter().map(|path| json!(path.to_string_lossy())).collect::<Vec<_>>(),
        "formats_empty": formats_empty,
        "count": rows_json.len(),
        "rows": rows_json,
        "scanned": scanned
            .iter()
            .map(|(root, outcome)| json!({
                "root": root.to_string_lossy(),
                "truncated": outcome.truncated,
                "entries": count_entries(&outcome.entries).0
            }))
            .collect::<Vec<_>>()
    });
    let mut response = Response::json(data).plain(text.join("\n"));
    response.warnings = warnings;
    Ok(response)
}

fn path_action(args: &ParsedArgs, input: &str) -> Result<Response, CliError> {
    let raw = Path::new(input);
    let native_path = native(raw);
    let abs = absolute(&native_path);
    let mut data = Map::new();
    data.insert("action".to_owned(), json!("path"));
    data.insert("input".to_owned(), json!(input));
    data.insert("exists".to_owned(), json!(raw.exists()));
    data.insert("native".to_owned(), json!(native_path.to_string_lossy()));
    data.insert("absolute".to_owned(), json!(abs.to_string_lossy()));
    data.insert(
        "plain".to_owned(),
        json!(plain(&native_path).to_string_lossy()),
    );
    if let Some(root) = args.value("--root") {
        let root = absolute(&native(Path::new(root)));
        data.insert("root".to_owned(), json!(root.to_string_lossy()));
        data.insert(
            "relative".to_owned(),
            match relative_under(&abs, &root) {
                Some(relative) => json!(relative.to_string_lossy()),
                None => Value::Null,
            },
        );
    }
    if let Some(compare) = args.value("--compare") {
        let other = Path::new(compare);
        let other_native = native(other);
        let other_abs = absolute(&other_native);
        data.insert("compare".to_owned(), json!(compare));
        data.insert("same".to_owned(), json!(same_path(&abs, &other_abs)));
        data.insert(
            "same_resolved".to_owned(),
            json!(same_path_resolved(&abs, &other_abs)),
        );
    }
    let text = data
        .get("absolute")
        .and_then(Value::as_str)
        .unwrap_or(input)
        .to_owned();
    Ok(Response::json(Value::Object(data)).plain(text))
}

fn link_action(args: &ParsedArgs, input: &str) -> Result<Response, CliError> {
    let link = args
        .value("--link")
        .ok_or_else(|| CliError::invalid_argument("missing required option --link <raw>"))?;
    let document = Path::new(input);
    let resolve = match resolve_link(link, document) {
        LinkTarget::Anchor(anchor) => json!({ "kind": "anchor", "anchor": anchor }),
        LinkTarget::Document { path, anchor } => json!({
            "kind": "document",
            "path": path.to_string_lossy(),
            "anchor": anchor
        }),
        LinkTarget::Unsupported => json!({ "kind": "unsupported" }),
    };
    let open = match open_target(link, Some(document)) {
        OpenTarget::Url(url) => json!({ "kind": "url", "url": url }),
        OpenTarget::Anchor(anchor) => json!({ "kind": "anchor", "anchor": anchor }),
        OpenTarget::Document { path, anchor } => json!({
            "kind": "document",
            "path": path.to_string_lossy(),
            "anchor": anchor
        }),
        OpenTarget::LocalFile(path) => {
            json!({ "kind": "local-file", "path": path.to_string_lossy() })
        }
        OpenTarget::Ignored => json!({ "kind": "ignored" }),
    };
    let text = resolve["kind"].as_str().unwrap_or("").to_owned();
    let data = json!({
        "action": "link",
        "input": input,
        "link": link,
        "resolve": resolve,
        "open": open
    });
    Ok(Response::json(data).plain(text))
}

fn save_as_action(input: &str) -> Response {
    let (valid, target, conflict) = match plan_save_as(PathBuf::from(input)) {
        Ok(path) => (true, json!(path.to_string_lossy()), Value::Null),
        Err(SaveAsError::TargetExists) => (false, Value::Null, json!("target-exists")),
    };
    let text = if valid {
        target.as_str().unwrap_or(input).to_owned()
    } else {
        "target-exists".to_owned()
    };
    Response::json(json!({
        "action": "save-as",
        "input": input,
        "valid": valid,
        "target": target,
        "conflict": conflict
    }))
    .plain(text)
}

fn validate_name_action(args: &ParsedArgs) -> Result<Response, CliError> {
    let name = args
        .value("--name")
        .ok_or_else(|| CliError::invalid_argument("missing required option --name <name>"))?;
    let valid = valid_component(name);
    Ok(
        Response::json(json!({ "action": "validate-name", "name": name, "valid": valid }))
            .plain(if valid { "valid" } else { "invalid" }.to_owned()),
    )
}

fn next_path_action(args: &ParsedArgs, input: &str) -> Result<Response, CliError> {
    let dir = require_dir(input)?;
    let base = args
        .value("--base")
        .ok_or_else(|| CliError::invalid_argument("missing required option --base <base>"))?;
    // 计划路径不得越出目录：`--base` 必须是单个路径组件（`../`、路径分隔符与
    // 非法字符直接拒绝；Windows 11 放开保留名故不查 con 类；`valid_component`
    // 此前已存在但此处未接线，审计 39 未编号项）。
    if !valid_component(base) {
        return Err(CliError::invalid_argument(format!(
            "--base must be a single path component (got `{base}`)"
        )));
    }
    let ext = args
        .value("--ext")
        .map(|raw| raw.trim_start_matches('.'))
        .filter(|raw| !raw.is_empty());
    let root = absolute(&native(&dir));
    let planned = next_path(&root, base, ext);
    Ok(Response::json(json!({
        "action": "next-path",
        "dir": root.to_string_lossy(),
        "base": base,
        "ext": ext,
        "path": planned.to_string_lossy()
    }))
    .plain(planned.to_string_lossy().into_owned()))
}

fn targets_action(input: &str) -> Result<Response, CliError> {
    let dir = require_dir(input)?;
    let root = absolute(&native(&dir));
    let outcome = scan(&root);
    let docs = markdown_targets(&root);
    let moves = move_targets(
        std::slice::from_ref(&root),
        &[(root.clone(), outcome)],
        None,
    );
    let docs_json: Vec<Value> = docs
        .iter()
        .map(|path| json!(path.to_string_lossy()))
        .collect();
    let moves_json: Vec<Value> = moves
        .iter()
        .map(|path| json!(path.to_string_lossy()))
        .collect();
    let mut text: Vec<String> = docs
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    text.reverse();
    Ok(Response::json(json!({
        "action": "targets",
        "input": root.to_string_lossy(),
        "markdown_targets": docs_json,
        "move_targets": moves_json
    }))
    .plain(text.join("\n")))
}

pub fn workspace_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let action = super::parse_action(
        args,
        "scan",
        &[
            "scan",
            "rows",
            "path",
            "link",
            "save-as",
            "validate-name",
            "next-path",
            "targets",
        ],
    )?;
    if action == "validate-name" {
        return validate_name_action(args);
    }
    let input = args.require_input()?;
    match action {
        "scan" => scan_action(input),
        "rows" => rows_action(input),
        "path" => path_action(args, input),
        "link" => link_action(args, input),
        "save-as" => Ok(save_as_action(input)),
        "next-path" => next_path_action(args, input),
        "targets" => targets_action(input),
        "validate-name" => unreachable!("handled before input requirement"),
        _ => unreachable!("validated --action"),
    }
}
