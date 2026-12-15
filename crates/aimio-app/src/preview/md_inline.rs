//! Markdown 行内渲染:AST 行内节点 → cpui `rich_text` 的 runs。
//!
//! 样式沿原版 document_theme 的行内映射:Strong 加粗、Emphasis 斜体、Delete 删除线、
//! InlineCode mono 胶囊、Link 可点击(打开浏览器)、Image 显示为 `![alt](url)` 占位
//! (独立成块时由 `md_view` 加载图片)。嵌套样式累加(粗体里再套斜体两者都生效)。

use std::path::{Path, PathBuf};

use aimio_md::{Document, Node, NodeKind};
use cpui::RichTextUi;

use crate::preview::document_theme::DocumentColors;

/// 累积的行内样式(嵌套叠加;run 一次性给出全部)。
#[derive(Clone, Copy, Default)]
struct Inline {
    bold: bool,
    italic: bool,
    strike: bool,
    /// 显式字重(标题 500;正文不设)。
    weight: Option<u16>,
}

/// 渲染任意一组行内子节点（HTML/图片混排段落分段用），默认样式。
pub(crate) fn render_children(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    children: &[Node],
    colors: &DocumentColors,
) {
    render_children_runs(t, doc, children, colors, Inline::default());
}

/// 渲染一个块节点的全部行内子节点(链接键 = url 字符串);整段可套显式字重(标题)。
pub(crate) fn render_runs_weighted(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    weight: Option<u16>,
) {
    render_children_runs(
        t,
        doc,
        node.children(),
        colors,
        Inline {
            weight,
            ..Inline::default()
        },
    );
}

fn render_children_runs(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    children: &[Node],
    colors: &DocumentColors,
    style: Inline,
) {
    for child in children {
        render_one_run(t, doc, child, colors, style);
    }
}

fn render_one_run(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    style: Inline,
) {
    match node.kind() {
        NodeKind::Text { value } => {
            let run = t.text(value.clone());
            apply_style(run, colors, style, false);
        }
        NodeKind::Strong => {
            render_children_runs(
                t,
                doc,
                node.children(),
                colors,
                Inline {
                    bold: true,
                    ..style
                },
            );
        }
        NodeKind::Emphasis => {
            render_children_runs(
                t,
                doc,
                node.children(),
                colors,
                Inline {
                    italic: true,
                    ..style
                },
            );
        }
        NodeKind::Delete => {
            render_children_runs(
                t,
                doc,
                node.children(),
                colors,
                Inline {
                    strike: true,
                    ..style
                },
            );
        }
        NodeKind::InlineCode { value } => {
            t.code(value.clone());
        }
        NodeKind::InlineMath { value } => {
            // KaTeX 自绘排版随渲染升级阶段;基础版原样呈现。
            let run = t.code(value.clone());
            apply_style(run, colors, style, false);
        }
        NodeKind::Html { value } => {
            crate::preview::html::inline_runs(t, value, colors);
        }
        NodeKind::Link { url, .. } => {
            // 链接文本 = 子节点的去标记拼接(嵌套强调照常渲染,外面套 link run)。
            let label = plain_text(node);
            let run = t.link(label, url.clone());
            apply_style(run, colors, style, true);
        }
        NodeKind::Image { alt, url, .. } => {
            // 行内图片以链接形式呈现(点击可开);独立块级图片由 md_view 渲染位图。
            let label = if alt.is_empty() {
                url.clone()
            } else {
                format!("🖼 {alt}")
            };
            let run = t.link(label, url.clone());
            apply_style(run, colors, style, true);
        }
        NodeKind::Break => {
            t.text("\n");
        }
        NodeKind::LinkReference { .. } | NodeKind::ImageReference { .. } => {
            let run = t.text(doc.slice(node));
            apply_style(run, colors, style, false);
        }
        NodeKind::FootnoteReference { .. } => {
            let run = t.text(doc.slice(node));
            apply_style(run, colors, style, false);
        }
        // 其他行内节点(解析库产出未建模)按原文切片呈现。
        _ => {
            if !node.children().is_empty() {
                render_children_runs(t, doc, node.children(), colors, style);
            } else {
                let run = t.text(doc.slice(node));
                apply_style(run, colors, style, false);
            }
        }
    }
}

/// 按累积样式给 run 上色;`link` 表示已由 link run 自带色。
fn apply_style(run: cpui::TextRun<'_>, colors: &DocumentColors, style: Inline, link: bool) {
    let run = match style.weight {
        Some(weight) => run.font_weight(cpui::FontWeight(weight)),
        None => run,
    };
    let run = if style.bold { run.font_bold() } else { run };
    let run = if style.italic { run.italic() } else { run };
    let run = if style.strike {
        run.line_through()
    } else {
        run
    };
    if !link {
        run.text_color(colors.text);
    }
}

/// 节点的去标记纯文本(链接标签、摘要用;递归叶子拼接)。
pub(crate) fn plain_text(node: &Node) -> String {
    match node.kind() {
        NodeKind::Text { value } => value.clone(),
        NodeKind::InlineCode { value } => value.clone(),
        NodeKind::Image { alt, .. } => alt.clone(),
        NodeKind::Break => " ".to_owned(),
        _ => node.children().iter().map(plain_text).collect(),
    }
}

/// 相对路径 → 文档目录下的绝对路径(本地图片解析;已是绝对路径则原样)。
pub(crate) fn resolve_image(base: &Path, url: &str) -> Option<PathBuf> {
    let url = url.trim();
    if url.is_empty() || url.starts_with("http://") || url.starts_with("https://") {
        return None;
    }
    let path = PathBuf::from(url);
    if path.is_absolute() {
        Some(path)
    } else {
        Some(base.join(path))
    }
}
