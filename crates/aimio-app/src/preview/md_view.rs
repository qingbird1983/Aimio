//! Markdown 块级渲染（分发器 + 通用块布局）。
//!
//! 顶层块经这里分发到独立环节（代码 / 公式 / Mermaid / HTML / 脚注 / 图片），
//! 本文件只保留段落、标题、列表、引用、表格、frontmatter 与块间距；排版数值统一取
//! [`crate::preview::document_theme::TYPOGRAPHY`]。行内节点交
//! [`crate::preview::md_inline::render_runs_weighted`]。

use std::path::Path;

use aimio_md::{Document, Node, NodeKind};

use crate::preview::document_theme::{HeadingSpec, ReadingStyle};
use crate::preview::md_extra::{
    RowSpacing, block_spacing, open_in_browser, render_frontmatter, row_spacing,
};
use crate::preview::md_inline::{image_source, render_runs_weighted};
use crate::preview::md_window::BlockWindow;
use crate::preview::{
    code, footnote,
    footnote::{FOOTNOTE_DEF_PREFIX, FOOTNOTE_REF_PREFIX},
    html, math, md_image, mermaid, table,
};

/// 行内链接点击的结果：翻译入口、脚注跳转、任务勾选，或文档内链接（锚点 / 相对 `.md`）；
/// 普通外链已在 `click_link` 内直接打开。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LinkClick {
    /// 「翻译此段」单元键（译文视图消费）。
    Translate(String),
    /// 正文脚注引用 → 跳对应编号的脚注定义。
    FootnoteDef(u32),
    /// 脚注 `↩` 回链 → 跳对应编号的第 `index` 次引用处（`index` 从 0 起）。
    FootnoteRef { number: u32, index: usize },
    /// 任务列表勾选框点击：原文里 `[ ]` / `[x]` 的字节偏移。
    Task { start: usize },
    /// 文内锚点（`#slug`）或相对 `.md` 链接原文（由 App 解析跳转/打开）。
    Link(String),
}

/// 目录定位结果:标题块相对内容顶的 y(滚动跟随)与跳转目标位置。
pub(crate) struct OutlineMap {
    /// (顶层块索引, 相对内容顶的 y),只收标题块。
    pub(crate) tops: Vec<(usize, f32)>,
    /// 目标块已渲染时为其窗口 y;未渲染时为按高度表估计的内容 y。
    pub(crate) jump: Option<f32>,
    /// 目标块顶相对滚动内容顶的 y(不含页首留白),用于平滑跳转的目标 offset。
    pub(crate) jump_offset: Option<f32>,
    /// `jump` 是否是本帧实际渲染的目标块窗口 y(而非估计内容坐标)。
    pub(crate) jump_rendered: bool,
    /// 本帧点击了脚注引用/回链时要跳转的顶层块索引。
    pub(crate) link_jump: Option<usize>,
    /// 本帧其余链接动作（任务勾选 / 文内锚点 / 相对文档链接），交 App 处理。
    pub(crate) link_action: Option<LinkClick>,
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
    colors: &ReadingStyle,
    target: Option<usize>,
    window: &mut BlockWindow,
    offset: f32,
    code: &mut code::CodeCtx<'_>,
) -> OutlineMap {
    // 脚注索引由调用方填好（App 在解析落地时构建一次；每帧全树重建是审计 13·21 的
    // 空烧源，`render_markdown` 的单段索引例外——树小，按段覆盖）。
    let mut map = OutlineMap {
        tops: Vec::new(),
        jump: None,
        jump_offset: None,
        jump_rendered: false,
        link_jump: None,
        link_action: None,
    };
    let plan = window.plan(doc, offset, ui.window_size().1, &colors.typo);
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
    map.jump_offset = target.and_then(|index| plan.tops.get(index).copied());
    let mut rendered_jump = None;
    // 原文预览里的内部链接(「翻译此段」)不出现;点击普通链接照旧开浏览器。
    let mut links = None;
    // HTML `align` 跨顶层块传播：窗口前未渲染的块也要先扫一遍确定初始对齐状态。
    let mut align_stack: Vec<(String, Option<cpui::Align>)> = Vec::new();
    let mut current_align = cpui::Align::Start;
    for block in blocks.iter().take(plan.start) {
        if let NodeKind::Html { value } = block.kind() {
            current_align = crate::preview::html::track_align(value, &mut align_stack);
        }
    }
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
            block_spacing(&blocks[plan.start - 1], plan.start - 1, &colors.typo).1
        };
        for (index, block) in blocks.iter().enumerate().take(plan.end).skip(plan.start) {
            // 引用式链接/图片定义块不显示、不占高、不打断相邻块间距。
            if matches!(block.kind(), NodeKind::Definition { .. }) {
                if stable {
                    window.measure(index, 1.0);
                }
                continue;
            }
            let (before, after) = block_spacing(block, index, &colors.typo);
            let gap = if index == 0 {
                0.
            } else {
                previous_after.max(before)
            };
            let title_h1 = is_first_title(block, index);
            if let NodeKind::Html { value } = block.kind() {
                current_align = crate::preview::html::track_align(value, &mut align_stack);
            }
            let mut block_style = *colors;
            block_style.block_align = current_align;
            let rect = ui
                .column()
                .w_fill()
                .pt(gap)
                .children_with_response(|ui| {
                    render_block_inner(
                        ui,
                        base,
                        doc,
                        block,
                        &block_style,
                        0,
                        &mut links,
                        title_h1,
                        code,
                    );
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
    if let Some(click) = links {
        match click {
            LinkClick::FootnoteDef(number) => {
                map.link_jump = code.footnotes.def_block(number);
            }
            LinkClick::FootnoteRef { number, index } => {
                map.link_jump = code.footnotes.ref_block(number, index);
            }
            LinkClick::Translate(_) => {}
            other => map.link_action = Some(other),
        }
    }
    map
}

/// 单段 Markdown(译文视图的一行)渲染:调用方给已解析的文档。
///
/// 行内只处理块与块之间的间距;首块上间距/末块下间距返回给调用方，与相邻行合并，
/// 保证与整篇 `render_document` 的口径一致。`first_document_block` 为真时首块 H1
/// 使用页面标题规格。返回点击的「翻译此段」单元键。
pub(crate) fn render_markdown(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    colors: &ReadingStyle,
    code: &mut code::CodeCtx<'_>,
    first_document_block: bool,
) -> (Option<LinkClick>, RowSpacing) {
    code.session.tables.clear_viewport();
    code.footnotes = std::rc::Rc::new(footnote::FootnoteIndex::build(doc));
    let mut links = None;
    let blocks = doc.blocks();
    let spacing = row_spacing(doc, &colors.typo);
    let mut previous_after: f32 = 0.;
    let mut align_stack: Vec<(String, Option<cpui::Align>)> = Vec::new();
    let mut current_align = cpui::Align::Start;
    // list 的行容器是 row:整行包一个 column,多个块才上下排列(对照 = 原文在上、译文在下)。
    ui.column().w_fill().children(|ui| {
        for (index, block) in blocks.iter().enumerate() {
            let (before, after) = block_spacing(block, index, &colors.typo);
            let gap = if index == 0 {
                0.
            } else {
                previous_after.max(before)
            };
            let title_h1 = first_document_block && is_first_title(block, index);
            if let NodeKind::Html { value } = block.kind() {
                current_align = crate::preview::html::track_align(value, &mut align_stack);
            }
            let mut block_style = *colors;
            block_style.block_align = current_align;
            ui.column().w_fill().pt(gap).children(|ui| {
                render_block_inner(
                    ui,
                    base,
                    doc,
                    block,
                    &block_style,
                    0,
                    &mut links,
                    title_h1,
                    code,
                );
            });
            previous_after = after;
        }
    });
    (links, spacing)
}

/// 渲染一个块(逐段对照视图按块调用;`depth` 供嵌套容器递归缩进)。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_block(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    depth: usize,
    links: &mut Option<LinkClick>,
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
    colors: &ReadingStyle,
    depth: usize,
    links: &mut Option<LinkClick>,
    first_h1: bool,
    code: &mut code::CodeCtx<'_>,
) {
    match node.kind() {
        NodeKind::Paragraph => {
            // 独立成块的图片(mdast 里图片总在段落内):按块级图片渲染并居中。
            if let [only] = node.children() {
                if let Some((url, alt)) = image_source(doc, only) {
                    md_image::render_image(
                        ui,
                        base,
                        &url,
                        &alt,
                        colors,
                        &mut *code.remote,
                        &mut *code.lightbox,
                        &mut code.session.gifs,
                    );
                    return;
                }
                // `[![alt](img.png)](https://…)` / 引用式图片：链接包图片同样按块级图片显示。
                if matches!(only.kind(), NodeKind::Link { .. })
                    && let [inner] = only.children()
                    && let Some((url, alt)) = image_source(doc, inner)
                {
                    md_image::render_image(
                        ui,
                        base,
                        &url,
                        &alt,
                        colors,
                        &mut *code.remote,
                        &mut *code.lightbox,
                        &mut code.session.gifs,
                    );
                    return;
                }
            }
            if html::node_has_image(doc, node) {
                html::render_paragraph(ui, base, doc, node, colors, links, code);
                return;
            }
            if math::has_inline_math(node) {
                let footnotes = &code.footnotes;
                math::inline::render_paragraph(
                    ui,
                    doc,
                    node,
                    colors,
                    math::inline::TextStyle {
                        size: colors.typo.math.inline_size,
                        line_height: colors.typo.body.line_height,
                        weight: None,
                    },
                    links,
                    footnotes,
                    &mut *code.math,
                );
            } else {
                let footnotes = &code.footnotes;
                ui.column().w_fill().children(|ui| {
                    render_runs_paragraph(ui, doc, node, colors, links, footnotes);
                });
            }
        }
        NodeKind::Heading { depth: level } => {
            let spec = colors.typo.heading_at(*level, first_h1);
            let footnotes = &code.footnotes;
            render_heading(
                ui,
                doc,
                node,
                colors,
                spec,
                links,
                footnotes,
                &mut *code.math,
            );
        }
        NodeKind::Blockquote => {
            render_quote(ui, base, doc, node, colors, depth, links, code);
        }
        NodeKind::List { .. } => {
            crate::preview::md_list::render_list(ui, base, doc, node, colors, depth, links, code);
        }
        NodeKind::Code { lang, value } => {
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
            {
                mermaid::render_block(ui, value, colors, &mut *code.mermaid);
            } else {
                code::render_block(ui, lang.as_deref(), value, colors, code);
            }
        }
        NodeKind::Yaml { value } => {
            render_frontmatter(ui, value, colors);
        }
        NodeKind::ThematicBreak => {
            // ArcMD：块高 25z + 块距，线在块内 y+12.5z，1px Rule 色。
            let z = colors.typo.body.size / 16.;
            ui.column().w_fill().h(25. * z).children(|ui| {
                ui.column().w_fill().h(1.).mt(12.5 * z).bg(colors.divider);
            });
        }
        NodeKind::Table { .. } => {
            let footnotes = &code.footnotes;
            let tables = &mut code.session.tables;
            table::render(ui, doc, node, colors, links, footnotes, tables, code.math);
        }
        NodeKind::Math { value } => {
            math::render_block(ui, value, colors, &mut *code.math);
        }
        NodeKind::Html { value } => {
            html::render_block(ui, base, value, colors, links, code);
        }
        NodeKind::Image { alt, url, .. } => {
            md_image::render_image(
                ui,
                base,
                url,
                alt,
                colors,
                &mut *code.remote,
                &mut *code.lightbox,
                &mut code.session.gifs,
            );
        }
        NodeKind::FootnoteDefinition { .. } => {
            footnote::render_definition(ui, base, doc, node, colors, links, code);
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
    colors: &ReadingStyle,
    spec: HeadingSpec,
    links: &mut Option<LinkClick>,
    footnotes: &footnote::FootnoteIndex,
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
                weight: Some(colors.typo.heading_weight),
            },
            links,
            footnotes,
            math_cache,
        );
        return;
    }
    let element = ui
        .rich_text::<String>(|t| {
            render_runs_weighted(
                t,
                doc,
                node,
                colors,
                Some(colors.typo.heading_weight),
                footnotes,
            );
        })
        .w_fill()
        .line_height(spec.line_height)
        .text_size(spec.size)
        .text_align(colors.block_align);
    if let Some(url) = element.selectable().clicked_key() {
        click_link(&url, links);
    }
}

/// 行内 runs 段落;普通链接打开浏览器,「翻译此段」/脚注跳转记进 `links`。
pub(crate) fn render_runs_paragraph(
    ui: &mut cpui::Ui<'_>,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
    footnotes: &footnote::FootnoteIndex,
) {
    // 行高交给文字自身:wrap 后按行数长高;手动给容器定高会把多行段落压成一行。
    let element = ui
        .rich_text::<String>(|t| {
            render_runs_weighted(t, doc, node, colors, None, footnotes);
        })
        .w_fill()
        .line_height(colors.typo.body.line_height)
        .text_size(colors.typo.body.size)
        .text_align(colors.block_align);
    if let Some(url) = element.selectable().clicked_key() {
        click_link(&url, links);
    }
}

/// 链接点击:内部「翻译此段」/脚注跳转、文内锚点与相对文档链接交回调用方,
/// 带协议的外链开系统浏览器。
pub(crate) fn click_link(url: &str, links: &mut Option<LinkClick>) {
    if let Some(key) = url.strip_prefix(aimio_translate::TRANSLATE_LINK_PREFIX) {
        *links = Some(LinkClick::Translate(key.to_owned()));
        return;
    }
    if let Some(number) = url
        .strip_prefix(FOOTNOTE_DEF_PREFIX)
        .and_then(|rest| rest.parse::<u32>().ok())
    {
        *links = Some(LinkClick::FootnoteDef(number));
        return;
    }
    if let Some(rest) = url.strip_prefix(FOOTNOTE_REF_PREFIX)
        && let Some((number, index)) = rest.split_once('/')
        && let (Ok(number), Ok(index)) = (number.parse::<u32>(), index.parse::<usize>())
    {
        *links = Some(LinkClick::FootnoteRef { number, index });
        return;
    }
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return;
    }
    if trimmed.starts_with('#') || !has_scheme(trimmed) {
        *links = Some(LinkClick::Link(trimmed.to_owned()));
        return;
    }
    open_in_browser(trimmed);
}

/// 是否带 URL 协议（`scheme:` 在首个 `/` `?` `#` 之前）。
fn has_scheme(url: &str) -> bool {
    let Some(colon) = url.find(':') else {
        return false;
    };
    if url
        .find(['/', '?', '#'])
        .is_some_and(|delimiter| delimiter < colon)
    {
        return false;
    }
    let scheme = &url[..colon];
    !scheme.is_empty()
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// 引用:左竖线 + 次要色内容,内部递归(嵌套引用加深)。
#[allow(clippy::too_many_arguments)]
fn render_quote(
    ui: &mut cpui::Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    depth: usize,
    links: &mut Option<LinkClick>,
    code: &mut code::CodeCtx<'_>,
) {
    if crate::preview::callout::try_render(ui, base, doc, node, colors, depth, links, code) {
        return;
    }
    let spec = &colors.typo.quote;
    // 引用文字用说明色（ArcMD Caption）；嵌套块继承。
    let mut quoted = *colors;
    quoted.colors.text = colors.caption;
    // items_stretch:左竖线随内容高度撑满(否则空列高度为 0,看不见)。
    ui.row()
        .w_fill()
        .items_stretch()
        .gap(spec.gap)
        .children(|ui| {
            ui.column()
                .w(spec.bar_width)
                .bg(colors.quote_border)
                .rounded(spec.bar_width / 2.);
            ui.column()
                .w_fill()
                .gap(colors.typo.block_gap)
                .children(|ui| {
                    for child in node.children() {
                        render_block(ui, base, doc, child, &quoted, depth + 1, links, code);
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_spacing_reads_first_and_last_block() {
        let doc = Document::parse("# 标题\n\n正文。\n").expect("parse");
        let typo = ReadingStyle::with_defaults(false).typo;
        let spacing = row_spacing(&doc, &typo);
        // 首块 H1 使用页面标题规格，上间距为 0（页首留白由阅读容器给）。
        assert_eq!(spacing.before, 0.);
        assert_eq!(spacing.after, typo.block_gap);

        let empty = Document::parse("").expect("parse");
        assert_eq!(row_spacing(&empty, &typo), RowSpacing::default());
    }
}
