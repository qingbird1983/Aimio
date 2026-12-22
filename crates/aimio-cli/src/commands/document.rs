//! `document`（RichDoc 摘要 + 可选往返）与 `validate`（不变量/范围/往返诊断）。

use aimio_markdown::document::{
    Block, BlockKind, RichDoc, check_invariants, export_markdown, import, import_document,
};
use aimio_markdown::parse::{Document, Node};
use serde_json::{Value, json};

use super::ast::node_type_attrs;
use super::{Response, map_parse_error, read_input};
use crate::args::ParsedArgs;
use crate::error::{CliError, ErrorCode};

fn align_name(align: aimio_markdown::document::Align) -> &'static str {
    match align {
        aimio_markdown::document::Align::None => "none",
        aimio_markdown::document::Align::Left => "left",
        aimio_markdown::document::Align::Right => "right",
        aimio_markdown::document::Align::Center => "center",
    }
}

fn block_kind_attrs(kind: &BlockKind) -> (&'static str, Value) {
    match kind {
        BlockKind::Paragraph => ("paragraph", json!({})),
        BlockKind::Heading { level } => ("heading", json!({ "level": level })),
        BlockKind::Blockquote { callout } => (
            "blockquote",
            json!({ "callout": callout.as_ref().map(|head| head.raw.clone()) }),
        ),
        BlockKind::List { ordered, start } => {
            ("list", json!({ "ordered": ordered, "start": start }))
        }
        BlockKind::ListItem { checked } => ("list_item", json!({ "checked": checked })),
        BlockKind::CodeBlock { lang } => ("code_block", json!({ "lang": lang })),
        BlockKind::Table {
            align,
            header,
            rows,
        } => (
            "table",
            json!({
                "align": align.iter().map(|value| align_name(*value)).collect::<Vec<_>>(),
                "columns": header.len(),
                "rows": rows.len()
            }),
        ),
        BlockKind::MathBlock { tex } => ("math_block", json!({ "tex_len": tex.len() })),
        BlockKind::Image { source } => ("image", json!({ "source": source })),
        BlockKind::HtmlBlock { raw } => ("html_block", json!({ "raw_len": raw.len() })),
        BlockKind::ThematicBreak => ("thematic_break", json!({})),
        BlockKind::FootnoteDefinition { identifier, label } => (
            "footnote_definition",
            json!({ "identifier": identifier, "label": label }),
        ),
        BlockKind::Frontmatter { raw } => ("frontmatter", json!({ "raw_len": raw.len() })),
        BlockKind::Definition { raw } => ("definition", json!({ "raw_len": raw.len() })),
        BlockKind::Raw { raw } => ("raw", json!({ "raw_len": raw.len() })),
    }
}

fn block_json(block: &Block) -> Value {
    let (kind, attrs) = block_kind_attrs(&block.kind);
    let children: Vec<Value> = block.children.iter().map(block_json).collect();
    json!({
        "id": block.id,
        "kind": kind,
        "attrs": attrs,
        "source": { "start": block.source.start, "end": block.source.end },
        "text_len": block.text.text.len(),
        "run_count": block.text.runs.len(),
        "child_count": block.children.len(),
        "children": children
    })
}

fn roundtrip_value(doc: &RichDoc) -> Result<Value, CliError> {
    let exported = export_markdown(doc).map_err(|error| {
        CliError::new(
            ErrorCode::InvalidInput,
            format!("roundtrip export failed: {error}"),
        )
        .with_details(json!({ "ok": false, "stage": "export" }))
    })?;
    let reimported = import(&exported).map_err(|error| {
        let mapped = map_parse_error(error);
        CliError::new(
            ErrorCode::InvalidInput,
            format!("roundtrip reimport failed: {}", mapped.message),
        )
        .with_details(json!({ "ok": false, "stage": "reimport", "reason": mapped.details }))
    })?;
    let original_hash = doc.semantic_hash();
    let reimport_hash = reimported.semantic_hash();
    let ok = original_hash == reimport_hash;
    Ok(json!({
        "checked": true,
        "ok": ok,
        "exported_len": exported.len(),
        "original_blocks": doc.blocks.len(),
        "reimport_blocks": reimported.blocks.len(),
        "original_hash": format!("{original_hash:016x}"),
        "reimport_hash": format!("{reimport_hash:016x}")
    }))
}

pub fn document_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let source = read_input(args.require_input()?)?;
    let doc = import(&source).map_err(map_parse_error)?;
    let blocks: Vec<Value> = doc.blocks.iter().map(block_json).collect();
    let mut data = json!({
        "source_len": source.len(),
        "eol": match doc.eol {
            aimio_markdown::document::Eol::Lf => "lf",
            aimio_markdown::document::Eol::Crlf => "crlf",
        },
        "block_count": doc.blocks.len(),
        "semantic_hash": format!("{:016x}", doc.semantic_hash()),
        "blocks": blocks,
        "roundtrip": { "checked": false }
    });
    if args.has("--check-roundtrip") {
        let roundtrip = roundtrip_value(&doc)?;
        if roundtrip.get("ok").and_then(Value::as_bool) != Some(true) {
            return Err(CliError::new(
                ErrorCode::InvalidInput,
                "roundtrip check failed: re-imported document differs",
            )
            .with_details(roundtrip));
        }
        if let Some(object) = data.as_object_mut() {
            object.insert("roundtrip".to_owned(), roundtrip);
        }
    }
    Ok(Response::json(data))
}

fn diagnostic(code: &str, severity: &str, message: impl Into<String>, details: Value) -> Value {
    json!({
        "code": code,
        "severity": severity,
        "message": message.into(),
        "details": details
    })
}

fn check_ast_ranges(node: &Node, source: &str, diagnostics: &mut Vec<Value>) {
    let range = node.range();
    let (node_type, _) = node_type_attrs(node.kind());
    if range.start > range.end || range.end > source.len() {
        diagnostics.push(diagnostic(
            "range_out_of_bounds",
            "error",
            format!("AST node `{node_type}` range is outside source"),
            json!({
                "node": node_type,
                "start": range.start,
                "end": range.end,
                "source_len": source.len()
            }),
        ));
    } else if !source.is_char_boundary(range.start) || !source.is_char_boundary(range.end) {
        diagnostics.push(diagnostic(
            "utf8_boundary",
            "error",
            format!("AST node `{node_type}` range is not on UTF-8 boundaries"),
            json!({
                "node": node_type,
                "start": range.start,
                "end": range.end
            }),
        ));
    }
    for child in node.children() {
        check_ast_ranges(child, source, diagnostics);
    }
}

fn validate_failure(strict: bool, diagnostics: Vec<Value>) -> CliError {
    let errors = diagnostics
        .iter()
        .filter(|item| item.get("severity").and_then(Value::as_str) == Some("error"))
        .count();
    CliError::new(
        ErrorCode::InvalidInput,
        format!("validation failed: {errors} error(s)"),
    )
    .with_details(json!({
        "ok": false,
        "strict": strict,
        "diagnostics": diagnostics
    }))
}

pub fn validate_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let source = read_input(args.require_input()?)?;
    let strict = args.has("--strict");
    let mut diagnostics: Vec<Value> = Vec::new();

    let parsed = match Document::parse(&source) {
        Ok(doc) => doc,
        Err(error) => {
            let mapped = map_parse_error(error);
            diagnostics.push(diagnostic(
                "parse_error",
                "error",
                mapped.message.clone(),
                mapped.details.clone(),
            ));
            return Err(validate_failure(strict, diagnostics));
        }
    };

    check_ast_ranges(parsed.root(), &source, &mut diagnostics);

    let rich = match import_document(&parsed, &source) {
        Ok(doc) => doc,
        Err(error) => {
            let mapped = map_parse_error(error);
            diagnostics.push(diagnostic(
                "import_error",
                "error",
                mapped.message.clone(),
                mapped.details.clone(),
            ));
            return Err(validate_failure(strict, diagnostics));
        }
    };

    for (index, block) in rich.blocks.iter().enumerate() {
        if block.source.end > source.len()
            || !source.is_char_boundary(block.source.start)
            || !source.is_char_boundary(block.source.end)
        {
            diagnostics.push(diagnostic(
                "block_source_range",
                "error",
                format!("top-level block #{index} source range is invalid"),
                json!({
                    "index": index,
                    "start": block.source.start,
                    "end": block.source.end,
                    "source_len": source.len()
                }),
            ));
        }
    }

    if let Err(message) = check_invariants(&rich) {
        diagnostics.push(diagnostic(
            "invariant_violation",
            "error",
            message,
            json!({}),
        ));
    }

    match export_markdown(&rich) {
        Ok(exported) => match import(&exported) {
            Ok(reimported) => {
                let original = rich.semantic_hash();
                let reimport = reimported.semantic_hash();
                if original != reimport {
                    diagnostics.push(diagnostic(
                        "roundtrip_mismatch",
                        if strict { "error" } else { "warning" },
                        "re-imported document semantic hash differs from original",
                        json!({
                            "original_hash": format!("{original:016x}"),
                            "reimport_hash": format!("{reimport:016x}"),
                            "exported_len": exported.len()
                        }),
                    ));
                }
            }
            Err(error) => {
                let mapped = map_parse_error(error);
                diagnostics.push(diagnostic(
                    "roundtrip_parse_error",
                    "error",
                    mapped.message.clone(),
                    mapped.details.clone(),
                ));
            }
        },
        Err(error) => {
            diagnostics.push(diagnostic(
                "export_error",
                "error",
                format!("serialization failed: {error}"),
                json!({}),
            ));
        }
    }

    let has_errors = diagnostics
        .iter()
        .any(|item| item.get("severity").and_then(Value::as_str) == Some("error"));
    if has_errors {
        return Err(validate_failure(strict, diagnostics));
    }
    let warnings: Vec<String> = diagnostics
        .iter()
        .filter(|item| item.get("severity").and_then(Value::as_str) == Some("warning"))
        .filter_map(|item| item.get("message").and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    let data = json!({
        "ok": true,
        "strict": strict,
        "diagnostics": diagnostics
    });
    Ok(Response::json(data).with_warnings(warnings))
}
