//! 笔记方言导出辅助（Phase-30）：纯文本/HTML 导出按 WikiLink/嵌入/标签/`[TOC]` 口径展开。
//!
//! 纯函数，只消费文本切片与 `TocEntry`；供 `export_text` 调用。

use super::export_text::escape_html;
use crate::heading::TocEntry;
use crate::note_dialect::{DialectPiece, split_note_dialect, wiki_link_label};

/// 普通文本片段的方言可读化（纯文本导出）：WikiLink→显示文字；嵌入→目标名；标签原样。
pub(super) fn dialect_plain(slice: &str, prev: Option<char>, out: &mut String) {
    for piece in split_note_dialect(slice, prev) {
        match piece {
            DialectPiece::Plain { start, end } | DialectPiece::Tag { start, end } => {
                out.push_str(&slice[start..end]);
            }
            DialectPiece::WikiLink {
                target,
                alias,
                anchor,
                ..
            } => out.push_str(&wiki_link_label(
                &target,
                alias.as_deref(),
                anchor.as_deref(),
            )),
            DialectPiece::Embed { target, .. } => out.push_str(&target),
        }
    }
}

/// WikiLink 在 HTML 导出中的相对 href（目标省略扩展名补 `.md`；有锚点追加 `#anchor`）。
fn wiki_href(target: &str, anchor: Option<&str>) -> String {
    let mut href = if target.is_empty() {
        String::new()
    } else if target.ends_with(".md") || target.ends_with(".markdown") {
        target.to_owned()
    } else {
        format!("{target}.md")
    };
    if let Some(anchor) = anchor {
        href.push('#');
        href.push_str(anchor);
    }
    href
}

/// 普通文本片段的方言 HTML：WikiLink→`<a class="wikilink">`；嵌入→`<img>`；标签→`<span class="tag">`。
pub(super) fn dialect_html(slice: &str, prev: Option<char>) -> String {
    let mut out = String::new();
    for piece in split_note_dialect(slice, prev) {
        match piece {
            DialectPiece::Plain { start, end } => out.push_str(&escape_html(&slice[start..end])),
            DialectPiece::Tag { start, end } => out.push_str(&format!(
                "<span class=\"tag\">{}</span>",
                escape_html(&slice[start..end])
            )),
            DialectPiece::WikiLink {
                target,
                alias,
                anchor,
                ..
            } => {
                let label = wiki_link_label(&target, alias.as_deref(), anchor.as_deref());
                let href = wiki_href(&target, anchor.as_deref());
                out.push_str(&format!(
                    "<a class=\"wikilink\" href=\"{}\">{}</a>",
                    escape_html(&href),
                    escape_html(&label)
                ));
            }
            DialectPiece::Embed { target, width, .. } => {
                let width_attr = width
                    .map(|width| format!(" width=\"{width}\""))
                    .unwrap_or_default();
                out.push_str(&format!(
                    "<img src=\"{}\" alt=\"{}\"{width_attr}>",
                    escape_html(&target),
                    escape_html(&target)
                ));
            }
        }
    }
    out
}

/// `[TOC]` 块纯文本导出：条目按层级缩进展开。
pub(super) fn toc_plain(entries: &[TocEntry]) -> String {
    entries
        .iter()
        .map(|entry| {
            format!(
                "{}{}",
                "  ".repeat(entry.depth.saturating_sub(1) as usize),
                entry.text
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// `[TOC]` 块 HTML 导出：`<nav class="toc">` 链接列表（href 指向标题 slug）。
pub(super) fn toc_html(entries: &[TocEntry]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let items: Vec<String> = entries
        .iter()
        .map(|entry| {
            format!(
                "<li class=\"toc-depth-{}\"><a href=\"#{}\">{}</a></li>",
                entry.depth,
                escape_html(&entry.slug),
                escape_html(&entry.text)
            )
        })
        .collect();
    format!("<nav class=\"toc\"><ul>{}</ul></nav>", items.join(""))
}
