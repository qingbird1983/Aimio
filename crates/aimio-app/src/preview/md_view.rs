//! Markdown 块级渲染（分发器 + 通用块布局）。
//!
//! 顶层块经这里分发到独立环节（代码 / 公式 / Mermaid / HTML / 脚注 / 图片），
//! 本文件只保留段落、标题、列表、引用、表格、frontmatter 与块间距；排版数值统一取
//! [`crate::preview::document_theme::TYPOGRAPHY`]。行内节点交
//! [`crate::preview::md_inline::render_runs_weighted`]。

use std::path::Path;

use aimio_md::{Align as MdAlign, Document, Node, NodeKind};
use cpui::{IconName, TableColumn};

use crate::preview::document_theme::{DocumentColors, HeadingSpec, TYPOGRAPHY};
use crate::preview::md_inline::{plain_text, render_runs_weighted};
use crate::preview::md_window::BlockWindow;
use crate::preview::{code, footnote, html, math, md_image, mermaid};

/// 目录定位结果:标题块相对内容顶的 y(滚动跟随)与跳转目标位置。
pub(crate) struct OutlineMap {
    /// (顶层块索引, 相对内容顶的 y),只收标题块。
    pub(crate) tops: Vec<(usize, f32)>,
    /// 目标块已渲染时为其窗口 y;未渲染时为按高度表估计的内容 y。
    pub(crate) jump: Option<f32>,
    /// `jump` 是否是本帧实际渲染的目标块窗口 y(而非估计内容坐标)。
    pub(crate) jump_rendered: bool,
}

/// 相邻顶层块的上下间距：标题取规格表，其余块取 block_gap。
fn block_spacing(node: &Node, index: usize) -> (f32, f32) {
    match node.kind() {
        NodeKind::Heading { depth } => {
            let spec = TYPOGRAPHY.heading_at(*depth, index == 0);
            (spec.top, spec.bottom)
        }
        _ => (TYPOGRAPHY.block_gap, TYPOGRAPHY.block_gap),
    }
}

fn is_first_title(node: &Node, index: usize) -> bool {
    index == 0 && matches!(node.kind(), NodeKind::Heading { depth: 1 })
}

/// 渲染整篇(预览 / 仅译文视图共用):顶层块序列;`target` 为跳转目标块;窗口化只声明可见块。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_document(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    colors: &DocumentColors,
    target: Option<usize>,
    window: &mut BlockWindow,
    offset: f32,
    code: &mut code::CodeCtx<'_>,
) -> OutlineMap {
    let mut map = OutlineMap {
        tops: Vec::new(),
        jump: None,
        jump_rendered: false,
    };
    let plan = window.plan(doc, offset, ui.window_size().1);
    let stable = window.same_range(plan.start, plan.end);
    let blocks = doc.blocks();
    // 标题位置与跳转都用全量前缀和(含未渲染块的估计高度):目录不必等目标块进入窗口。
    map.tops = blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| matches!(block.kind(), NodeKind::Heading { .. }))
        .map(|(index, _)| (index, plan.tops[index]))
        .collect();
    map.jump = target.and_then(|index| plan.tops.get(index).copied());
    let mut rendered_jump = None;
    // 原文预览里的内部链接(「翻译此段」)不出现;点击普通链接照旧开浏览器。
    let mut links = None;
    ui.column().w_fill().children(|ui| {
        if plan.start > 0 {
            ui.column()
                .w_fill()
                .h(plan.tops[plan.start])
                .children(|_| {});
        }
        let mut previous_after = if plan.start == 0 {
            0.
        } else {
            block_spacing(&blocks[plan.start - 1], plan.start - 1).1
        };
        for (index, block) in blocks.iter().enumerate().take(plan.end).skip(plan.start) {
            let (before, after) = block_spacing(block, index);
            let gap = if index == 0 {
                0.
            } else {
                previous_after.max(before)
            };
            let title_h1 = is_first_title(block, index);
            let rect = ui
                .column()
                .w_fill()
                .pt(gap)
                .children_with_response(|ui| {
                    render_block_inner(ui, base, doc, block, colors, 0, &mut links, title_h1, code);
                })
                .1
                .rect();
            if std::env::var_os("AIMIO_DBG_JUMP").is_some() {
                eprintln!(
                    "MB idx={index} top={:.1} gap={gap:.1} rect_y={:.1} rect_h={:.1} target={:?} offset={offset:.1} start={} end={}",
                    plan.tops[index], rect.y, rect.h, target, plan.start, plan.end
                );
            }
            if stable {
                if target == Some(index) {
                    rendered_jump = Some(rect.y);
                }
                window.measure(index, rect.h);
            }
            previous_after = after;
        }
        if plan.end < blocks.len() {
            ui.column()
                .w_fill()
                .h((plan.total - plan.tops[plan.end]).max(0.))
                .children(|_| {});
        }
    });
    window.set_range(plan.start, plan.end);
    if let Some(y) = rendered_jump {
        map.jump = Some(y);
        map.jump_rendered = true;
    }
    map
}

/// 单段 Markdown(译文视图的一行)渲染:调用方给已解析的文档。
///
/// 返回被点击的「翻译此段」单元键(普通链接照旧开浏览器)。
pub(crate) fn render_markdown(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    colors: &DocumentColors,
    code: &mut code::CodeCtx<'_>,
) -> Option<String> {
    let mut links = None;
    // list 的行容器是 row:整行包一个 column,多个块才上下排列(对照 = 原文在上、译文在下)。
    ui.column().w_fill().children(|ui| {
        for block in doc.blocks() {
            ui.column()
                .w_fill()
                .pb(TYPOGRAPHY.block_gap)
                .children(|ui| {
                    render_block(ui, base, doc, block, colors, 0, &mut links, code);
                });
        }
    });
    links
}

/// 渲染一个块(逐段对照视图按块调用;`depth` 供嵌套容器递归缩进)。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_block(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    depth: usize,
    links: &mut Option<String>,
    code: &mut code::CodeCtx<'_>,
) {
    render_block_inner(ui, base, doc, node, colors, depth, links, false, code);
}

/// 块分发：环节模块只做各自块的绘制，不反向依赖本模块的块布局。
#[allow(clippy::too_many_arguments)]
fn render_block_inner(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    depth: usize,
    links: &mut Option<String>,
    first_h1: bool,
    code: &mut code::CodeCtx<'_>,
) {
    match node.kind() {
        NodeKind::Paragraph => {
            // 独立成块的图片(mdast 里图片总在段落内):按块级图片渲染并居中。
            if let [only] = node.children()
                && let NodeKind::Image { alt, url, .. } = only.kind()
            {
                md_image::render_image(ui, base, url, alt, colors, &mut *code.remote, code.locale);
                return;
            }
            // `[![alt](img.png)](https://…)`：链接包图片同样按块级图片显示。
            if let [only] = node.children()
                && matches!(only.kind(), NodeKind::Link { .. })
                && let [inner] = only.children()
                && let NodeKind::Image { alt, url, .. } = inner.kind()
            {
                md_image::render_image(ui, base, url, alt, colors, &mut *code.remote, code.locale);
                return;
            }
            if html::node_has_image(node) {
                html::render_paragraph(ui, base, doc, node, colors, links, code);
                return;
            }
            if math::has_inline_math(node) {
                math::inline::render_paragraph(
                    ui,
                    doc,
                    node,
                    colors,
                    math::inline::TextStyle {
                        size: TYPOGRAPHY.math.inline_size,
                        line_height: TYPOGRAPHY.body.line_height,
                        weight: None,
                    },
                    links,
                    &mut *code.math,
                );
            } else {
                ui.column().w_fill().children(|ui| {
                    render_runs_paragraph(ui, doc, node, colors, links);
                });
            }
        }
        NodeKind::Heading { depth: level } => {
            let spec = TYPOGRAPHY.heading_at(*level, first_h1);
            render_heading(ui, doc, node, colors, spec, links, &mut *code.math);
        }
        NodeKind::Blockquote => {
            render_quote(ui, base, doc, node, colors, depth, links, code);
        }
        NodeKind::List { ordered, start, .. } => {
            let marker = if *ordered {
                ListMarker::Ordered { start: *start }
            } else {
                ListMarker::Unordered
            };
            render_list(ui, base, doc, node, colors, marker, depth, links, code);
        }
        NodeKind::Code { lang, value } => {
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
            {
                mermaid::render_block(ui, value, colors, code.locale, &mut *code.mermaid);
            } else {
                code::render_block(ui, lang.as_deref(), value, node.range().start, colors, code);
            }
        }
        NodeKind::Yaml { value } => {
            render_frontmatter(ui, value, colors);
        }
        NodeKind::ThematicBreak => {
            // 飞书分割线 1px #1f232926(暗色 #3a3f45);块距自带,上下再各 4。
            ui.column().w_fill().h(1.).my(4.).bg(colors.divider);
        }
        NodeKind::Table { align } => {
            render_table(ui, node, colors, align);
        }
        NodeKind::Math { value } => {
            math::render_block(ui, value, colors, &mut *code.math);
        }
        NodeKind::Html { value } => {
            html::render_block(ui, base, value, colors, links, code);
        }
        NodeKind::Image { alt, url, .. } => {
            md_image::render_image(ui, base, url, alt, colors, &mut *code.remote, code.locale);
        }
        NodeKind::FootnoteDefinition { .. } => {
            footnote::render_definition(ui, doc, node, colors, links);
        }
        NodeKind::Definition { .. } => {}
        // 其他(解析库产出未建模):原文切片原样呈现。
        _ => {
            let raw = doc.slice(node).trim_end().to_owned();
            if !raw.is_empty() {
                ui.text(raw).text_color(colors.text);
            }
        }
    }
}

/// 标题：按规格表的字号与行高渲染，整段套标题字重；含行内公式时走自绘混排。
#[allow(clippy::too_many_arguments)]
fn render_heading(
    ui: &mut cpui::Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    spec: HeadingSpec,
    links: &mut Option<String>,
    math_cache: &mut math::MathCache,
) {
    if math::has_inline_math(node) {
        math::inline::render_paragraph(
            ui,
            doc,
            node,
            colors,
            math::inline::TextStyle {
                size: spec.size,
                line_height: spec.line_height,
                weight: Some(TYPOGRAPHY.heading_weight),
            },
            links,
            math_cache,
        );
        return;
    }
    let element = ui
        .rich_text::<String>(|t| {
            render_runs_weighted(t, doc, node, colors, Some(TYPOGRAPHY.heading_weight));
        })
        .line_height(spec.line_height)
        .text_size(spec.size);
    if let Some(url) = element.selectable().clicked_key() {
        click_link(&url, links);
    }
}

/// 行内 runs 段落;普通链接打开浏览器,「翻译此段」记进 `links`。
pub(crate) fn render_runs_paragraph(
    ui: &mut cpui::Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    links: &mut Option<String>,
) {
    // 行高交给文字自身:wrap 后按行数长高;手动给容器定高会把多行段落压成一行。
    let element = ui
        .rich_text::<String>(|t| {
            render_runs_weighted(t, doc, node, colors, None);
        })
        .line_height(TYPOGRAPHY.body.line_height)
        .text_size(TYPOGRAPHY.body.size);
    if let Some(url) = element.selectable().clicked_key() {
        click_link(&url, links);
    }
}

/// 链接点击:内部「翻译此段」交回调用方,其余开系统浏览器。
pub(crate) fn click_link(url: &str, links: &mut Option<String>) {
    match url.strip_prefix(aimio_translate::TRANSLATE_LINK_PREFIX) {
        Some(key) => *links = Some(key.to_owned()),
        None => open_in_browser(url),
    }
}

/// 引用:左竖线 + 次要色内容,内部递归(嵌套引用加深)。
#[allow(clippy::too_many_arguments)]
fn render_quote(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    depth: usize,
    links: &mut Option<String>,
    code: &mut code::CodeCtx<'_>,
) {
    let spec = &TYPOGRAPHY.quote;
    // items_stretch:左竖线随内容高度撑满(否则空列高度为 0,看不见)。
    ui.row()
        .w_fill()
        .items_stretch()
        .gap(spec.gap)
        .children(|ui| {
            ui.column().w(spec.bar_width).bg(colors.quote_border);
            ui.column()
                .w_fill()
                .gap(TYPOGRAPHY.block_gap)
                .children(|ui| {
                    for child in node.children() {
                        render_block(ui, base, doc, child, colors, depth + 1, links, code);
                    }
                });
        });
}

/// 列表的编号方式(决定行首标记)。
enum ListMarker {
    /// 有序:`1.`、`2.`…(从 `start` 或 1 计数)。
    Ordered { start: Option<u32> },
    /// 无序圆点;任务勾选由 item 的 checked 覆盖。
    Unordered,
}

/// 列表:有序编号 / 无序圆点 / 任务勾选;嵌套子列表缩进。
#[allow(clippy::too_many_arguments)]
fn render_list(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    marker: ListMarker,
    depth: usize,
    links: &mut Option<String>,
    code: &mut code::CodeCtx<'_>,
) {
    let indent = TYPOGRAPHY.list.indent * depth as f32;
    ui.column()
        .w_fill()
        .gap(TYPOGRAPHY.list.item_gap)
        .pl(indent)
        .children(|ui| {
            for (index, item) in node.children().iter().enumerate() {
                let marker = match item.kind() {
                    NodeKind::ListItem { checked, .. } => match checked {
                        Some(true) => "☑ ".to_owned(),
                        Some(false) => "☐ ".to_owned(),
                        None => match marker {
                            ListMarker::Ordered { start } => {
                                let number = start.unwrap_or(1).saturating_add(index as u32);
                                format!("{number}. ")
                            }
                            ListMarker::Unordered => "• ".to_owned(),
                        },
                    },
                    _ => "• ".to_owned(),
                };
                ui.row().w_fill().children(|ui| {
                    ui.text(marker).text_color(colors.marker);
                    ui.column()
                        .w_fill()
                        .gap(TYPOGRAPHY.list.item_gap)
                        .children(|ui| {
                            for part in item.children() {
                                render_block(ui, base, doc, part, colors, depth + 1, links, code);
                            }
                        });
                });
            }
        });
}

/// frontmatter 元数据表:默认折叠为一行(首行摘要 + 展开/收起),展开后 `key: value` 列表。
fn render_frontmatter(ui: &mut cpui::Ui<'_>, value: &str, colors: &DocumentColors) {
    let open = ui.local_mut("aimio-frontmatter-open", || false, |open| *open);
    let summary = value
        .lines()
        .find(|line| line.trim_start().starts_with("title:"))
        .or_else(|| value.lines().next())
        .unwrap_or("")
        .trim()
        .to_owned();
    ui.row().w_fill().items_center().gap(4).children(|ui| {
        if ui
            .button("")
            .ghost()
            .small()
            .icon(if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .clicked()
        {
            ui.local_mut(
                "aimio-frontmatter-open",
                || false,
                |open| {
                    *open = !*open;
                },
            );
        }
        ui.text(summary).text_color(colors.caption);
    });
    if !open {
        return;
    }
    let spec = &TYPOGRAPHY.code;
    ui.column()
        .w_fill()
        .bg(colors.code_bg)
        .border(spec.border, colors.border)
        .rounded(spec.radius)
        .p(spec.padding)
        .gap(2)
        .children(|ui| {
            for line in value.lines() {
                let Some((key, val)) = line.split_once(':') else {
                    continue;
                };
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.text(key.trim().to_owned()).text_color(colors.caption);
                    ui.text(val.trim().to_owned()).text_color(colors.text);
                });
            }
        });
}

/// 表格:cpui 虚拟 table(表头 = 第一行;列对齐按 GFM align)。
fn render_table(ui: &mut cpui::Ui<'_>, node: &Node, colors: &DocumentColors, align: &[MdAlign]) {
    let rows: Vec<Vec<String>> = node
        .children()
        .iter()
        .map(|row| row.children().iter().map(plain_text).collect())
        .collect();
    let Some(header) = rows.first() else {
        return;
    };
    // 列宽按内容比例分配(每列取最长字符数,收界 4..32);原版表格列宽同样由内容决定。
    let width_count = header.len();
    let mut weights = vec![4usize; width_count];
    for row in &rows {
        for (index, cell) in row.iter().enumerate().take(width_count) {
            weights[index] = weights[index].max(cell.chars().count()).clamp(4, 32);
        }
    }
    let total: usize = weights.iter().sum();
    let available = ui.available_width();
    let spec = &TYPOGRAPHY.table;
    let columns: Vec<TableColumn> = header
        .iter()
        .enumerate()
        .map(|(index, label)| {
            let share = weights[index] as f32 / total.max(1) as f32;
            let mut column = TableColumn::new(label.as_str()).w(available * share);
            if let Some(cell_align) = align.get(index) {
                column = match cell_align {
                    MdAlign::Center => column.align(cpui::Align::Center),
                    MdAlign::Right => column.align(cpui::Align::End),
                    MdAlign::None | MdAlign::Left => column,
                };
            }
            column
        })
        .collect();
    let body: &[Vec<String>] = rows.get(1..).unwrap_or(&[]);
    ui.table(&columns, body.len())
        .row_height(spec.row_height())
        .show(|row, index| {
            if let Some(cells) = body.get(index) {
                for cell in cells {
                    row.text(cell.clone()).text_size(spec.size);
                }
            }
        });
    let _ = colors;
}

/// 只打开有明确协议的链接：文档内容不可信，别把任意字符串交给系统。
fn openable_link(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

/// 链接点击:系统默认浏览器打开(Windows 用协议处理器;macOS `open`;Linux `xdg-open`)。
///
/// Windows 不走 `cmd /c start`：`cmd` 会把 URL 里的 `&` / `|` 当命令分隔符，
/// 恶意文档的链接因此可以执行任意命令。`rundll32 url.dll,FileProtocolHandler`
/// 直接接收一个参数，不经过 shell。
pub(crate) fn open_in_browser(url: &str) {
    let url = url.trim();
    if !openable_link(url) {
        return;
    }
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("rundll32.exe");
        command.args(["url.dll,FileProtocolHandler", url]);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        command
    };
    let _ = command.spawn();
}

#[cfg(test)]
mod link_tests {
    use super::openable_link;

    #[test]
    fn only_explicit_web_and_mail_links_are_opened() {
        assert!(openable_link("https://example.com/a?b=1&c=2"));
        assert!(openable_link("HTTP://Example.com"));
        assert!(openable_link("mailto:a@example.com"));
        assert!(!openable_link("javascript:alert(1)"));
        assert!(!openable_link("file:///C:/Windows/System32/calc.exe"));
        assert!(!openable_link("calc.exe"));
        assert!(!openable_link(""));
    }
}
