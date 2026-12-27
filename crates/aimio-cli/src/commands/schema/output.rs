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
        "workspace" => json!({
            "type": "object",
            "required": ["action"],
            "description": "Shape depends on --action: scan {root,label,truncated,counts,entries}; rows {workspaces,formats_empty,count,rows,scanned}; path {native,absolute,plain,exists,root?,relative?,compare?,same?,same_resolved?}; link {input,link,resolve,open}; save-as {input,valid,target,conflict}; validate-name {name,valid}; next-path {dir,base,ext,path}; targets {input,markdown_targets,move_targets}",
            "properties": {
                "action": {
                    "enum": ["scan", "rows", "path", "link", "save-as", "validate-name", "next-path", "targets"]
                },
                "root": { "type": "string" },
                "label": { "type": "string" },
                "truncated": { "type": "boolean" },
                "counts": { "type": "object" },
                "entries": { "type": "array", "items": { "type": "object" } },
                "rows": { "type": "array", "items": { "type": "object" } },
                "scanned": { "type": "array", "items": { "type": "object" } },
                "path": { "type": ["string", "null"] },
                "resolve": { "type": "object" },
                "open": { "type": "object" },
                "valid": { "type": "boolean" },
                "target": { "type": ["string", "null"] },
                "conflict": { "type": ["string", "null"] },
                "markdown_targets": { "type": "array", "items": { "type": "string" } },
                "move_targets": { "type": "array", "items": { "type": "string" } }
            }
        }),
        "translate" => json!({
            "type": "object",
            "required": ["action", "units_count", "translatable_count", "cache"],
            "description": "plan adds units + plan{hits,missing}; render adds view + content; export adds content + derived_path",
            "properties": {
                "action": { "enum": ["plan", "render", "export"] },
                "units_count": { "type": "integer" },
                "translatable_count": { "type": "integer" },
                "cache": { "type": ["string", "null"] },
                "units": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["index", "kind", "translatable", "key", "start", "end", "source"],
                        "properties": {
                            "index": { "type": "integer" },
                            "kind": { "enum": ["paragraph", "heading", "table", "verbatim"] },
                            "translatable": { "type": "boolean" },
                            "key": { "type": "string" },
                            "start": { "type": "integer" },
                            "end": { "type": "integer" },
                            "source": { "type": "string" }
                        }
                    }
                },
                "plan": { "type": "object" },
                "view": { "enum": ["both", "translation", "source"] },
                "content": { "type": "string" },
                "derived_path": { "type": ["string", "null"] }
            }
        }),
        "settings" => json!({
            "type": "object",
            "required": ["action"],
            "description": "path {path,exists}; validate {source,exists,valid,format_version,version,providers,workspaces,shortcuts}; show adds redacted + config with providers[].api_key replaced by '<redacted>'",
            "properties": {
                "action": { "enum": ["show", "validate", "path"] },
                "path": { "type": "string" },
                "source": { "type": "string" },
                "exists": { "type": "boolean" },
                "valid": { "type": "boolean" },
                "redacted": { "type": "boolean" },
                "config": { "type": "object" },
                "format_version": { "type": "integer" },
                "version": { "type": "integer" },
                "providers": { "type": "integer" },
                "workspaces": { "type": "integer" },
                "shortcuts": { "type": "integer" }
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
