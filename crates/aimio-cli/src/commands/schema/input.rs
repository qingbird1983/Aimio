//! 各命令的输入参数 JSON Schema（手写，零额外依赖）。

use serde_json::{Map, Value, json};

use super::COMMAND_DOCS;

pub(super) fn input_schema(name: &str) -> Value {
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
        "edit" => json!({
            "type": "object",
            "required": ["input", "ops"],
            "properties": {
                "input": { "type": "string", "description": "Markdown file path or '-' for stdin" },
                "ops": { "type": "string", "description": "Inline JSON array of op objects, or '-' to read ops from stdin (input must be a file then)" },
                "in-place": { "type": "boolean", "default": false, "description": "Atomically rewrite the input file (rejected with stdin input or --output)" },
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "export" => json!({
            "type": "object",
            "required": ["input", "to"],
            "properties": {
                "input": { "type": "string", "description": "Markdown file path or '-' for stdin" },
                "to": { "enum": ["markdown", "text", "html"], "description": "Derived export format" },
                "output": { "type": "string", "description": "Atomic output file; must not point to the source document" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "batch" => json!({
            "type": "object",
            "required": ["input"],
            "properties": {
                "input": { "type": "string", "description": "JSONL requests file path or '-' for stdin" },
                "summary": { "type": "boolean", "default": false, "description": "Append a final summary envelope line" },
                "output": { "type": "string" },
                "format": { "enum": ["jsonl"] }
            },
            "additionalProperties": false
        }),
        "workspace" => json!({
            "type": "object",
            "properties": {
                "input": {
                    "type": "string",
                    "description": "Directory for scan/next-path/targets; JSON spec file or '-' for rows; literal path for path; current document for link; target path for save-as"
                },
                "action": {
                    "enum": ["scan", "rows", "path", "link", "save-as", "validate-name", "next-path", "targets"],
                    "default": "scan"
                },
                "root": { "type": "string", "description": "Workspace root for --action path" },
                "compare": { "type": "string", "description": "Second path to compare with --action path" },
                "link": { "type": "string", "description": "Raw link target for --action link" },
                "name": { "type": "string", "description": "Component name to validate with --action validate-name" },
                "base": { "type": "string", "description": "Base file name for --action next-path" },
                "ext": { "type": "string", "description": "Optional extension for --action next-path" },
                "output": { "type": "string" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "translate" => json!({
            "type": "object",
            "required": ["input"],
            "properties": {
                "input": { "type": "string", "description": "Markdown file path or '-' for stdin" },
                "action": { "enum": ["plan", "render", "export"], "default": "plan" },
                "cache": { "type": "string", "description": "Translation cache JSON path (missing file = empty cache; never written)" },
                "view": { "enum": ["both", "translation", "source"], "default": "both" },
                "output": { "type": "string", "description": "Atomic output file; for export must not point to the source document" },
                "format": { "enum": ["json", "jsonl", "text"] }
            },
            "additionalProperties": false
        }),
        "settings" => json!({
            "type": "object",
            "properties": {
                "input": { "type": "string", "description": "Config file path; defaults to the Aimio config path (stdin '-' is not supported)" },
                "action": { "enum": ["show", "validate", "path"], "default": "show" },
                "output": { "type": "string", "description": "Output file; must not point to the config file" },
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
                json!({ "type": "integer", "minimum": 12, "maximum": 28, "default": 15 }),
            );
            properties.insert(
                "line-height".to_owned(),
                json!({ "type": "number", "minimum": 1.2, "maximum": 2.2, "default": 1.4 }),
            );
            properties.insert(
                "paragraph-spacing".to_owned(),
                json!({ "type": "number", "minimum": 0.0, "maximum": 24.0, "default": 8.0 }),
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
