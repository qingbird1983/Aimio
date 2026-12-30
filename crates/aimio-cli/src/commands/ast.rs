//! `parse` / `outline` / `links` / `footnotes`：Markdown AST 与纯查询输出。

use std::collections::{BTreeMap, BTreeSet};

use aimio_markdown::parse::{Align, Document, Node, NodeKind, outline};
use aimio_markdown::semantic::footnote::FootnoteIndex;
use serde_json::{Value, json};

use super::{Response, map_parse_error, read_input};
use crate::args::ParsedArgs;
use crate::error::CliError;

fn parse_doc(source: &str) -> Result<Document, CliError> {
    Document::parse(source).map_err(map_parse_error)
}

fn align_name(align: Align) -> &'static str {
    match align {
        Align::Left => "left",
        Align::Right => "right",
        Align::Center => "center",
        Align::None => "none",
    }
}

pub(super) fn node_type_attrs(kind: &NodeKind) -> (&'static str, Value) {
    match kind {
        NodeKind::Root => ("root", json!({})),
        NodeKind::Paragraph => ("paragraph", json!({})),
        NodeKind::Heading { depth } => ("heading", json!({ "depth": depth })),
        NodeKind::Blockquote => ("blockquote", json!({})),
        NodeKind::List {
            ordered,
            start,
            spread,
        } => (
            "list",
            json!({ "ordered": ordered, "start": start, "spread": spread }),
        ),
        NodeKind::ListItem { checked, spread } => {
            ("list_item", json!({ "checked": checked, "spread": spread }))
        }
        NodeKind::Code { lang, value } => ("code", json!({ "lang": lang, "value": value })),
        NodeKind::Yaml { value } => ("yaml", json!({ "value": value })),
        NodeKind::Math { value } => ("math", json!({ "value": value })),
        NodeKind::ThematicBreak => ("thematic_break", json!({})),
        NodeKind::Html { value } => ("html", json!({ "value": value })),
        NodeKind::Table { align } => (
            "table",
            json!({ "align": align.iter().map(|value| align_name(*value)).collect::<Vec<_>>() }),
        ),
        NodeKind::TableRow => ("table_row", json!({})),
        NodeKind::TableCell => ("table_cell", json!({})),
        NodeKind::FootnoteDefinition { identifier, label } => (
            "footnote_definition",
            json!({ "identifier": identifier, "label": label }),
        ),
        NodeKind::Definition {
            identifier,
            label,
            url,
            title,
        } => (
            "definition",
            json!({ "identifier": identifier, "label": label, "url": url, "title": title }),
        ),
        NodeKind::Text { value } => ("text", json!({ "value": value })),
        NodeKind::Strong => ("strong", json!({})),
        NodeKind::Emphasis => ("emphasis", json!({})),
        NodeKind::Delete => ("delete", json!({})),
        NodeKind::Highlight => ("highlight", json!({})),
        NodeKind::Subscript => ("subscript", json!({})),
        NodeKind::Superscript => ("superscript", json!({})),
        NodeKind::InlineCode { value } => ("inline_code", json!({ "value": value })),
        NodeKind::InlineMath { value } => ("inline_math", json!({ "value": value })),
        NodeKind::Break => ("break", json!({})),
        NodeKind::Link { url, title } => ("link", json!({ "url": url, "title": title })),
        NodeKind::Image { alt, url, title } => {
            ("image", json!({ "alt": alt, "url": url, "title": title }))
        }
        NodeKind::LinkReference { identifier, label } => (
            "link_reference",
            json!({ "identifier": identifier, "label": label }),
        ),
        NodeKind::ImageReference {
            identifier,
            label,
            alt,
        } => (
            "image_reference",
            json!({ "identifier": identifier, "label": label, "alt": alt }),
        ),
        NodeKind::FootnoteReference { identifier, label } => (
            "footnote_reference",
            json!({ "identifier": identifier, "label": label }),
        ),
        NodeKind::Other => ("other", json!({})),
    }
}

fn node_to_json(node: &Node) -> Value {
    let (node_type, attrs) = node_type_attrs(node.kind());
    let range = node.range();
    let children: Vec<Value> = node.children().iter().map(node_to_json).collect();
    json!({
        "type": node_type,
        "range": { "start": range.start, "end": range.end },
        "attrs": attrs,
        "children": children
    })
}

fn node_count(node: &Node) -> usize {
    1 + node.children().iter().map(node_count).sum::<usize>()
}

fn outline_items(doc: &Document) -> Vec<Value> {
    outline(doc)
        .into_iter()
        .map(|heading| {
            json!({
                "depth": heading.depth,
                "text": heading.text,
                "start": heading.range.start,
                "end": heading.range.end
            })
        })
        .collect()
}

fn collect_definition_nodes(node: &Node, out: &mut Vec<Value>) {
    if let NodeKind::Definition {
        identifier,
        label,
        url,
        title,
    } = node.kind()
    {
        let range = node.range();
        out.push(json!({
            "identifier": identifier,
            "label": label,
            "url": url,
            "title": title,
            "start": range.start,
            "end": range.end
        }));
    }
    for child in node.children() {
        collect_definition_nodes(child, out);
    }
}

pub fn parse_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let source = read_input(args.require_input()?)?;
    let doc = parse_doc(&source)?;
    let blocks: Vec<Value> = doc.blocks().iter().map(node_to_json).collect();
    let mut definitions = Vec::new();
    collect_definition_nodes(doc.root(), &mut definitions);
    let data = json!({
        "source_len": source.len(),
        "node_count": node_count(doc.root()),
        "blocks": blocks,
        "outline": outline_items(&doc),
        "definitions": definitions
    });
    Ok(Response::json(data))
}

pub fn outline_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let source = read_input(args.require_input()?)?;
    let doc = parse_doc(&source)?;
    let items = outline_items(&doc);
    let data = json!({
        "count": items.len(),
        "items": items
    });
    Ok(Response::json(data))
}

fn collect_links(doc: &Document, node: &Node, out: &mut Vec<Value>) {
    let range = node.range();
    match node.kind() {
        NodeKind::Link { url, title } => out.push(json!({
            "kind": "link",
            "url": url,
            "title": title,
            "start": range.start,
            "end": range.end
        })),
        NodeKind::Image { alt, url, title } => out.push(json!({
            "kind": "image",
            "url": url,
            "alt": alt,
            "title": title,
            "start": range.start,
            "end": range.end
        })),
        NodeKind::LinkReference { identifier, label } => {
            let definition = doc.link_definition(identifier);
            out.push(json!({
                "kind": "reference",
                "identifier": identifier,
                "label": label,
                "resolved_url": definition.map(|item| item.url.clone()),
                "resolved_title": definition.and_then(|item| item.title.clone()),
                "start": range.start,
                "end": range.end
            }));
        }
        NodeKind::ImageReference {
            identifier,
            label,
            alt,
        } => {
            let definition = doc.link_definition(identifier);
            out.push(json!({
                "kind": "image_reference",
                "identifier": identifier,
                "label": label,
                "alt": alt,
                "resolved_url": definition.map(|item| item.url.clone()),
                "resolved_title": definition.and_then(|item| item.title.clone()),
                "start": range.start,
                "end": range.end
            }));
        }
        _ => {}
    }
    for child in node.children() {
        collect_links(doc, child, out);
    }
}

pub fn links_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let source = read_input(args.require_input()?)?;
    let doc = parse_doc(&source)?;
    let mut definitions = Vec::new();
    collect_definition_nodes(doc.root(), &mut definitions);
    let mut links = Vec::new();
    collect_links(&doc, doc.root(), &mut links);
    let data = json!({
        "counts": {
            "definitions": definitions.len(),
            "links": links.len()
        },
        "definitions": definitions,
        "links": links
    });
    Ok(Response::json(data))
}

struct FootnoteScan {
    definitions: Vec<Value>,
    references: Vec<Value>,
    definition_ids: BTreeSet<String>,
    reference_counts: BTreeMap<String, usize>,
}

fn collect_footnotes(node: &Node, scan: &mut FootnoteScan) {
    let range = node.range();
    match node.kind() {
        NodeKind::FootnoteDefinition { identifier, label } => {
            scan.definition_ids.insert(identifier.clone());
            scan.definitions.push(json!({
                "identifier": identifier,
                "label": label,
                "start": range.start,
                "end": range.end
            }));
        }
        NodeKind::FootnoteReference { identifier, label } => {
            let index = scan.reference_counts.entry(identifier.clone()).or_insert(0);
            *index += 1;
            scan.references.push(json!({
                "identifier": identifier,
                "label": label,
                "index": *index,
                "start": range.start,
                "end": range.end
            }));
        }
        _ => {}
    }
    for child in node.children() {
        collect_footnotes(child, scan);
    }
}

pub fn footnotes_command(args: &ParsedArgs) -> Result<Response, CliError> {
    let source = read_input(args.require_input()?)?;
    let doc = parse_doc(&source)?;
    let mut scan = FootnoteScan {
        definitions: Vec::new(),
        references: Vec::new(),
        definition_ids: BTreeSet::new(),
        reference_counts: BTreeMap::new(),
    };
    collect_footnotes(doc.root(), &mut scan);
    let index = FootnoteIndex::build(&doc);
    let mut unresolved = 0usize;
    for reference in &mut scan.references {
        let identifier = reference
            .get("identifier")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let number = index.number(&identifier);
        let resolved = scan.definition_ids.contains(&identifier);
        if let Some(object) = reference.as_object_mut() {
            object.insert("number".to_owned(), json!(number));
            object.insert("resolved".to_owned(), json!(resolved));
        }
        if !resolved {
            unresolved += 1;
        }
    }
    for definition in &mut scan.definitions {
        let identifier = definition
            .get("identifier")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let number = index.number(&identifier);
        let reference_count = index
            .definition_info(&identifier)
            .map(|(_, count)| count)
            .unwrap_or(0);
        if let Some(object) = definition.as_object_mut() {
            object.insert("number".to_owned(), json!(number));
            object.insert("reference_count".to_owned(), json!(reference_count));
        }
    }
    let data = json!({
        "counts": {
            "definitions": scan.definitions.len(),
            "references": scan.references.len(),
            "unresolved_references": unresolved
        },
        "definitions": scan.definitions,
        "references": scan.references
    });
    Ok(Response::json(data))
}
