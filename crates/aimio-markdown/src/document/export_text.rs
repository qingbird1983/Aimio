//! 派生格式导出：纯文本与语义化 HTML 片段（Q-205-B；纯函数、零 UI）。
//!
//! 只消费 `RichDoc` 模型；不读解析 AST、不依赖 `render`/`typeset`。输出为确定性文本，
//! 供 `aimio-core export --to text|html` 使用。

use super::export_dialect::{dialect_html, dialect_plain, toc_html, toc_plain};
use crate::document::export::ExportError;
use crate::document::import::import_inline;
use crate::document::model::*;
use crate::document::toc::{doc_toc_entries, is_toc_text};
use crate::heading::TocEntry;

fn inline_plain(text: &RichText) -> String {
    let mut out = String::new();
    for run in &text.runs {
        let slice = text.text.get(run.range.clone()).unwrap_or("");
        let prev = text
            .text
            .get(..run.range.start.min(text.text.len()))
            .and_then(|prefix| prefix.chars().next_back());
        match &run.marks.inline {
            Some(InlineObject::Math(tex)) => out.push_str(tex),
            Some(InlineObject::Image { alt, .. }) | Some(InlineObject::ImageRef { alt, .. }) => {
                out.push_str(alt)
            }
            Some(InlineObject::FootnoteRef { identifier, .. }) => {
                out.push_str("[^");
                out.push_str(identifier);
                out.push(']');
            }
            Some(InlineObject::RawHtml { raw }) => out.push_str(raw),
            Some(InlineObject::Break { hard }) => {
                if *hard {
                    out.push('\n');
                } else {
                    out.push(' ');
                }
            }
            None => dialect_plain(slice, prev, &mut out),
        }
    }
    out
}

/// HTML 块是否只含注释与空白（去掉所有 `<!-- … -->` 注释后无可见内容）。
/// 审计 45·18：`<!-- c --><div>visible</div>` 有可见内容，不能整块跳过。
fn comment_only_html(raw: &str) -> bool {
    let mut rest = raw;
    loop {
        let trimmed = rest.trim_start();
        if let Some(after_open) = trimmed.strip_prefix("<!--") {
            let Some(end) = after_open.find("-->") else {
                return false;
            };
            rest = &after_open[end + 3..];
        } else {
            rest = trimmed;
            break;
        }
    }
    rest.trim().is_empty()
}

fn plain_blocks(blocks: &[Block], entries: &[TocEntry], out: &mut Vec<String>) {
    for block in blocks {
        let rendered = plain_block(block, entries);
        if !rendered.is_empty() {
            out.push(rendered);
        }
    }
}

fn plain_block(block: &Block, entries: &[TocEntry]) -> String {
    match &block.kind {
        BlockKind::Paragraph if is_toc_text(&block.text) => toc_plain(entries),
        BlockKind::Paragraph | BlockKind::Heading { .. } => inline_plain(&block.text),
        BlockKind::CodeBlock { .. } => block.text.text.clone(),
        BlockKind::Blockquote { callout } => {
            let mut parts = Vec::new();
            if let Some(title) = callout
                .as_ref()
                .and_then(|head| crate::document::parse_head(&head.raw))
                .and_then(|(_, _, title)| title)
            {
                parts.push(title);
            }
            plain_blocks(&block.children, entries, &mut parts);
            parts.join("\n\n")
        }
        BlockKind::List { ordered, start } => {
            let mut lines = Vec::new();
            let mut number = start.unwrap_or(1);
            for item in &block.children {
                let marker = if *ordered {
                    let current = number;
                    number = number.saturating_add(1);
                    format!("{current}. ")
                } else {
                    "- ".to_owned()
                };
                let checkbox = match &item.kind {
                    BlockKind::ListItem {
                        checked: Some(true),
                    } => "[x] ",
                    BlockKind::ListItem {
                        checked: Some(false),
                    } => "[ ] ",
                    _ => "",
                };
                let mut parts = Vec::new();
                plain_blocks(&item.children, entries, &mut parts);
                let body = parts.join("\n");
                lines.push(format!("{marker}{checkbox}{}", body.replace('\n', "\n  ")));
            }
            lines.join("\n")
        }
        BlockKind::ListItem { .. } => {
            let mut parts = Vec::new();
            plain_blocks(&block.children, entries, &mut parts);
            parts.join("\n\n")
        }
        BlockKind::Table { header, rows, .. } => {
            let mut lines = Vec::new();
            if !header.is_empty() {
                let cells: Vec<String> = header.iter().map(inline_plain).collect();
                lines.push(cells.join("\t"));
            }
            for row in rows {
                let cells: Vec<String> = row.iter().map(inline_plain).collect();
                lines.push(cells.join("\t"));
            }
            lines.join("\n")
        }
        BlockKind::MathBlock { tex } => tex.clone(),
        BlockKind::Image { source } => inline_plain(&import_inline(source)),
        // 纯注释 HTML 块（Q-241·D3）：渲染层零高不可见，派生文本出口同样跳过；
        // 注释后仍有可见内容（如 `<!-- c --><div>x</div>`）不得跳过（审计 45·18）。
        BlockKind::HtmlBlock { raw } if comment_only_html(raw) => String::new(),
        BlockKind::Definition { .. } => String::new(),
        BlockKind::HtmlBlock { raw } | BlockKind::Frontmatter { raw } | BlockKind::Raw { raw } => {
            raw.clone()
        }
        BlockKind::ThematicBreak => "---".to_owned(),
        BlockKind::FootnoteDefinition { identifier, .. } => {
            let mut parts = Vec::new();
            plain_blocks(&block.children, entries, &mut parts);
            format!("[^{identifier}]: {}", parts.join("\n\n"))
        }
    }
}

/// 把富文档导出为可读纯文本（保留块结构与行内文字，去掉 Markdown 样式标记）。
pub fn export_plain_text(doc: &RichDoc) -> Result<String, ExportError> {
    let mut parts = Vec::new();
    let entries = doc_toc_entries(doc);
    plain_blocks(&doc.blocks, &entries, &mut parts);
    Ok(parts.join("\n\n"))
}

pub(super) fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

fn html_link_open(target: &LinkTarget) -> String {
    match target {
        LinkTarget::Inline { url, title } => match title {
            Some(title) if !title.is_empty() => {
                format!(
                    "<a href=\"{}\" title=\"{}\">",
                    escape_html(url),
                    escape_html(title)
                )
            }
            _ => format!("<a href=\"{}\">", escape_html(url)),
        },
        LinkTarget::Ref { identifier, .. } => {
            format!("<a href=\"#ref-{}\">", escape_html(identifier))
        }
    }
}

fn wrap_inline_marks(inner: &str, marks: &Marks) -> String {
    let mut out = inner.to_owned();
    if marks.code {
        out = format!("<code>{out}</code>");
    }
    if marks.highlight {
        out = format!("<mark>{out}</mark>");
    }
    if marks.delete {
        out = format!("<del>{out}</del>");
    }
    if marks.sub {
        out = format!("<sub>{out}</sub>");
    }
    if marks.sup {
        out = format!("<sup>{out}</sup>");
    }
    if marks.italic {
        out = format!("<em>{out}</em>");
    }
    if marks.bold {
        out = format!("<strong>{out}</strong>");
    }
    if let Some(target) = &marks.link {
        out = format!("{}{out}</a>", html_link_open(target));
    }
    out
}

fn inline_html(text: &RichText) -> String {
    let mut out = String::new();
    for run in &text.runs {
        let slice = text.text.get(run.range.clone()).unwrap_or("");
        let prev = text
            .text
            .get(..run.range.start.min(text.text.len()))
            .and_then(|prefix| prefix.chars().next_back());
        match &run.marks.inline {
            Some(InlineObject::Math(tex)) => {
                let inner = format!("<span class=\"math\">{}</span>", escape_html(tex));
                out.push_str(&wrap_inline_marks(&inner, &run.marks));
            }
            Some(InlineObject::Image { url, alt, title }) => {
                let title_attr = title
                    .as_deref()
                    .filter(|value| !value.is_empty())
                    .map(|value| format!(" title=\"{}\"", escape_html(value)))
                    .unwrap_or_default();
                let tag = format!(
                    "<img src=\"{}\" alt=\"{}\"{title_attr}>",
                    escape_html(url),
                    escape_html(alt)
                );
                out.push_str(&wrap_inline_marks(&tag, &run.marks));
            }
            Some(InlineObject::ImageRef {
                identifier, alt, ..
            }) => {
                let tag = format!(
                    "<img src=\"#ref-{}\" alt=\"{}\">",
                    escape_html(identifier),
                    escape_html(alt)
                );
                out.push_str(&wrap_inline_marks(&tag, &run.marks));
            }
            Some(InlineObject::FootnoteRef { identifier, .. }) => {
                out.push_str(&format!(
                    "<sup><a href=\"#fn-{}\">{}</a></sup>",
                    escape_html(identifier),
                    escape_html(identifier)
                ));
            }
            Some(InlineObject::RawHtml { raw }) => out.push_str(raw),
            Some(InlineObject::Break { hard }) => {
                if *hard {
                    out.push_str("<br>");
                } else {
                    out.push('\n');
                }
            }
            None => {
                let inner = dialect_html(slice, prev);
                out.push_str(&wrap_inline_marks(&inner, &run.marks));
            }
        }
    }
    out
}

fn html_blocks(blocks: &[Block], entries: &[TocEntry], out: &mut Vec<String>) {
    for block in blocks {
        let rendered = html_block(block, entries);
        if !rendered.is_empty() {
            out.push(rendered);
        }
    }
}

fn html_block(block: &Block, entries: &[TocEntry]) -> String {
    match &block.kind {
        BlockKind::Paragraph if is_toc_text(&block.text) => toc_html(entries),
        BlockKind::Paragraph => format!("<p>{}</p>", inline_html(&block.text)),
        BlockKind::Heading { level } => {
            let level = (*level).clamp(1, 6);
            format!("<h{level}>{}</h{level}>", inline_html(&block.text))
        }
        BlockKind::CodeBlock { lang } => {
            let class = lang
                .as_deref()
                .filter(|value| !value.trim().is_empty())
                .map(|value| format!(" class=\"language-{}\"", escape_html(value.trim())))
                .unwrap_or_default();
            format!(
                "<pre><code{class}>{}</code></pre>",
                escape_html(&block.text.text)
            )
        }
        BlockKind::Blockquote { callout } => {
            let parsed = callout
                .as_ref()
                .and_then(|head| crate::document::parse_head(&head.raw));
            let kind_attr = parsed
                .as_ref()
                .map(|(kind, _, _)| format!(" data-callout=\"{}\"", escape_html(kind.as_str())))
                .unwrap_or_default();
            let mut children = Vec::new();
            if let Some(title) = parsed.and_then(|(_, _, title)| title) {
                children.push(format!(
                    "<p class=\"callout-title\">{}</p>",
                    escape_html(&title)
                ));
            }
            html_blocks(&block.children, entries, &mut children);
            format!(
                "<blockquote{kind_attr}>{}</blockquote>",
                children.join("\n")
            )
        }
        BlockKind::List { ordered, start } => {
            let (tag, open) = if *ordered {
                ("ol", format!("<ol start=\"{}\">", start.unwrap_or(1)))
            } else {
                ("ul", "<ul>".to_owned())
            };
            let mut items = Vec::new();
            for item in &block.children {
                let mut parts = Vec::new();
                html_blocks(&item.children, entries, &mut parts);
                let checkbox = match &item.kind {
                    BlockKind::ListItem {
                        checked: Some(checked),
                    } => format!(
                        "<input type=\"checkbox\" disabled{}> ",
                        if *checked { " checked" } else { "" }
                    ),
                    _ => String::new(),
                };
                items.push(format!("<li>{checkbox}{}</li>", parts.join("\n")));
            }
            format!("{open}{}</{tag}>", items.join("\n"))
        }
        BlockKind::ListItem { .. } => {
            let mut parts = Vec::new();
            html_blocks(&block.children, entries, &mut parts);
            parts.join("\n")
        }
        BlockKind::Table {
            align,
            header,
            rows,
        } => {
            let mut out = String::from("<table>");
            if !header.is_empty() {
                out.push_str("<thead><tr>");
                for (index, cell) in header.iter().enumerate() {
                    let style = align
                        .get(index)
                        .and_then(|value| match value {
                            Align::Left => Some(" style=\"text-align: left\""),
                            Align::Right => Some(" style=\"text-align: right\""),
                            Align::Center => Some(" style=\"text-align: center\""),
                            Align::None => None,
                        })
                        .unwrap_or("");
                    out.push_str(&format!("<th{style}>{}</th>", inline_html(cell)));
                }
                out.push_str("</tr></thead>");
            }
            if !rows.is_empty() {
                out.push_str("<tbody>");
                for row in rows {
                    out.push_str("<tr>");
                    for (index, cell) in row.iter().enumerate() {
                        let style = align
                            .get(index)
                            .and_then(|value| match value {
                                Align::Left => Some(" style=\"text-align: left\""),
                                Align::Right => Some(" style=\"text-align: right\""),
                                Align::Center => Some(" style=\"text-align: center\""),
                                Align::None => None,
                            })
                            .unwrap_or("");
                        out.push_str(&format!("<td{style}>{}</td>", inline_html(cell)));
                    }
                    out.push_str("</tr>");
                }
                out.push_str("</tbody>");
            }
            out.push_str("</table>");
            out
        }
        BlockKind::MathBlock { tex } => {
            format!("<div class=\"math\">{}</div>", escape_html(tex))
        }
        BlockKind::Image { source } => {
            format!("<p>{}</p>", inline_html(&import_inline(source)))
        }
        // 纯注释 HTML 块（Q-241·D3）：渲染层零高不可见，HTML 出口同样跳过（源码保留）；
        // 只有去掉注释后无可见内容时才跳过（审计 45·18）。
        BlockKind::HtmlBlock { raw } => {
            if comment_only_html(raw) {
                String::new()
            } else {
                raw.clone()
            }
        }
        BlockKind::Frontmatter { raw } => {
            format!("<pre class=\"frontmatter\">{}</pre>", escape_html(raw))
        }
        // 链接引用定义只服务解析（Q-241·D2，GitHub 口径）：正文引用处展开、定义行不渲染。
        BlockKind::Definition { .. } => String::new(),
        BlockKind::Raw { raw } => format!("<pre class=\"raw\">{}</pre>", escape_html(raw)),
        BlockKind::ThematicBreak => "<hr>".to_owned(),
        BlockKind::FootnoteDefinition { identifier, .. } => {
            let mut parts = Vec::new();
            html_blocks(&block.children, entries, &mut parts);
            format!(
                "<div class=\"footnote\" id=\"fn-{}\">{}</div>",
                escape_html(identifier),
                parts.join("\n")
            )
        }
    }
}

/// 把富文档导出为语义化 HTML 片段（不含 `<html>`/`<head>`/样式主题；块间换行分隔）。
pub fn export_html(doc: &RichDoc) -> Result<String, ExportError> {
    let mut parts = Vec::new();
    let entries = doc_toc_entries(doc);
    html_blocks(&doc.blocks, &entries, &mut parts);
    Ok(parts.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::import::import;

    #[test]
    fn plain_text_strips_markup_and_keeps_block_structure() {
        let doc = import(
            "# 标题\n\n正文 **粗体** 与 [链接](https://example.com) 和 `code`。\n\n- 甲\n- 乙\n\n| A | B |\n|---|---|\n| 1 | 2 |\n",
        )
        .expect("import");
        let text = export_plain_text(&doc).expect("plain export");
        assert_eq!(
            text,
            "标题\n\n正文 粗体 与 链接 和 code。\n\n- 甲\n- 乙\n\nA\tB\n1\t2"
        );
    }

    #[test]
    fn html_export_emits_semantic_fragment_with_escaping() {
        let doc = import(
            "# 标题\n\n**粗体** [链接](https://example.com \"T\") `a<b>`\n\n- 甲\n\n| A | B |\n|---|---|\n| 1 | 2 |\n",
        )
        .expect("import");
        let html = export_html(&doc).expect("html export");
        assert!(html.contains("<h1>标题</h1>"), "{html}");
        assert!(html.contains("<strong>粗体</strong>"), "{html}");
        assert!(
            html.contains("<a href=\"https://example.com\" title=\"T\">链接</a>"),
            "{html}"
        );
        assert!(html.contains("<code>a&lt;b&gt;</code>"), "{html}");
        assert!(html.contains("<ul><li><p>甲</p></li></ul>"), "{html}");
        assert!(
            html.contains("<table><thead><tr><th>A</th><th>B</th></tr></thead><tbody><tr><td>1</td><td>2</td></tr></tbody></table>"),
            "{html}"
        );
    }

    /// 审计 39 未编号项：代码块转义与引用 / 任务列表分支此前零断言（421 行
    /// 后端只有 2 个单测）。
    #[test]
    fn exports_cover_code_block_quote_and_task_list() {
        let doc = import("```html\n<div> & </div>\n```\n\n> 引用一句\n\n- [ ] 未办\n- [x] 已办\n")
            .expect("import");
        let html = export_html(&doc).expect("html export");
        assert!(
            html.contains("&lt;div&gt; &amp; &lt;/div&gt;"),
            "code block content must be escaped: {html}"
        );
        assert!(html.contains("<blockquote>"), "quote renders: {html}");
        assert!(html.contains("未办") && html.contains("已办"), "{html}");

        let plain = export_plain_text(&doc).expect("plain export");
        assert!(
            plain.contains("<div> & </div>"),
            "plain text keeps code verbatim: {plain}"
        );
        assert!(plain.contains("引用一句"), "{plain}");
        assert!(plain.contains("未办") && plain.contains("已办"), "{plain}");
    }

    #[test]
    fn comment_prefixed_html_keeps_visible_content_and_callout_title_exports() {
        // 审计 45·18：注释后的可见 HTML 内容不得整块跳过；callout 标题写入导出。
        let doc =
            import("<!-- c --><div>visible</div>\n\n> [!NOTE] 标题\n> 正文\n").expect("import");
        let plain = export_plain_text(&doc).expect("plain export");
        assert!(
            plain.contains("visible"),
            "visible HTML content must not vanish: {plain}"
        );
        assert!(
            plain.contains("标题"),
            "callout title in plain export: {plain}"
        );
        assert!(plain.contains("正文"), "{plain}");
        let html = export_html(&doc).expect("html export");
        assert!(html.contains("visible"), "{html}");
        assert!(html.contains("标题"), "{html}");
        assert!(html.contains("data-callout=\"NOTE\""), "{html}");
        assert!(
            html.contains("callout-title"),
            "callout title has its own element: {html}"
        );

        // 纯注释块仍然跳过（Q-241·D3 口径不回退）。
        let comment = import("<!-- only comment -->\n\n正文\n").expect("import");
        let plain = export_plain_text(&comment).expect("plain export");
        assert!(!plain.contains("only comment"), "{plain}");
        let html = export_html(&comment).expect("html export");
        assert!(!html.contains("only comment"), "{html}");
    }
}
