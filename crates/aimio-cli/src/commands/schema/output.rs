//! 各命令的输出 JSON Schema（手写，零额外依赖）。

use serde_json::{Value, json};

pub(super) fn output_schema(name: &str) -> Value {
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
        "edit" => json!({
            "type": "object",
            "required": ["changed", "ops_applied", "markdown", "results", "block_count", "semantic_hash", "in_place"],
            "properties": {
                "changed": { "type": "boolean" },
                "ops_applied": { "type": "integer" },
                "markdown": { "type": "string" },
                "results": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["index", "op", "changed", "outputs"],
                        "properties": {
                            "index": { "type": "integer" },
                            "op": { "type": "string" },
                            "changed": { "type": "boolean" },
                            "outputs": { "type": "object" }
                        }
                    }
                },
                "block_count": { "type": "integer" },
                "semantic_hash": { "type": "string" },
                "in_place": { "type": "boolean" }
            }
        }),
        "export" => json!({
            "type": "object",
            "required": ["format", "content", "source_len", "output_len"],
            "properties": {
                "format": { "enum": ["markdown", "text", "html"] },
                "content": { "type": "string" },
                "source_len": { "type": "integer" },
                "output_len": { "type": "integer" }
            }
        }),
        "batch" => json!({
            "type": "string",
            "description": "JSONL: one response envelope per request line, with `id` inserted as the first field"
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
