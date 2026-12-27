//! `edit`：Markdown → 应用 JSON `ops` 序列 → 新文档（Q-205-B；只做参数解析、模型事务编排与序列化）。

use std::path::Path;

use aimio_markdown::document::{
    BlockId, BlockMove, BlockTarget, CalloutKind, ConvertOptions, DocPos, DocSelection, EditKind,
    FormatMark, PlacePath, RichDoc, TableEdit, apply_link, block_markdown, delete_block,
    delete_selection, edit_table, export_markdown, import, insert_text, move_block, paste,
    replace_all, set_block_kind_with, set_callout_head, set_code_language, set_link,
    set_source_block, toggle_format,
};
use serde_json::{Map, Value, json};

use super::{Response, map_edit_error, read_input};
use crate::args::ParsedArgs;
use crate::envelope::write_atomic_text;
use crate::error::{CliError, ErrorCode};

struct State {
    doc: RichDoc,
    changed: bool,
    results: Vec<Value>,
}

fn invalid_op(index: usize, op: &str, message: impl Into<String>, field: &str) -> CliError {
    CliError::new(ErrorCode::InvalidArgument, message).with_details(json!({
        "op_index": index,
        "op": op,
        "field": field
    }))
}

mod ops;

fn load_ops(args: &ParsedArgs, input: &str) -> Result<Vec<Value>, CliError> {
    let raw = args
        .value("--ops")
        .ok_or_else(|| CliError::invalid_argument("missing required option --ops <json|->"))?;
    let text = if raw == "-" {
        if input == "-" {
            return Err(CliError::invalid_argument(
                "--input - and --ops - cannot both read stdin",
            ));
        }
        read_input("-")?
    } else {
        raw.to_owned()
    };
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        CliError::invalid_argument(format!("--ops is not valid JSON: {error}")).with_details(
            json!({
                "line": error.line(),
                "column": error.column()
            }),
        )
    })?;
    match value {
        Value::Array(ops) => Ok(ops),
        _ => Err(CliError::invalid_argument(
            "--ops must be a JSON array of op objects",
        )),
    }
}

pub fn edit_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let input = args.require_input()?;
    let in_place = args.has("--in-place");
    if in_place {
        if input == "-" {
            return Err(CliError::invalid_argument(
                "--in-place requires a file --input (stdin cannot be rewritten)",
            ));
        }
        if args.output.is_some() {
            return Err(CliError::invalid_argument(
                "--in-place and --output are mutually exclusive",
            ));
        }
    }
    let source = read_input(input)?;
    let doc = import(&source).map_err(super::map_parse_error)?;
    let ops = load_ops(args, input)?;
    let mut state = State {
        doc,
        changed: false,
        results: Vec::new(),
    };
    for (index, raw) in ops.iter().enumerate() {
        ops::apply_op(&mut state, index, raw)?;
    }
    let markdown = export_markdown(&state.doc).map_err(|error| {
        CliError::new(
            ErrorCode::InvalidInput,
            format!("export after edit failed: {error}"),
        )
    })?;
    if in_place {
        let mut written = markdown.clone();
        // 写回原文件时保留原文件末尾换行写法（导出结果本身不含末尾换行）。
        if source.ends_with('\n') && !written.ends_with('\n') {
            written.push_str(state.doc.eol.as_str());
        }
        write_atomic_text(Path::new(input), &written)?;
    }
    let data = json!({
        "changed": state.changed,
        "ops_applied": state.results.len(),
        "markdown": markdown,
        "results": state.results,
        "block_count": state.doc.blocks.len(),
        "semantic_hash": format!("{:016x}", state.doc.semantic_hash()),
        "in_place": in_place
    });
    Ok(Response::json(data).plain(markdown))
}
