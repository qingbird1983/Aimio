//! GitHub Callout（Phase-6 W4）：`> [!NOTE]` / TIP / IMPORTANT / WARNING / CAUTION。
//!
//! 支持自定义标题（`[!TYPE] 标题`）与内部 Markdown 子块；内部子块按当前文档的 ReadingStyle
//! 递归渲染。内容不可信：只识别首行标记，其余交给既有 Markdown 解析器。

use std::path::Path;

use aimio_i18n::t;
use aimio_md::{Document, Node, NodeKind};
use cpui::{FontWeight, IconName, Ui};

use crate::preview::code::CodeCtx;
use crate::preview::document_theme::{CalloutKind, ReadingStyle, callout_tone};
use crate::preview::md_view::{LinkClick, render_block};

struct ParsedCallout {
    kind: CalloutKind,
    title: Option<String>,
    body: String,
}

/// 去引用前缀：最多 3 个前导空格 + `>` + 可选一个空格。
fn strip_quote(line: &str) -> &str {
    let trimmed = line.trim_start_matches(' ');
    match trimmed.strip_prefix('>') {
        Some(rest) => rest.strip_prefix(' ').unwrap_or(rest),
        None => line,
    }
}

fn parse_callout(raw: &str) -> Option<ParsedCallout> {
    let mut lines = raw.lines().map(strip_quote).peekable();
    // 跳过引用开头的空行（如 `>` 折行）。
    let first = loop {
        match lines.next() {
            Some(line) if line.trim().is_empty() => continue,
            Some(line) => break line,
            None => return None,
        }
    };
    let first = first.trim_start();
    let rest = first.strip_prefix("[!")?;
    let (kind_raw, after) = rest.split_once(']')?;
    let kind = match kind_raw.trim().to_ascii_lowercase().as_str() {
        "note" => CalloutKind::Note,
        "tip" => CalloutKind::Tip,
        "important" => CalloutKind::Important,
        "warning" => CalloutKind::Warning,
        "caution" => CalloutKind::Caution,
        _ => return None,
    };
    let title = Some(after.trim())
        .filter(|title| !title.is_empty())
        .map(str::to_owned);
    let mut body_lines: Vec<&str> = lines.collect();
    while body_lines
        .first()
        .is_some_and(|line| line.trim().is_empty())
    {
        body_lines.remove(0);
    }
    while body_lines.last().is_some_and(|line| line.trim().is_empty()) {
        body_lines.pop();
    }
    Some(ParsedCallout {
        kind,
        title,
        body: body_lines.join("\n"),
    })
}

fn default_title(kind: CalloutKind) -> &'static str {
    match kind {
        CalloutKind::Note => t!("preview-callout-note"),
        CalloutKind::Tip => t!("preview-callout-tip"),
        CalloutKind::Important => t!("preview-callout-important"),
        CalloutKind::Warning => t!("preview-callout-warning"),
        CalloutKind::Caution => t!("preview-callout-caution"),
    }
}

fn icon(kind: CalloutKind) -> IconName {
    match kind {
        CalloutKind::Note => IconName::Info,
        CalloutKind::Tip => IconName::Lightbulb,
        CalloutKind::Important => IconName::Alert,
        CalloutKind::Warning => IconName::Warning,
        CalloutKind::Caution => IconName::Stop,
    }
}

/// 若 `node` 是 Callout 引用则渲染并返回 true；普通引用返回 false。
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_render(
    ui: &mut Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    depth: usize,
    links: &mut Option<LinkClick>,
    code: &mut CodeCtx<'_>,
) -> bool {
    if !matches!(node.kind(), NodeKind::Blockquote) {
        return false;
    }
    let raw = doc.slice(node);
    let Some(parsed) = parse_callout(raw) else {
        return false;
    };
    let tone = callout_tone(parsed.kind, colors.is_dark);
    let z = colors.typo.body.size / 16.0;
    let body_spec = colors.typo.body;
    let title = parsed
        .title
        .unwrap_or_else(|| default_title(parsed.kind).to_owned());
    // 内部子块：按 Markdown 重新解析（只含引用正文，体积小），复用现有块渲染。
    let body_doc = (!parsed.body.trim().is_empty())
        .then(|| Document::parse(&parsed.body).ok())
        .flatten();
    ui.column()
        .w_fill()
        .rounded(8. * z)
        .bg(tone.fill)
        .border(1., tone.border)
        .px(16. * z)
        .py(16. * z)
        .children(|ui| {
            ui.row().w_fill().items_start().gap(8. * z).children(|ui| {
                ui.column()
                    .w(24. * z)
                    .h(24. * z)
                    .items_center()
                    .justify_center()
                    .children(|ui| {
                        ui.icon(icon(parsed.kind))
                            .size(18. * z)
                            .text_color(tone.ink);
                    });
                ui.column().w_fill().gap(8. * z).children(|ui| {
                    ui.text(title)
                        .text_size(body_spec.size)
                        .line_height(body_spec.line_height)
                        .font_weight(FontWeight(600))
                        .text_color(tone.ink);
                    if let Some(body_doc) = body_doc.as_ref() {
                        for block in body_doc.blocks() {
                            render_block(ui, base, body_doc, block, colors, depth + 1, links, code);
                        }
                    }
                });
            });
        });
    true
}
