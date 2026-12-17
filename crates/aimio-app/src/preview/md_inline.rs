//! Markdown 行内渲染:AST 行内节点 → cpui `rich_text` 的 runs。
//!
//! 样式沿原版 document_theme 的行内映射:Strong 加粗、Emphasis 斜体、Delete 删除线、
//! InlineCode mono 胶囊、Link 可点击(打开浏览器)、Image 显示为 `![alt](url)` 占位
//! (独立成块时由 `md_view` 加载图片)。嵌套样式累加(粗体里再套斜体两者都生效)。

use std::path::{Path, PathBuf};

use aimio_md::{Document, Node, NodeKind};
use cpui::RichTextUi;

use crate::preview::document_theme::ReadingStyle;
use crate::preview::footnote::{FOOTNOTE_DEF_PREFIX, FootnoteIndex};
use crate::preview::html::HtmlCache;

/// 错误/无障碍文案里引用的源样本截断：只保留开头 200 字符（审计 16 备忘，
/// 消除大源码每帧整段拷贝进 aria label）。
pub(crate) fn quoted_head(source: &str) -> std::borrow::Cow<'_, str> {
    if source.chars().count() <= 200 {
        std::borrow::Cow::Borrowed(source)
    } else {
        std::borrow::Cow::Owned(format!("{}…", source.chars().take(200).collect::<String>()))
    }
}

/// 累积的行内样式(嵌套叠加;run 一次性给出全部)。
#[derive(Clone, Copy, Default)]
struct Inline {
    bold: bool,
    italic: bool,
    strike: bool,
    /// `==高亮==` 底色。
    highlight: bool,
    /// 显式字重(标题 500;正文不设)。
    weight: Option<u16>,
    /// 行内 HTML：`<kbd>` 键帽 / `<sub>` 下标 / `<sup>` 上标。
    kbd: bool,
    sub: bool,
    sup: bool,
}

/// 行内 HTML 开闭标签状态（跨兄弟节点：`<kbd>`、文本、`</kbd>` 分开成多个节点）。
#[derive(Default)]
struct HtmlState {
    kbd: usize,
    sub: usize,
    sup: usize,
}

impl HtmlState {
    /// 整段只由 `kbd`/`sub`/`sup` 开闭标签组成时消费之并返回 true；含其他内容返回 false 走原处理。
    fn apply(&mut self, value: &str) -> bool {
        let mut rest = value.trim();
        if rest.is_empty() {
            return true;
        }
        let mut handled = false;
        while !rest.is_empty() {
            if !rest.starts_with('<') {
                return false;
            }
            let Some(end) = rest.find('>') else {
                return false;
            };
            let tag = rest[1..end].trim();
            let (closing, body) = match tag.strip_prefix('/') {
                Some(rest) => (true, rest.trim()),
                None => (false, tag),
            };
            let name_end = body
                .find(|c: char| c.is_whitespace() || c == '/')
                .unwrap_or(body.len());
            let name = body[..name_end].to_ascii_lowercase();
            let self_closing = body.trim_end().ends_with('/');
            let counter = match name.as_str() {
                "kbd" => Some(&mut self.kbd),
                "sub" => Some(&mut self.sub),
                "sup" => Some(&mut self.sup),
                _ => None,
            };
            let Some(counter) = counter else {
                return false;
            };
            if closing {
                *counter = counter.saturating_sub(1);
            } else if !self_closing {
                *counter += 1;
            }
            handled = true;
            rest = rest[end + 1..].trim_start();
        }
        handled
    }
}

/// 渲染任意一组行内子节点（HTML/图片混排段落分段与脚注定义用），默认样式。
pub(crate) fn render_children(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    children: &[Node],
    colors: &ReadingStyle,
    footnotes: &FootnoteIndex,
    html_cache: &mut HtmlCache,
) {
    render_children_runs(
        t,
        doc,
        children,
        colors,
        Inline::default(),
        footnotes,
        html_cache,
    );
}

/// 渲染表格单元格（W5）：行内富文本；表头整格用表头字重（ArcMD 500）。
pub(crate) fn render_cell_runs(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    header: bool,
    footnotes: &FootnoteIndex,
    html_cache: &mut HtmlCache,
) {
    render_children_runs(
        t,
        doc,
        node.children(),
        colors,
        Inline {
            weight: header.then_some(colors.typo.table_header_weight),
            ..Inline::default()
        },
        footnotes,
        html_cache,
    );
}

/// 渲染一个块节点的全部行内子节点(链接键 = url 字符串);整段可套显式字重(标题)。
pub(crate) fn render_runs_weighted(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    weight: Option<u16>,
    footnotes: &FootnoteIndex,
    html_cache: &mut HtmlCache,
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
        footnotes,
        html_cache,
    );
}

fn render_children_runs(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    children: &[Node],
    colors: &ReadingStyle,
    style: Inline,
    footnotes: &FootnoteIndex,
    html_cache: &mut HtmlCache,
) {
    let mut html = HtmlState::default();
    for child in children {
        if let NodeKind::Html { value } = child.kind()
            && html.apply(value)
        {
            continue;
        }
        let mut styled = style;
        styled.kbd |= html.kbd > 0;
        styled.sub |= html.sub > 0;
        styled.sup |= html.sup > 0;
        render_one_run(t, doc, child, colors, styled, footnotes, html_cache);
    }
}

fn render_one_run(
    t: &mut RichTextUi<'_, '_, String>,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    style: Inline,
    footnotes: &FootnoteIndex,
    html_cache: &mut HtmlCache,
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
                footnotes,
                html_cache,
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
                footnotes,
                html_cache,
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
                footnotes,
                html_cache,
            );
        }
        NodeKind::Highlight => {
            render_children_runs(
                t,
                doc,
                node.children(),
                colors,
                Inline {
                    highlight: true,
                    ..style
                },
                footnotes,
                html_cache,
            );
        }
        NodeKind::InlineCode { value } => {
            let run = t.code(value.clone());
            // 行内代码保留自身底色，不被 `==高亮==` 底色覆盖（ArcMD 0.875em / 圆角 4 / pad 4）。
            let run = apply_emphasis(
                run,
                colors,
                Inline {
                    highlight: false,
                    ..style
                },
            );
            let z = colors.typo.body.size / 16.;
            run.font_scale(colors.typo.inline_code_ratio)
                .bg(colors.inline_fill)
                .bg_radius(4.0 * z)
                .pad_x(4.0 * z)
                .text_color(colors.inline_text);
        }
        NodeKind::InlineMath { value } => {
            // KaTeX 自绘排版随渲染升级阶段;基础版原样呈现。
            let run = t.code(value.clone());
            apply_style(run, colors, style, false);
        }
        NodeKind::Html { value } => {
            // 行内 HTML 走同一份 HtmlCache：此前每帧全量重解析（审计 16·9）。
            crate::preview::html::inline_runs(t, value, colors, html_cache);
        }
        NodeKind::Link { url, .. } => {
            // 链接文本 = 子节点的去标记拼接(嵌套强调照常渲染,外面套 link run)。
            let label = plain_text(node);
            let run = t.link(label, url.clone());
            apply_style(run, colors, style, true);
        }
        NodeKind::LinkReference { identifier, .. } => {
            if let Some(definition) = doc.link_definition(identifier) {
                let label = plain_text(node);
                let run = t.link(label, definition.url.clone());
                apply_style(run, colors, style, true);
            } else {
                let run = t.text(doc.slice(node));
                apply_style(run, colors, style, false);
            }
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
        NodeKind::ImageReference {
            identifier, alt, ..
        } => {
            if let Some(definition) = doc.link_definition(identifier) {
                let label = if alt.is_empty() {
                    format!("🖼 {}", definition.url)
                } else {
                    format!("🖼 {alt}")
                };
                let run = t.link(label, definition.url.clone());
                apply_style(run, colors, style, true);
            } else {
                let run = t.text(doc.slice(node));
                apply_style(run, colors, style, false);
            }
        }
        NodeKind::Break => {
            t.text("\n");
        }
        NodeKind::FootnoteReference { identifier, .. } => {
            if let Some(number) = footnotes.number(identifier) {
                // 普通数字 + 0.72em 上标偏移（Unicode 上标字符字形过小、几乎不可见）。
                let run = t.link(number.to_string(), format!("{FOOTNOTE_DEF_PREFIX}{number}"));
                let run = apply_emphasis(run, colors, style);
                let _ = run
                    .text_color(colors.link)
                    .font_scale(0.72)
                    .baseline_shift(-0.35);
            } else {
                let run = t.text(doc.slice(node));
                apply_style(run, colors, style, false);
            }
        }
        // 其他行内节点(解析库产出未建模)按原文切片呈现。
        _ => {
            if !node.children().is_empty() {
                render_children_runs(
                    t,
                    doc,
                    node.children(),
                    colors,
                    style,
                    footnotes,
                    html_cache,
                );
            } else {
                let run = t.text(doc.slice(node));
                apply_style(run, colors, style, false);
            }
        }
    }
}

/// 图片节点 → (url, alt)：`Image` 直接取，`ImageReference` 查定义（无定义返回 `None`）。
pub(crate) fn image_source(doc: &Document, node: &Node) -> Option<(String, String)> {
    match node.kind() {
        NodeKind::Image { alt, url, .. } => Some((url.clone(), alt.clone())),
        NodeKind::ImageReference {
            identifier, alt, ..
        } => doc
            .link_definition(identifier)
            .map(|definition| (definition.url.clone(), alt.clone())),
        _ => None,
    }
}

/// 按累积样式给 run 上色;`link` 表示用文档链接色（ArcMD Accent）。
fn apply_style(run: cpui::TextRun<'_>, colors: &ReadingStyle, style: Inline, link: bool) {
    let run = apply_emphasis(run, colors, style);
    if style.kbd {
        run.text_color(colors.inline_text);
    } else if link {
        run.text_color(colors.link);
    } else {
        run.text_color(colors.text);
    }
}

/// 字重 / 斜体 / 删除线 / 高亮底色（不含文字色）。
fn apply_emphasis<'r>(
    run: cpui::TextRun<'r>,
    colors: &ReadingStyle,
    style: Inline,
) -> cpui::TextRun<'r> {
    let weight = if style.bold {
        Some(colors.typo.bold_weight.max(style.weight.unwrap_or(0)))
    } else {
        style.weight
    };
    let weight = if style.kbd {
        Some(weight.map_or(500, |weight| weight.max(500)))
    } else {
        weight
    };
    let run = match weight {
        Some(weight) => run.font_weight(cpui::FontWeight(weight)),
        None => run,
    };
    let run = if style.strike || colors.strike {
        run.line_through()
    } else {
        run
    };
    let run = if style.italic { run.italic() } else { run };
    let z = colors.typo.body.size / 16.;
    let run = if style.highlight {
        run.bg(colors.highlight_bg).bg_radius(2.0 * z)
    } else {
        run
    };
    // ArcMD 键帽（W4）：0.84em / 面 Popover（取 header fill）/ 1px CodeBorder / 圆角 4.5 / 左右 3.5。
    let run = if style.kbd {
        run.font_scale(0.84)
            .bg(colors.code_header_fill)
            .bg_radius(4.5 * z)
            .pad_x(3.5 * z)
            .border(colors.code_border, 1.0)
    } else {
        run
    };
    // 上下标：0.72em；sub 基线下移 0.18em，sup 上移 0.35em（cpui run 级基线偏移）。
    if style.sub {
        run.font_scale(0.72).baseline_shift(0.18)
    } else if style.sup {
        run.font_scale(0.72).baseline_shift(-0.35)
    } else {
        run
    }
}

/// 节点的去标记纯文本(链接标签、摘要用;递归叶子拼接)。
pub(crate) fn plain_text(node: &Node) -> String {
    match node.kind() {
        NodeKind::Text { value } => value.clone(),
        NodeKind::InlineCode { value } => value.clone(),
        NodeKind::Image { alt, .. } | NodeKind::ImageReference { alt, .. } => alt.clone(),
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
