//! `export`：Markdown → 派生格式（markdown / text / html；Q-205-B）。
//!
//! 默认只输出到 stdout；`--output` 原子写派生文件，且禁止指向输入原文。

use std::path::Path;

use aimio_markdown::document::{export_html, export_markdown, export_plain_text, import};
use serde_json::json;

use super::{Response, map_parse_error, read_input};
use crate::args::ParsedArgs;
use crate::error::CliError;

fn same_path(a: &Path, b: &Path) -> bool {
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

pub fn export_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let input = args.require_input()?;
    let target = args.value("--to").ok_or_else(|| {
        CliError::invalid_argument("missing required option --to <markdown|text|html>")
    })?;
    let target = match target {
        "markdown" | "text" | "html" => target,
        other => {
            return Err(CliError::invalid_argument(format!(
                "invalid --to `{other}` (expected markdown|text|html)"
            )));
        }
    };
    if let Some(output) = args.output.as_deref()
        && input != "-"
        && same_path(Path::new(input), Path::new(output))
    {
        return Err(CliError::invalid_argument(
            "--output must not point to the source document; export derives a new file and never rewrites the original",
        ));
    }
    let source = read_input(input)?;
    let doc = import(&source).map_err(map_parse_error)?;
    let content = match target {
        "markdown" => export_markdown(&doc),
        "text" => export_plain_text(&doc),
        "html" => export_html(&doc),
        _ => unreachable!("validated --to"),
    }
    .map_err(|error| {
        CliError::internal(format!("export failed: {error}"))
            .with_details(json!({ "format": target, "reason": error.to_string() }))
    })?;
    let data = json!({
        "format": target,
        "content": content,
        "source_len": source.len(),
        "output_len": content.len()
    });
    Ok(Response::json(data).plain(content))
}
