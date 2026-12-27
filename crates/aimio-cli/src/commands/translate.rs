//! `translate`：切块 / 缓存计划 / 视图渲染 / 译文派生导出（Q-206；默认只读、无网络）。
//!
//! CLI 只做参数解析、缓存错误映射与序列化；切块、计划、渲染与导出全部复用
//! `aimio-translate` 公开入口，不调用 provider、不读环境凭据。

use std::path::Path;

use aimio_markdown::parse::Document;
use aimio_translate::{
    CacheError, TranslationCache, TranslationUnit, UnitKind, ViewMode, export_path,
    export_translation, plan, render_view, split_units,
};
use serde_json::{Value, json};

use super::{Response, ensure_output_not_source, map_parse_error, parse_action, read_input};
use crate::args::ParsedArgs;
use crate::error::{CliError, ErrorCode, io_error};

fn unit_kind(kind: UnitKind) -> &'static str {
    match kind {
        UnitKind::Paragraph => "paragraph",
        UnitKind::Heading => "heading",
        UnitKind::Table => "table",
        UnitKind::Verbatim => "verbatim",
    }
}

fn load_cache(path: Option<&str>) -> Result<(TranslationCache, Option<String>), CliError> {
    let Some(path) = path else {
        return Ok((TranslationCache::new(), None));
    };
    let cache = TranslationCache::load(Path::new(path)).map_err(|error| match error {
        CacheError::Io(error) => io_error("open translation cache", &error),
        CacheError::Json(error) => CliError::new(
            ErrorCode::InvalidInput,
            format!("translation cache is not valid JSON: {error}"),
        )
        .with_details(json!({
            "line": error.line(),
            "column": error.column()
        })),
        CacheError::Version { found, expected } => CliError::new(
            ErrorCode::InvalidInput,
            format!("unsupported translation cache format version {found} (expected {expected})"),
        )
        .with_details(json!({ "found": found, "expected": expected })),
    })?;
    Ok((cache, Some(path.to_owned())))
}

fn units_json(units: &[TranslationUnit]) -> Vec<Value> {
    units
        .iter()
        .enumerate()
        .map(|(index, unit)| {
            let range = unit.range();
            json!({
                "index": index,
                "kind": unit_kind(unit.kind()),
                "translatable": unit.is_translatable(),
                "key": unit.key(),
                "start": range.start,
                "end": range.end,
                "source": unit.source()
            })
        })
        .collect()
}

fn parse_view(args: &ParsedArgs) -> Result<(&'static str, ViewMode), CliError> {
    match args.value("--view").unwrap_or("both") {
        "both" => Ok(("both", ViewMode::Both)),
        "translation" => Ok(("translation", ViewMode::TranslationOnly)),
        "source" => Ok(("source", ViewMode::SourceOnly)),
        other => Err(CliError::invalid_argument(format!(
            "invalid --view `{other}` (expected both|translation|source)"
        ))),
    }
}

pub fn translate_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let action = parse_action(args, "plan", &["plan", "render", "export"])?;
    let input = args.require_input()?;
    if action == "export" {
        ensure_output_not_source(input, args.output.as_deref(), "document")?;
    }
    let source = read_input(input)?;
    let doc = Document::parse(&source).map_err(map_parse_error)?;
    let units = split_units(&doc);
    let (cache, cache_path) = load_cache(args.value("--cache"))?;
    let translated = units.iter().filter(|unit| unit.is_translatable()).count();
    let base = |action: &str| {
        json!({
            "action": action,
            "units_count": units.len(),
            "translatable_count": translated,
            "cache": cache_path
        })
    };
    match action {
        "plan" => {
            let plan = plan(&units, &cache);
            let mut data = base("plan");
            if let Some(object) = data.as_object_mut() {
                object.insert("units".to_owned(), json!(units_json(&units)));
                object.insert(
                    "plan".to_owned(),
                    json!({ "hits": plan.hits, "missing": plan.missing }),
                );
            }
            let text = units
                .iter()
                .map(TranslationUnit::source)
                .collect::<Vec<_>>()
                .join("\n\n");
            Ok(Response::json(data).plain(text))
        }
        "render" => {
            let (view, mode) = parse_view(args)?;
            let content = render_view(&source, &units, &cache, mode);
            let mut data = base("render");
            if let Some(object) = data.as_object_mut() {
                object.insert("view".to_owned(), json!(view));
                object.insert("content".to_owned(), json!(content));
            }
            Ok(Response::json(data).plain(content))
        }
        "export" => {
            let content = export_translation(&source, &units, &cache);
            let derived_path = if input == "-" {
                Value::Null
            } else {
                json!(export_path(Path::new(input)).to_string_lossy())
            };
            let mut data = base("export");
            if let Some(object) = data.as_object_mut() {
                object.insert("content".to_owned(), json!(content));
                object.insert("derived_path".to_owned(), derived_path);
            }
            Ok(Response::json(data).plain(content))
        }
        _ => unreachable!("validated --action"),
    }
}
