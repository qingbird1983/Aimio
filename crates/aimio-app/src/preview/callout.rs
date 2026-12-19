//! GitHub Callout（Phase-6 W4）：`> [!NOTE]` / TIP / IMPORTANT / WARNING / CAUTION。
//!
//! 支持自定义标题（`[!TYPE] 标题`）与内部 Markdown 子块；内部子块按当前文档的 ReadingStyle
//! 递归渲染。内容不可信：只识别首行标记，其余交给既有 Markdown 解析器。

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::rc::Rc;

use aimio_i18n::t;
use aimio_md::{Document, Node, NodeKind};
use cpui::{FontWeight, IconName, Ui};

use crate::preview::code::CodeCtx;
use crate::preview::document_theme::{CalloutKind, ReadingStyle, callout_tone};
use crate::preview::md_view::{LinkClick, render_block};

/// Callout 正文解析缓存上限（超出整表清空；可见 callout 数量远小于此）。
const CALLOUT_CACHE_LIMIT: usize = 64;

/// 按正文内容缓存解析结果：callout 每帧渲染不再重复解析同一段 Markdown。
#[derive(Default)]
pub(crate) struct CalloutCache {
    entries: HashMap<u64, Option<Rc<Document>>>,
}

impl CalloutCache {
    fn parse(&mut self, body: &str) -> Option<Rc<Document>> {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        body.hash(&mut hasher);
        let key = hasher.finish();
        if let Some(cached) = self.entries.get(&key) {
            return cached.clone();
        }
        let parsed = Document::parse(body).ok().map(Rc::new);
        if self.entries.len() >= CALLOUT_CACHE_LIMIT {
            self.entries.clear();
        }
        self.entries.insert(key, parsed.clone());
        parsed
    }
}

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

/// 解析已去引用前缀的 callout 头行：`[!TYPE] 可选标题`。
pub(crate) fn parse_callout_head(line: &str) -> Option<(CalloutKind, Option<String>)> {
    let rest = line.trim_start().strip_prefix("[!")?;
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
    Some((kind, title))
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
    let (kind, title) = parse_callout_head(first)?;
    let body_lines: Vec<&str> = lines.collect();
    let start = body_lines
        .iter()
        .position(|line| !line.trim().is_empty())
        .unwrap_or(body_lines.len());
    let end = body_lines
        .iter()
        .rposition(|line| !line.trim().is_empty())
        .map_or(start, |last| last + 1);
    Some(ParsedCallout {
        kind,
        title,
        body: body_lines[start..end].join("\n"),
    })
}

pub(crate) fn default_title(kind: CalloutKind) -> &'static str {
    match kind {
        CalloutKind::Note => t!("preview-callout-note"),
        CalloutKind::Tip => t!("preview-callout-tip"),
        CalloutKind::Important => t!("preview-callout-important"),
        CalloutKind::Warning => t!("preview-callout-warning"),
        CalloutKind::Caution => t!("preview-callout-caution"),
    }
}

pub(crate) fn icon(kind: CalloutKind) -> IconName {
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
    // 内部子块：解析结果按正文内容缓存，避免每帧重复完整 Markdown 解析。
    let body_doc = if parsed.body.trim().is_empty() {
        None
    } else {
        code.session.callouts.parse(&parsed.body)
    };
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
                        crate::ui::icons::icon(ui, icon(parsed.kind), 18. * z, tone.ink);
                    });
                ui.column().w_fill().gap(8. * z).children(|ui| {
                    ui.text(title)
                        .text_size(body_spec.size)
                        .line_height(body_spec.line_height)
                        .font_weight(FontWeight(colors.typo.bold_weight))
                        .text_color(tone.ink);
                    if let Some(body_doc) = body_doc.as_ref() {
                        let mut body_style = *colors;
                        if body_style.content_width > 0.0 {
                            // 卡片左右内边距 16z×2 + 图标列 24z + 行间距 8z。
                            body_style.content_width =
                                (body_style.content_width - 64. * z).max(1.0);
                        }
                        for block in body_doc.blocks() {
                            render_block(
                                ui,
                                base,
                                body_doc,
                                block,
                                &body_style,
                                depth + 1,
                                links,
                                code,
                            );
                        }
                    }
                });
            });
        });
    true
}
