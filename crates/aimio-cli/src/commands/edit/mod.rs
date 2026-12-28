//! `edit`：Markdown → 应用 JSON `ops` 序列 → 新文档（Q-205-B；只做参数解析、模型事务编排与序列化）。

use std::path::Path;

use aimio_markdown::document::{
    Block, BlockId, BlockMove, BlockTarget, CalloutKind, ConvertOptions, DocPos, DocSelection,
    EditKind, FormatMark, PlacePath, RichDoc, TableEdit, apply_link, block_markdown, delete_block,
    delete_selection, edit_table, export_markdown, import, insert_text, move_block, paste,
    replace_all, set_block_kind_with, set_callout_head, set_code_language, set_link,
    set_source_block, toggle_format, toggle_task,
};
use serde_json::{Map, Value, json};

use super::{Response, ensure_output_not_source, map_edit_error, read_input};
use crate::args::ParsedArgs;
use crate::envelope::write_atomic_text;
use crate::error::{CliError, ErrorCode};

struct State {
    doc: RichDoc,
    changed: bool,
    /// 上一个 op 之后的语义哈希（审计 39 Nice 16）：`before` 不再逐 op 重算全文档。
    last_hash: Option<u64>,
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
    // --output 派生新文件、绝不指回源（与 export/translate/settings 同一道闸；
    // 审计 39 Should 4：`edit --input f.md --output f.md` 此前可绕过全部校验）。
    ensure_output_not_source(input, args.output.as_deref(), "edited document")?;
    let source = read_input(input)?;
    let doc = import(&source).map_err(super::map_parse_error)?;
    let ops = load_ops(args, input)?;
    let mut state = State {
        doc,
        changed: false,
        last_hash: None,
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
    // 写盘文本按原输入的末尾换行写法补全（导出结果本身不含末尾换行）；
    // in_place 与 --output 共用同一份，两条路径产物一致（审计 39 Should 4）。
    let mut written = markdown.clone();
    if source.ends_with('\n') && !written.ends_with('\n') {
        written.push_str(state.doc.eol.as_str());
    }
    // 只有真实生效的编辑（state.changed）才允许写回原文；零 op / 无效果 op 时
    // 即便导出与原文不一致（roundtrip 不保真形态）也不重写（审计 39 Should 4 残留，
    // 审计 40·5：原文仅由「保存」写回的边界在 CLI 面收口）。
    if in_place && state.changed && written != source {
        // 内容与原文逐字节一致时不重写（审计 39 Should 4）：零改动不动原文件，
        // 保住 mtime 与「原文仅由保存写回」的边界。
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
    Ok(Response::json(data).plain(written))
}
