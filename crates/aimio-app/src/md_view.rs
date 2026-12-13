//! Markdown 块级渲染(M4 基础版):AST 顶层块 → cpui 组件树。
//!
//! 版式沿用 document_theme 的飞书口径:正文 16/行高 26、标题 26/22/20/18、
//! 代码块与表格 14、引用左线、块间距 8。行内节点交 [`crate::md_inline::render_runs`]。
//!
//! 基础版范围:标题 / 段落 / 列表(任务)/ 引用 / 代码块(mono,语法高亮随渲染升级)/
//! 表格(cpui table)/ 分隔线 / frontmatter 元数据表 / 本地图片(帧间缓存)。
//! HTML 白名单子集、KaTeX、Mermaid 随渲染升级阶段(参考 plinth;ADR-0001)。
//!
//! 本模块不持有 `App`:图片解码缓存用 cpui 的帧间 `local` 状态,
//! 渲染期间不整体借用应用状态(对照视图的列表闭包同样受益)。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use aimio_md::{Align as MdAlign, Document, Node, NodeKind};
use cpui::{IconName, TableColumn};

use crate::document_theme::{self, DocumentColors, LINE_HEIGHT};
use crate::md_inline::{plain_text, render_runs_weighted, resolve_image};
use crate::md_window::BlockWindow;

/// 正文区块间距(块间 8,飞书段距口径)。
pub(crate) const BLOCK_GAP: f32 = 8.;
/// 引用左线宽(2)。
pub(crate) const QUOTE_BAR: f32 = 2.;
/// 引用内容左距(10)。
pub(crate) const QUOTE_PAD: f32 = 10.;
/// 图片最大宽(正文列内)。
const IMAGE_MAX_W: f32 = 680.;

/// 目录定位结果:标题块相对内容顶的 y(滚动跟随)与跳转目标的相对 y。
pub(crate) struct OutlineMap {
    /// (顶层块索引, 相对内容顶的 y),只收标题块。
    pub(crate) tops: Vec<(usize, f32)>,
    /// 跳转目标块相对内容顶的 y(按本帧高度表,含未渲染块的估计)。
    pub(crate) jump: Option<f32>,
}

/// 渲染整篇(预览 / 仅译文视图共用):顶层块序列。
///
/// `jump_to` 给定时记下该顶层块的相对 y(供目录跳转滚动);相对值不受滚动位置影响。
/// 窗口化:只声明 `window.plan` 算出的可见块,其余用占位高度(见 [`BlockWindow`])。
pub(crate) fn render_document(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    colors: &DocumentColors,
    target: Option<usize>,
    window: &mut BlockWindow,
    offset: f32,
) -> OutlineMap {
    let mut map = OutlineMap {
        tops: Vec::new(),
        jump: None,
    };
    let plan = window.plan(doc, offset, ui.window_size().1);
    let blocks = doc.blocks();
    // 标题位置与跳转都用全量前缀和(含未渲染块的估计高度):目录不必等目标块进入窗口。
    map.tops = blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| matches!(block.kind(), NodeKind::Heading { .. }))
        .map(|(index, _)| (index, plan.tops[index]))
        .collect();
    map.jump = target.and_then(|index| plan.tops.get(index).copied());
    // 原文预览里的内部链接(「翻译此段」)不出现;点击普通链接照旧开浏览器。
    let mut links = None;
    ui.column().w_fill().children(|ui| {
        if plan.start > 0 {
            ui.column()
                .w_fill()
                .h(plan.tops[plan.start])
                .children(|_| {});
        }
        for (index, block) in blocks.iter().enumerate().take(plan.end).skip(plan.start) {
            let rect = ui
                .column()
                .w_fill()
                .pb(BLOCK_GAP)
                .children_with_response(|ui| {
                    render_block(ui, base, doc, block, colors, 0, &mut links);
                })
                .1
                .rect();
            window.measure(index, rect.h);
        }
        if plan.end < blocks.len() {
            ui.column()
                .w_fill()
                .h(plan.total - plan.tops[plan.end])
                .children(|_| {});
        }
    });
    map
}

/// 单段 Markdown(译文视图的一行)渲染:解析后逐顶层块渲染。
///
/// 返回被点击的「翻译此段」单元键(普通链接照旧开浏览器)。
pub(crate) fn render_markdown(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    markdown: &str,
    colors: &DocumentColors,
) -> Option<String> {
    let Ok(doc) = Document::parse(markdown) else {
        ui.text(markdown.to_owned()).text_color(colors.text);
        return None;
    };
    let mut links = None;
    // list 的行容器是 row:整行包一个 column,多个块才上下排列(对照 = 原文在上、译文在下)。
    ui.column().w_fill().children(|ui| {
        for block in doc.blocks() {
            ui.column().w_fill().pb(BLOCK_GAP).children(|ui| {
                render_block(ui, base, &doc, block, colors, 0, &mut links);
            });
        }
    });
    links
}

/// 渲染一个顶层块(逐段对照视图按块调用;`depth` 供嵌套容器递归缩进)。
///
/// `links` 收集被点击的内部链接(「翻译此段」)的单元键;普通链接仍直接开浏览器。
pub(crate) fn render_block(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    depth: usize,
    links: &mut Option<String>,
) {
    match node.kind() {
        NodeKind::Paragraph => {
            // 独立成块的图片(mdast 里图片总在段落内):按块级图片渲染并居中。
            if let [only] = node.children()
                && let NodeKind::Image { alt, url, .. } = only.kind()
            {
                render_image(ui, base, url, alt, colors);
                return;
            }
            ui.column().w_fill().children(|ui| {
                render_runs_paragraph(ui, doc, node, colors, links);
            });
        }
        NodeKind::Heading { depth: level } => {
            let size = document_theme::heading_size(*level);
            ui.column().w_fill().text_size(size).children(|ui| {
                render_runs_weighted_paragraph(
                    ui,
                    doc,
                    node,
                    colors,
                    Some(document_theme::HEADING_WEIGHT),
                    links,
                );
            });
        }
        NodeKind::Blockquote => {
            render_quote(ui, base, doc, node, colors, depth, links);
        }
        NodeKind::List { ordered, start, .. } => {
            let marker = if *ordered {
                ListMarker::Ordered { start: *start }
            } else {
                ListMarker::Unordered
            };
            render_list(ui, base, doc, node, colors, marker, depth, links);
        }
        NodeKind::Code { value, .. } => {
            render_code(ui, value, colors);
        }
        NodeKind::Yaml { value } => {
            render_frontmatter(ui, value, colors);
        }
        NodeKind::ThematicBreak => {
            // 飞书分割线 1px #1f232926(暗色 #3a3f45);块距自带 8,上下再各 4。
            ui.column().w_fill().h(1.).my(4.).bg(colors.divider);
        }
        NodeKind::Table { align } => {
            render_table(ui, node, colors, align);
        }
        NodeKind::Html { value } => {
            // HTML 白名单子集随渲染升级;基础版原样呈现等宽文本。
            render_code(ui, value, colors);
        }
        NodeKind::Math { value } => {
            // KaTeX 自绘排版随渲染升级;基础版原样呈现。
            render_code(ui, value, colors);
        }
        NodeKind::Image { alt, url, .. } => {
            render_image(ui, base, url, alt, colors);
        }
        NodeKind::FootnoteDefinition { label, .. } => {
            ui.row().w_fill().gap(6).children(|ui| {
                ui.text(label.clone().unwrap_or_default()).muted();
                ui.column().w_fill().children(|ui| {
                    render_runs_paragraph(ui, doc, node, colors, links);
                });
            });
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

/// 行内 runs 段落;普通链接打开浏览器,「翻译此段」记进 `links`。
fn render_runs_paragraph(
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
        .line_height(LINE_HEIGHT);
    if let Some(url) = element.selectable().clicked_key() {
        click_link(&url, links);
    }
}

/// 同上,整段套显式字重(标题 500)。
fn render_runs_weighted_paragraph(
    ui: &mut cpui::Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    weight: Option<u16>,
    links: &mut Option<String>,
) {
    let element = ui.rich_text::<String>(|t| {
        render_runs_weighted(t, doc, node, colors, weight);
    });
    if let Some(url) = element.selectable().clicked_key() {
        click_link(&url, links);
    }
}

/// 链接点击:内部「翻译此段」交回调用方,其余开系统浏览器。
fn click_link(url: &str, links: &mut Option<String>) {
    match url.strip_prefix(aimio_translate::TRANSLATE_LINK_PREFIX) {
        Some(key) => *links = Some(key.to_owned()),
        None => open_in_browser(url),
    }
}

/// 引用:左竖线 + 次要色内容,内部递归(嵌套引用加深)。
fn render_quote(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &DocumentColors,
    depth: usize,
    links: &mut Option<String>,
) {
    // items_stretch:左竖线随内容高度撑满(否则空列高度为 0,看不见)。
    ui.row()
        .w_fill()
        .items_stretch()
        .gap(QUOTE_PAD)
        .children(|ui| {
            ui.column().w(QUOTE_BAR).bg(colors.quote_border);
            ui.column().w_fill().gap(4).children(|ui| {
                for child in node.children() {
                    render_block(ui, base, doc, child, colors, depth + 1, links);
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
) {
    let indent = 16. * depth as f32;
    ui.column().w_fill().gap(4).pl(indent).children(|ui| {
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
                ui.column().w_fill().gap(4).children(|ui| {
                    for part in item.children() {
                        render_block(ui, base, doc, part, colors, depth + 1, links);
                    }
                });
            });
        }
    });
}

/// 代码块:mono 底色块(基础版无语法高亮;tree-sitter → rich_text 随渲染升级)。
fn render_code(ui: &mut cpui::Ui<'_>, value: &str, colors: &DocumentColors) {
    ui.column()
        .w_fill()
        .bg(colors.code_bg)
        .border(1, colors.border)
        .rounded(8.)
        .p(12)
        .children(|ui| {
            ui.text(value.to_owned())
                .mono()
                .text_size(document_theme::MONO_BODY)
                .text_color(colors.text);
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
    ui.column()
        .w_fill()
        .bg(colors.code_bg)
        .border(1, colors.border)
        .rounded(8.)
        .p(12)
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
        .row_height(36.)
        .show(|row, index| {
            if let Some(cells) = body.get(index) {
                for cell in cells {
                    row.text(cell.clone()).text_size(document_theme::MONO_BODY);
                }
            }
        });
    let _ = colors;
}

/// 块级图片:相对路径 / data URL 解析 + 解码缓存(cpui 帧间 `local`,不进 App)。
/// 远程 http(s) 图片按链接占位(网络只在 translate/update,standards/01 §2);SVG 同样占位。
fn render_image(ui: &mut cpui::Ui<'_>, base: &Path, url: &str, alt: &str, colors: &DocumentColors) {
    let url = url.trim();
    let loaded = if url.starts_with("data:") {
        let key = url.to_owned();
        Some(ui.local_mut(
            "aimio-md-image-cache",
            HashMap::<String, Option<cpui::Bitmap>>::new,
            |cache| match cache.get(&key) {
                Some(bitmap) => bitmap.clone(),
                None => {
                    let decoded = decode_data_url(&key);
                    cache.insert(key.clone(), decoded.clone());
                    decoded
                }
            },
        ))
    } else {
        resolve_image(base, url).map(|path| {
            let key = path.display().to_string();
            ui.local_mut(
                "aimio-md-image-cache",
                HashMap::<String, Option<cpui::Bitmap>>::new,
                |cache| match cache.get(&key) {
                    Some(bitmap) => bitmap.clone(),
                    None => {
                        let decoded = load_bitmap(&path);
                        cache.insert(key.clone(), decoded.clone());
                        decoded
                    }
                },
            )
        })
    };
    let Some(loaded) = loaded else {
        ui.text(format!("🔗 {url}")).muted();
        return;
    };
    match loaded {
        Some(bitmap) => {
            // 飞书基准:块级图片水平居中,按正文列宽等比收缩(只缩小不放大),alt 作 12px 题注。
            let available = ui.available_width();
            let (bw, bh) = bitmap.size();
            let max = IMAGE_MAX_W.min(available);
            let scale = (max / bw as f32).min(1.0);
            let caption = ui.theme().font_size_sm;
            ui.column().w_fill().items_center().gap(6).children(|ui| {
                ui.image(&bitmap)
                    .size(bw as f32 * scale, bh as f32 * scale)
                    .alt(alt.to_owned());
                if !alt.is_empty() {
                    ui.text(alt.to_owned()).muted().text_size(caption);
                }
            });
        }
        None => {
            ui.row().gap(6).children(|ui| {
                ui.icon(IconName::FileImage);
                ui.text(format!(
                    "{}({url})",
                    if alt.is_empty() { "图片" } else { alt }
                ))
                .text_color(colors.caption);
            });
        }
    }
}

/// 解码:按扩展名选 png / jpeg / webp。
fn load_bitmap(path: &PathBuf) -> Option<cpui::Bitmap> {
    let bytes = std::fs::read(path).ok()?;
    let ext = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("png") {
        cpui::Bitmap::from_png(&bytes).ok()
    } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        cpui::Bitmap::from_jpeg(&bytes).ok()
    } else if ext.eq_ignore_ascii_case("webp") {
        cpui::Bitmap::from_webp(&bytes).ok()
    } else {
        None
    }
}

/// `data:image/png;base64,...` → 位图;只收 base64 的 png / jpeg / webp。
fn decode_data_url(url: &str) -> Option<cpui::Bitmap> {
    let rest = url.strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    if !meta.contains(";base64") {
        return None;
    }
    let mime = meta.split(';').next().unwrap_or("");
    let bytes = decode_base64(payload)?;
    if mime.eq_ignore_ascii_case("image/png") {
        cpui::Bitmap::from_png(&bytes).ok()
    } else if mime.eq_ignore_ascii_case("image/jpeg") {
        cpui::Bitmap::from_jpeg(&bytes).ok()
    } else if mime.eq_ignore_ascii_case("image/webp") {
        cpui::Bitmap::from_webp(&bytes).ok()
    } else {
        None
    }
}

/// 标准 base64 解码(忽略空白;缺省补 `=`;遇到非法字符返回 None)。
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        if byte.is_ascii_whitespace() {
            continue;
        }
        let digit = value(byte)?;
        buffer = (buffer << 6) | digit as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

/// 链接点击:系统默认浏览器打开(Windows `start`;macOS `open`;Linux `xdg-open`)。
pub(crate) fn open_in_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("cmd");
        command.args(["/c", "start", "", url]);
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
mod tests {
    use super::*;

    #[test]
    fn base64_decodes_padded_and_unpadded_input() {
        assert_eq!(
            decode_base64("aGVsbG8=").as_deref(),
            Some(b"hello".as_slice())
        );
        assert_eq!(
            decode_base64("aGVsbG8").as_deref(),
            Some(b"hello".as_slice())
        );
        assert_eq!(decode_base64("8J+RjQ==").as_deref(), Some("👍".as_bytes()));
        assert!(decode_base64("not base64!").is_none());
    }

    #[test]
    fn data_url_rejects_non_base64_and_unknown_mime() {
        // SVG data URL 与 URL 编码的 payload 都不解码(按链接占位)。
        assert!(decode_data_url("data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=").is_none());
        assert!(decode_data_url("data:image/png,%89PNG").is_none());
    }
}
