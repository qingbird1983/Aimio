//! 自描述命令：`capabilities` / `schema` / `version` / `help`（手写 JSON Schema，零额外依赖）。

use serde_json::{Map, Value, json};

use super::MAX_INPUT_BYTES;
use super::Response;
use crate::args::ParsedArgs;
use crate::envelope::{ENVELOPE_SCHEMA, SCHEMA_VERSION};
use crate::error::CliError;
use crate::metrics::MAX_METRICS_BYTES;

pub struct CommandDoc {
    pub name: &'static str,
    pub summary: &'static str,
    pub needs_input: bool,
    pub options: &'static [&'static str],
}

pub const COMMAND_DOCS: &[CommandDoc] = &[
    CommandDoc {
        name: "capabilities",
        summary: "Self-describe version, schema version, commands, features and limits",
        needs_input: false,
        options: &[],
    },
    CommandDoc {
        name: "schema",
        summary: "Emit JSON Schema for a command (or all commands)",
        needs_input: false,
        options: &["--command"],
    },
    CommandDoc {
        name: "parse",
        summary: "Parse Markdown into compact AST JSON (blocks, ranges, outline, definitions)",
        needs_input: true,
        options: &["--include-ranges", "--math", "--frontmatter"],
    },
    CommandDoc {
        name: "document",
        summary: "Import Markdown into RichDoc summary with optional roundtrip check",
        needs_input: true,
        options: &["--check-roundtrip"],
    },
    CommandDoc {
        name: "outline",
        summary: "List document headings as outline items",
        needs_input: true,
        options: &[],
    },
    CommandDoc {
        name: "links",
        summary: "List links, images, references and link definitions",
        needs_input: true,
        options: &[],
    },
    CommandDoc {
        name: "footnotes",
        summary: "List footnote definitions and references with numbering",
        needs_input: true,
        options: &[],
    },
    CommandDoc {
        name: "layout",
        summary: "Run headless deterministic layout and emit LaidDoc summary",
        needs_input: true,
        options: &[
            "--width",
            "--font-size",
            "--line-height",
            "--dark",
            "--editing",
            "--metrics",
        ],
    },
    CommandDoc {
        name: "scene",
        summary: "Build headless scene from layout and emit Scene summary",
        needs_input: true,
        options: &[
            "--width",
            "--font-size",
            "--line-height",
            "--dark",
            "--editing",
            "--metrics",
            "--viewport",
        ],
    },
    CommandDoc {
        name: "validate",
        summary: "Check parse/model invariants, ranges, UTF-8 boundaries and roundtrip",
        needs_input: true,
        options: &["--strict"],
    },
    CommandDoc {
        name: "version",
        summary: "Print aimio-core version and schema version",
        needs_input: false,
        options: &[],
    },
    CommandDoc {
        name: "help",
        summary: "Print CLI usage and command list",
        needs_input: false,
        options: &[],
    },
];

pub const HELP_TEXT: &str = "\
aimio-core - headless Markdown core CLI (aimio-markdown, zero UI)

Usage:
  aimio-core <command> [options]
  aimio-core <command> --help

Commands:
  capabilities     Self-describe version, schema, commands, features, limits
  schema           Emit JSON Schema for a command (--command <name>)
  parse            Markdown -> AST JSON (--input <path|->)
  document         Markdown -> RichDoc summary (--input, --check-roundtrip)
  outline          Headings outline (--input)
  links            Links/images/references/definitions (--input)
  footnotes        Footnote definitions/references (--input)
  layout           Headless layout summary (--input, --width, --font-size, --line-height, --dark, --editing, --metrics)
  scene            Headless scene summary (same as layout + --viewport <top,bottom>)
  validate         Parse/model/roundtrip diagnostics (--input, --strict)
  version          Version and schema version
  help             This help

Global options:
  --input <path|->  Input file path, or '-' for stdin (required for input commands)
  --output <path>   Write result to file atomically (default stdout)
  --format <fmt>    json | jsonl | text (default json)
  --schema-version 1

Envelope:
  {\"schema\":\"aimio.core/v1\",\"ok\":true,\"command\":\"...\",\"data\":...,\"warnings\":[]}
";

pub fn help_text() -> String {
    HELP_TEXT.to_owned()
}

fn input_schema(name: &str) -> Value {
    match name {
        "capabilities" | "version" => json!({
            "type": "object",
            "properties": {
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] },
                "schema_version": { "const": 1 }
            },
            "additionalProperties": false
        }),
        "help" => json!({
            "type": "object",
            "properties": {
                "command": { "type": "string" },
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "schema" => json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "enum": COMMAND_DOCS.iter().map(|doc| doc.name).collect::<Vec<_>>() },
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "parse" => json!({
            "type": "object",
            "required": ["input"],
            "properties": {
                "input": { "type": "string", "description": "Markdown file path or '-' for stdin" },
                "include-ranges": { "type": "boolean", "default": true },
                "math": { "type": "boolean", "default": true },
                "frontmatter": { "type": "boolean", "default": true },
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "document" => json!({
            "type": "object",
            "required": ["input"],
            "properties": {
                "input": { "type": "string" },
                "check-roundtrip": { "type": "boolean", "default": false },
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "outline" | "links" | "footnotes" => json!({
            "type": "object",
            "required": ["input"],
            "properties": {
                "input": { "type": "string" },
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "layout" | "scene" => {
            let mut properties = Map::new();
            properties.insert(
                "input".to_owned(),
                json!({ "type": "string", "description": "Markdown file path or '-' for stdin" }),
            );
            properties.insert(
                "width".to_owned(),
                json!({ "type": "number", "exclusiveMinimum": 0, "default": 800.0 }),
            );
            properties.insert(
                "font-size".to_owned(),
                json!({ "type": "integer", "minimum": 12, "maximum": 28, "default": 16 }),
            );
            properties.insert(
                "line-height".to_owned(),
                json!({ "type": "number", "minimum": 1.2, "maximum": 2.2, "default": 1.625 }),
            );
            properties.insert(
                "dark".to_owned(),
                json!({ "type": "boolean", "default": false }),
            );
            properties.insert(
                "editing".to_owned(),
                json!({ "type": "boolean", "default": false }),
            );
            properties.insert(
                "metrics".to_owned(),
                json!({ "type": "string", "description": "Inline JSON metrics table or path to a JSON file" }),
            );
            if name == "scene" {
                properties.insert(
                    "viewport".to_owned(),
                    json!({ "type": "string", "description": "<top>,<bottom> in content coordinates" }),
                );
            }
            properties.insert("output".to_owned(), json!({ "type": "string" }));
            properties.insert(
                "format".to_owned(),
                json!({ "enum": ["json", "jsonl", "text"] }),
            );
            json!({
                "type": "object",
                "required": ["input"],
                "properties": Value::Object(properties),
                "additionalProperties": false
            })
        }
        "validate" => json!({
            "type": "object",
            "required": ["input"],
            "properties": {
                "input": { "type": "string" },
                "strict": { "type": "boolean", "default": false },
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        _ => json!({ "type": "object" }),
    }
}

fn output_schema(name: &str) -> Value {
    match name {
        "capabilities" => json!({
            "type": "object",
            "required": ["name", "version", "schema", "schema_versions", "commands", "features", "limits"],
            "properties": {
                "name": { "type": "string" },
                "version": { "type": "string" },
                "schema": { "type": "string" },
                "schema_versions": { "type": "array", "items": { "type": "integer" } },
                "commands": { "type": "array", "items": { "type": "object" } },
                "features": { "type": "array", "items": { "type": "string" } },
                "limits": { "type": "object" }
            }
        }),
        "schema" => json!({
            "type": "object",
            "required": ["schema_version"],
            "properties": {
                "schema_version": { "type": "integer" },
                "command": { "type": "string" },
                "input": { "type": "object" },
                "output": { "type": "object" },
                "commands": { "type": "object" }
            }
        }),
        "parse" => json!({
            "type": "object",
            "required": ["source_len", "node_count", "blocks", "outline", "definitions"],
            "properties": {
                "source_len": { "type": "integer" },
                "node_count": { "type": "integer" },
                "blocks": { "type": "array", "items": { "type": "object" } },
                "outline": { "type": "array", "items": { "type": "object" } },
                "definitions": { "type": "array", "items": { "type": "object" } }
            }
        }),
        "document" => json!({
            "type": "object",
            "required": ["source_len", "eol", "block_count", "semantic_hash", "blocks", "roundtrip"],
            "properties": {
                "source_len": { "type": "integer" },
                "eol": { "enum": ["lf", "crlf"] },
                "block_count": { "type": "integer" },
                "semantic_hash": { "type": "string" },
                "blocks": { "type": "array", "items": { "type": "object" } },
                "roundtrip": { "type": "object" }
            }
        }),
        "outline" => json!({
            "type": "object",
            "required": ["count", "items"],
            "properties": {
                "count": { "type": "integer" },
                "items": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["depth", "text", "start", "end"],
                        "properties": {
                            "depth": { "type": "integer" },
                            "text": { "type": "string" },
                            "start": { "type": "integer" },
                            "end": { "type": "integer" }
                        }
                    }
                }
            }
        }),
        "links" => json!({
            "type": "object",
            "required": ["counts", "definitions", "links"],
            "properties": {
                "counts": { "type": "object" },
                "definitions": { "type": "array", "items": { "type": "object" } },
                "links": { "type": "array", "items": { "type": "object" } }
            }
        }),
        "footnotes" => json!({
            "type": "object",
            "required": ["counts", "definitions", "references"],
            "properties": {
                "counts": { "type": "object" },
                "definitions": { "type": "array", "items": { "type": "object" } },
                "references": { "type": "array", "items": { "type": "object" } }
            }
        }),
        "layout" => json!({
            "type": "object",
            "required": ["width", "font_size", "line_height", "dark", "editing", "block_count", "total_height", "blocks", "media_requests"],
            "properties": {
                "width": { "type": "number" },
                "font_size": { "type": "integer" },
                "line_height": { "type": "number" },
                "dark": { "type": "boolean" },
                "editing": { "type": "boolean" },
                "block_count": { "type": "integer" },
                "total_height": { "type": "number" },
                "blocks": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["id", "top", "height", "item_count"],
                        "properties": {
                            "id": { "type": "integer" },
                            "top": { "type": "number" },
                            "height": { "type": "number" },
                            "item_count": { "type": "integer" }
                        }
                    }
                },
                "media_requests": { "type": "array", "items": { "type": "object" } }
            }
        }),
        "scene" => json!({
            "type": "object",
            "required": ["viewport", "layout", "ops", "hits", "a11y", "media_requests"],
            "properties": {
                "viewport": { "type": "object" },
                "layout": { "type": "object" },
                "ops": { "type": "object" },
                "hits": { "type": "object" },
                "a11y": { "type": "object" },
                "media_requests": { "type": "array", "items": { "type": "object" } }
            }
        }),
        "validate" => json!({
            "type": "object",
            "required": ["ok", "strict", "diagnostics"],
            "properties": {
                "ok": { "type": "boolean" },
                "strict": { "type": "boolean" },
                "diagnostics": { "type": "array", "items": { "type": "object" } }
            }
        }),
        "version" => json!({
            "type": "object",
            "required": ["name", "version", "schema", "schema_version"],
            "properties": {
                "name": { "type": "string" },
                "version": { "type": "string" },
                "schema": { "type": "string" },
                "schema_version": { "type": "integer" }
            }
        }),
        "help" => json!({
            "type": "object",
            "required": ["usage", "commands", "text"],
            "properties": {
                "usage": { "type": "string" },
                "commands": { "type": "array", "items": { "type": "object" } },
                "text": { "type": "string" }
            }
        }),
        _ => json!({ "type": "object" }),
    }
}

pub fn schema_for_command(name: &str) -> Option<Value> {
    if !COMMAND_DOCS.iter().any(|doc| doc.name == name) {
        return None;
    }
    Some(json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "command": name,
        "schema_version": SCHEMA_VERSION,
        "input": input_schema(name),
        "output": output_schema(name)
    }))
}

fn commands_json() -> Vec<Value> {
    COMMAND_DOCS
        .iter()
        .map(|doc| {
            json!({
                "name": doc.name,
                "summary": doc.summary,
                "needs_input": doc.needs_input,
                "options": doc.options
            })
        })
        .collect()
}

pub fn capabilities_command(_args: &ParsedArgs) -> Result<Response, CliError> {
    let data = json!({
        "name": "aimio-core",
        "version": env!("CARGO_PKG_VERSION"),
        "schema": ENVELOPE_SCHEMA,
        "schema_versions": [SCHEMA_VERSION],
        "commands": commands_json(),
        "global_options": {
            "input": { "syntax": "--input <path|->", "description": "Input file path or '-' for stdin" },
            "output": { "syntax": "--output <path>", "description": "Atomic file output; default stdout" },
            "format": { "syntax": "--format <json|jsonl|text>", "default": "json" },
            "schema_version": { "syntax": "--schema-version 1", "default": 1 }
        },
        "formats": ["json", "jsonl", "text"],
        "features": [
            "parse-ast",
            "document-richtext",
            "semantic-outline-links-footnotes",
            "headless-layout-fixed-metrics",
            "headless-scene",
            "validate-roundtrip"
        ],
        "limits": {
            "max_input_bytes": MAX_INPUT_BYTES,
            "max_metrics_bytes": MAX_METRICS_BYTES
        },
        "security": {
            "network": false,
            "interactive": false,
            "default_read_only": true,
            "writes": "explicit --output only (temp file + rename)"
        }
    });
    Ok(Response::json(data))
}

pub fn schema_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let option_command = args.value("--command").map(str::to_owned);
    if args.positionals.len() > 1 {
        return Err(CliError::invalid_argument(
            "schema accepts at most one command name",
        ));
    }
    let positional = args.positionals.first().cloned();
    if option_command.is_some() && positional.is_some() {
        return Err(CliError::invalid_argument(
            "schema accepts either --command or a positional command, not both",
        ));
    }
    match option_command.or(positional) {
        Some(name) => {
            let Some(schema) = schema_for_command(&name) else {
                return Err(CliError::invalid_argument(format!(
                    "unknown command `{name}` for schema"
                )));
            };
            Ok(Response::json(schema))
        }
        None => {
            let mut commands = Map::new();
            for doc in COMMAND_DOCS {
                if let Some(schema) = schema_for_command(doc.name) {
                    commands.insert(doc.name.to_owned(), schema);
                }
            }
            let data = json!({
                "schema_version": SCHEMA_VERSION,
                "commands": Value::Object(commands)
            });
            Ok(Response::json(data))
        }
    }
}

pub fn version_command(_args: &ParsedArgs) -> Result<Response, CliError> {
    let data = json!({
        "name": "aimio-core",
        "version": env!("CARGO_PKG_VERSION"),
        "schema": ENVELOPE_SCHEMA,
        "schema_version": SCHEMA_VERSION
    });
    let text = format!("aimio-core {}\n", env!("CARGO_PKG_VERSION"));
    Ok(Response::json(data).plain(text))
}

pub fn help_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let text = help_text();
    let data = json!({
        "usage": "aimio-core <command> [options]",
        "commands": commands_json(),
        "requested_command": args.positionals.first(),
        "text": text
    });
    Ok(Response::json(data).plain(text))
}
