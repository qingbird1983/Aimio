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
        name: "edit",
        summary: "Apply JSON edit ops to Markdown and emit the new document",
        needs_input: true,
        options: &["--ops", "--in-place"],
    },
    CommandDoc {
        name: "export",
        summary: "Export Markdown as derived markdown, plain text or semantic HTML",
        needs_input: true,
        options: &["--to"],
    },
    CommandDoc {
        name: "batch",
        summary: "Run JSONL requests (id/command/args) one per line and emit JSONL responses",
        needs_input: true,
        options: &["--summary"],
    },
    CommandDoc {
        name: "workspace",
        summary: "Read-only workspace scan, sidebar rows, path/link resolution and file action plans",
        needs_input: true,
        options: &[
            "--action",
            "--root",
            "--compare",
            "--link",
            "--name",
            "--base",
            "--ext",
        ],
    },
    CommandDoc {
        name: "translate",
        summary: "Inspect translation units, render views and export derived translation markdown (no network)",
        needs_input: true,
        options: &["--action", "--cache", "--view"],
    },
    CommandDoc {
        name: "settings",
        summary: "Read, validate and redact Aimio config without modifying it",
        needs_input: false,
        options: &["--action"],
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
            "--paragraph-spacing",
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
            "--paragraph-spacing",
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
        options: &["--command"],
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
  edit             Apply JSON edit ops -> new document (--input, --ops <json|->, --in-place)
  export           Export derived format (--input, --to markdown|text|html)
  batch            JSONL requests (--input <jsonl|->, --summary; one response envelope per line)
  workspace        Read-only workspace actions (--action scan|rows|path|link|save-as|validate-name|next-path|targets)
  translate        Translation units/cache/render/export (--input, --action plan|render|export, --cache, --view)
  settings         Config read/validate/path, redacted (--input <config.json>, --action show|validate|path)
  outline          Headings outline (--input)
  links            Links/images/references/definitions (--input)
  footnotes        Footnote definitions/references (--input)
  layout           Headless layout summary (--input, --width, --font-size, --line-height, --paragraph-spacing, --dark, --editing, --metrics)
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

mod input;
mod output;

use input::input_schema;
use output::output_schema;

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
            "validate-roundtrip",
            "edit-ops",
            "export-markdown-text-html",
            "batch-jsonl",
            "workspace-scan-rows-path",
            "translate-units-cache-export",
            "settings-config-validate"
        ],
        "limits": {
            "max_input_bytes": MAX_INPUT_BYTES,
            "max_metrics_bytes": MAX_METRICS_BYTES
        },
        "security": {
            "network": false,
            "interactive": false,
            "default_read_only": true,
            "writes": "explicit --output or edit --in-place only (temp file + rename; export/translate/settings --output must not equal the source document or config); config and workspace files are never modified"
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
    let requested = args
        .value("--command")
        .or_else(|| args.positionals.first().map(String::as_str));
    let data = json!({
        "usage": "aimio-core <command> [options]",
        "commands": commands_json(),
        "requested_command": requested,
        "text": text
    });
    Ok(Response::json(data).plain(text))
}
