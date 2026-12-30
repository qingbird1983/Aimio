//! 命令分发与公共 IO/解析错误映射。

pub mod ast;
mod batch;
pub mod document;
mod edit;
mod export;
pub mod render;
pub mod schema;
mod settings;
mod translate;
mod workspace;

use std::fs::File;
use std::io::Read;
use std::path::Path;

use aimio_markdown::document::EditError;
use aimio_markdown::parse::ParseError;
use serde_json::{Value, json};

use crate::args::{OptSpec, ParsedArgs, parse_args};
use crate::error::{CliError, ErrorCode, io_error};

/// 输入文本大小上限（16 MiB）。
pub const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;

pub struct Response {
    pub data: Value,
    pub warnings: Vec<String>,
    pub text: String,
}

impl Response {
    pub fn json(data: Value) -> Self {
        let text = serde_json::to_string_pretty(&data).unwrap_or_else(|_| "{}".to_owned());
        Self {
            data,
            warnings: Vec::new(),
            text,
        }
    }

    pub fn with_warnings(mut self, warnings: Vec<String>) -> Self {
        self.warnings = warnings;
        self
    }

    pub fn plain(mut self, text: String) -> Self {
        self.text = text;
        self
    }
}

pub fn known_command(name: &str) -> bool {
    schema::COMMAND_DOCS.iter().any(|doc| doc.name == name)
}

/// 两个路径是否指向同一文件（能规范化时比较规范化结果，否则比较原写法）。
pub fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |path: &Path| {
        std::fs::canonicalize(path).ok().or_else(|| {
            let parent = path.parent().filter(|value| !value.as_os_str().is_empty());
            let name = path.file_name()?;
            Some(
                std::fs::canonicalize(parent.unwrap_or_else(|| Path::new(".")))
                    .ok()?
                    .join(name),
            )
        })
    };
    match (norm(a), norm(b)) {
        (Some(left), Some(right)) => left == right,
        _ => a == b,
    }
}

/// 命令的 `--action <name>`（缺省取默认值；未知值报参数错误并列出允许值）。
pub fn parse_action<'a>(
    args: &'a ParsedArgs,
    default: &'a str,
    allowed: &[&str],
) -> Result<&'a str, CliError> {
    let action = args.value("--action").unwrap_or(default);
    if allowed.contains(&action) {
        Ok(action)
    } else {
        Err(CliError::invalid_argument(format!(
            "unknown --action `{action}` for `{}` (expected {})",
            args.command,
            allowed.join("|")
        )))
    }
}

/// 派生输出不得指回源文件（`export`/`translate --action export`/`settings` 共用）。
pub fn ensure_output_not_source(
    input: &str,
    output: Option<&str>,
    what: &str,
) -> Result<(), CliError> {
    let Some(output) = output else {
        return Ok(());
    };
    if input == "-" || output == "-" {
        return Ok(());
    }
    if same_path(Path::new(input), Path::new(output)) {
        return Err(CliError::invalid_argument(format!(
            "--output must not point to the source {what}; output derives a new file and never rewrites the source"
        )));
    }
    Ok(())
}

/// 凡带 `--input` 文件与 `--output` 的命令：输出不得指回源文件（审计 45·5）。
/// `edit --in-place` 由 edit 自身处理（与 `--output` 互斥）；其余命令统一在分发层拦截，
/// 避免只读命令（translate plan/render、parse、layout 等）一次参数失误覆盖原文并报成功。
fn guard_output_not_source(command: &str, args: &ParsedArgs) -> Result<(), CliError> {
    if command == "edit" && args.has("--in-place") {
        return Ok(());
    }
    let Some(input) = args.input.as_deref() else {
        return Ok(());
    };
    let what = if command == "settings" {
        "config file"
    } else {
        "document"
    };
    ensure_output_not_source(input, args.output.as_deref(), what)
}

const CAPABILITIES_OPTS: &[OptSpec] = &[];
const SCHEMA_OPTS: &[OptSpec] = &[crate::args::value_opt("--command")];
const PARSE_OPTS: &[OptSpec] = &[
    crate::args::flag("--include-ranges"),
    crate::args::flag("--math"),
    crate::args::flag("--frontmatter"),
];
const DOCUMENT_OPTS: &[OptSpec] = &[crate::args::flag("--check-roundtrip")];
const EDIT_OPTS: &[OptSpec] = &[
    crate::args::value_opt("--ops"),
    crate::args::flag("--in-place"),
];
const EXPORT_OPTS: &[OptSpec] = &[crate::args::value_opt("--to")];
const BATCH_OPTS: &[OptSpec] = &[crate::args::flag("--summary")];
const HELP_OPTS: &[OptSpec] = &[crate::args::value_opt("--command")];
const WORKSPACE_OPTS: &[OptSpec] = &[
    crate::args::value_opt("--action"),
    crate::args::value_opt("--root"),
    crate::args::value_opt("--compare"),
    crate::args::value_opt("--link"),
    crate::args::value_opt("--name"),
    crate::args::value_opt("--base"),
    crate::args::value_opt("--ext"),
];
const TRANSLATE_OPTS: &[OptSpec] = &[
    crate::args::value_opt("--action"),
    crate::args::value_opt("--cache"),
    crate::args::value_opt("--view"),
];
const SETTINGS_OPTS: &[OptSpec] = &[crate::args::value_opt("--action")];
const QUERY_OPTS: &[OptSpec] = &[];
const LAYOUT_OPTS: &[OptSpec] = &[
    crate::args::value_opt("--width"),
    crate::args::value_opt("--font-size"),
    crate::args::value_opt("--line-height"),
    crate::args::value_opt("--paragraph-spacing"),
    crate::args::flag("--dark"),
    crate::args::flag("--editing"),
    crate::args::value_opt("--metrics"),
];
const SCENE_OPTS: &[OptSpec] = &[
    crate::args::value_opt("--width"),
    crate::args::value_opt("--font-size"),
    crate::args::value_opt("--line-height"),
    crate::args::value_opt("--paragraph-spacing"),
    crate::args::flag("--dark"),
    crate::args::flag("--editing"),
    crate::args::value_opt("--metrics"),
    crate::args::value_opt("--viewport"),
];
const VALIDATE_OPTS: &[OptSpec] = &[crate::args::flag("--strict")];
const VERSION_OPTS: &[OptSpec] = &[];

pub fn dispatch(command: &str, raw: &[String]) -> Result<(ParsedArgs, Response), CliError> {
    let (specs, allow_positionals): (&[OptSpec], bool) = match command {
        "capabilities" => (CAPABILITIES_OPTS, false),
        "schema" => (SCHEMA_OPTS, true),
        "parse" => (PARSE_OPTS, false),
        "document" => (DOCUMENT_OPTS, false),
        "edit" => (EDIT_OPTS, false),
        "export" => (EXPORT_OPTS, false),
        "batch" => (BATCH_OPTS, false),
        "workspace" => (WORKSPACE_OPTS, false),
        "translate" => (TRANSLATE_OPTS, false),
        "settings" => (SETTINGS_OPTS, false),
        "outline" | "links" | "footnotes" => (QUERY_OPTS, false),
        "layout" => (LAYOUT_OPTS, false),
        "scene" => (SCENE_OPTS, false),
        "validate" => (VALIDATE_OPTS, false),
        "version" => (VERSION_OPTS, false),
        "help" => (HELP_OPTS, true),
        other => {
            return Err(CliError::invalid_argument(format!(
                "unknown command `{other}` (run `aimio-core capabilities` for the command list)"
            )));
        }
    };
    let args = parse_args(command, raw, specs, allow_positionals)?;
    guard_output_not_source(command, &args)?;
    let response = match command {
        "capabilities" => schema::capabilities_command(&args)?,
        "schema" => schema::schema_command(&args)?,
        "parse" => ast::parse_command(&args)?,
        "document" => document::document_command(&args)?,
        "edit" => edit::edit_command(&args)?,
        "export" => export::export_command(&args)?,
        "batch" => batch::batch_command(&args)?,
        "workspace" => workspace::workspace_command(&args)?,
        "translate" => translate::translate_command(&args)?,
        "settings" => settings::settings_command(&args)?,
        "outline" => ast::outline_command(&args)?,
        "links" => ast::links_command(&args)?,
        "footnotes" => ast::footnotes_command(&args)?,
        "layout" => render::layout_command(&args)?,
        "scene" => render::scene_command(&args)?,
        "validate" => document::validate_command(&args)?,
        "version" => schema::version_command(&args)?,
        "help" => schema::help_command(&args)?,
        _ => return Err(CliError::internal("unhandled command")),
    };
    Ok((args, response))
}

fn input_too_large(actual: Option<u64>) -> CliError {
    let mut details = serde_json::Map::new();
    details.insert("limit_bytes".to_owned(), json!(MAX_INPUT_BYTES));
    if let Some(actual) = actual {
        details.insert("actual_bytes".to_owned(), json!(actual));
    }
    CliError::new(
        ErrorCode::InputTooLarge,
        format!("input exceeds limit of {MAX_INPUT_BYTES} bytes"),
    )
    .with_details(Value::Object(details))
}

fn read_file_limited(path: &Path) -> Result<Vec<u8>, CliError> {
    let file = File::open(path).map_err(|error| io_error("open input file", &error))?;
    if let Ok(metadata) = file.metadata()
        && metadata.len() > MAX_INPUT_BYTES as u64
    {
        return Err(input_too_large(Some(metadata.len())));
    }
    let mut bytes = Vec::new();
    file.take((MAX_INPUT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| io_error("read input file", &error))?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(input_too_large(Some(bytes.len() as u64)));
    }
    Ok(bytes)
}

fn read_stdin_limited() -> Result<Vec<u8>, CliError> {
    let stdin = std::io::stdin();
    let mut lock = stdin.lock();
    let mut bytes = Vec::new();
    lock.by_ref()
        .take((MAX_INPUT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| io_error("read stdin", &error))?;
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(input_too_large(Some(bytes.len() as u64)));
    }
    Ok(bytes)
}

/// 读取 `--input`（`-` 读 stdin，否则读文件）；强制 UTF-8 与大小上限。
pub fn read_input(input: &str) -> Result<String, CliError> {
    let bytes = if input == "-" {
        read_stdin_limited()?
    } else {
        read_file_limited(Path::new(input))?
    };
    String::from_utf8(bytes).map_err(|error| {
        let valid_up_to = error.utf8_error().valid_up_to();
        CliError::new(
            ErrorCode::InvalidInput,
            format!("input is not valid UTF-8: {error}"),
        )
        .with_details(json!({ "valid_up_to": valid_up_to }))
    })
}

pub fn map_parse_error(error: ParseError) -> CliError {
    let (kind, reason) = match error {
        ParseError::Syntax(message) => ("syntax", message),
        ParseError::Panic(message) => ("panic", message),
    };
    CliError::new(
        ErrorCode::InvalidInput,
        format!("failed to parse markdown: {reason}"),
    )
    .with_details(json!({ "kind": kind, "reason": reason }))
}

/// 编辑事务错误 → 稳定错误码：位置/选区/文本问题算输入错误；不支持的功能保持 UNSUPPORTED。
pub fn map_edit_error(error: EditError, index: usize, op: &str, applied_before: usize) -> CliError {
    let code = match &error {
        EditError::InvalidPosition(_)
        | EditError::InvalidRange(_)
        | EditError::EmptySelection
        | EditError::InvalidText(_) => ErrorCode::InvalidInput,
        EditError::Unsupported(_) => ErrorCode::Unsupported,
        EditError::Serialize(_) | EditError::Invariant(_) => ErrorCode::Internal,
    };
    let reason = error.to_string();
    CliError::new(code, format!("edit op #{index} `{op}` failed: {reason}")).with_details(json!({
        "op_index": index,
        "op": op,
        "applied_before": applied_before,
        "reason": reason
    }))
}

/// 有限浮点转 JSON 数字；非有限值降级为 null（避免序列化 panic）。
pub fn json_f32(value: f32) -> Value {
    if !value.is_finite() {
        return Value::Null;
    }
    serde_json::Number::from_f64(value as f64)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}
