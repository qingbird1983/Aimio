//! 统一基座排版切片：RichDoc 顶层块 → 整页方框流 LaidDoc（Phase-12 W0 垂直切片）。
//!
//! 覆盖段落/标题/列表/表格/代码/公式/图片占位/引用/分隔线/HTML·Raw 源码框；块间距与
//! 行盒/折行/列宽沿用现行 `Typography` 与 `preview::table::layout_widths` 口径。
//! W1 补齐完整块环节（callout 卡片、脚注/链接热点、HTML/公式/图表/图片真实渲染等）。

use std::cell::RefCell;

use aimio_richtext::meta::{DocMeta, image_object_meta};
use aimio_richtext::{
    Align, Block, BlockId, BlockKind, InlineObject, OBJECT_CHAR, PlacePath, RichDoc, RichText,
};
use cpui::{Color, Font, FontSystem, FontWeight, Rect};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::typography::Typography;

use super::blocks::{
    layout_callout, layout_fallback_source, layout_frontmatter_summary, layout_math, layout_mermaid,
};
use super::blocks_table::{layout_list, layout_table};
use super::code::layout_code;
use super::images::{
    layout_image, layout_image_placeholder, layout_image_source, layout_paragraph_with_images,
};
use super::inline::{self, InlineLayout, Leaf};
use super::inline_query;
use super::types::{DisplayOptions, Item, LaidBlock, LaidDoc, LaidLine, ScrollRegion, Span};

pub(crate) fn layout_doc(
    doc: &RichDoc,
    style: &ReadingStyle,
    fonts: &FontSystem,
    width: f32,
    options: DisplayOptions,
) -> LaidDoc {
    super::cache::LayoutCache::default().layout(doc, style, fonts, width, options)
}

pub(super) struct Ctx<'a> {
    pub(super) style: &'a ReadingStyle,
    pub(super) fonts: &'a FontSystem,
    pub(super) width: f32,
    pub(super) options: DisplayOptions,
    pub(super) meta: &'a DocMeta,
    pub(super) math: &'a RefCell<crate::preview::math::MathCache>,
    pub(super) html: &'a RefCell<crate::preview::html::HtmlCache>,
    pub(super) mermaid: &'a RefCell<crate::preview::mermaid::MermaidCache>,
    pub(super) highlight: &'a RefCell<crate::preview::highlight::HighlightCache>,
    pub(super) base_path: Option<&'a std::path::Path>,
    pub(super) scale_factor: f32,
    pub(super) images: &'a RefCell<super::types::LayoutImageCache>,
    pub(super) remote: &'a RefCell<super::types::LayoutRemoteCache>,
    /// 本轮排版遇到的远程图片（url, 所需解码像素宽），由宿主触发下载。
    pub(super) remote_wanted: &'a RefCell<Vec<(String, u32)>>,
    pub(super) ui: &'a super::types::UiState,
    /// 模型源码镜像（仅用于估算任务标记等原文偏移，不解析 AST）。
    pub(super) source: &'a str,
}

#[derive(Clone, Copy)]
pub(super) struct BlockEnv {
    pub(super) quote_depth: usize,
    pub(super) list_depth: usize,
    pub(super) task_done: bool,
    pub(super) first_doc: bool,
    pub(super) editing: bool,
    pub(super) align: cpui::Align,
}

impl BlockEnv {
    pub(super) fn top(index: usize, options: DisplayOptions, align: cpui::Align) -> Self {
        Self {
            quote_depth: 0,
            list_depth: 0,
            task_done: false,
            first_doc: index == 0,
            editing: options.editing,
            align,
        }
    }
}

/// 顶层单块排版（坐标为块内坐标：从块左上角起）。
pub(super) fn layout_block_top(ctx: &Ctx<'_>, block: &Block, env: BlockEnv) -> LaidBlock {
    let mut out = BuiltBlock::new(block.id);
    let height = layout_block_into(ctx, &mut out, block, &[], 0.0, 0.0, ctx.width, env);
    let scroll_x = ctx.ui.of(block.id).scroll_x as f32;
    super::scroll_clip::apply(&mut out.items, &out.scrolls, scroll_x, ctx.fonts);
    super::scroll_clip::apply_leaves(&mut out.leaves, &out.scrolls, scroll_x);
    out.finish(height)
}

pub(super) struct BuiltBlock {
    pub(super) id: BlockId,
    pub(super) items: Vec<Item>,
    pub(super) text: String,
    pub(super) spans: Vec<Span>,
    pub(super) lines: Vec<LaidLine>,
    pub(super) leaves: Vec<super::types::LeafBox>,
    pub(super) anchors: Vec<(String, f32)>,
    pub(super) scrolls: Vec<ScrollRegion>,
}

impl BuiltBlock {
    pub(super) fn new(id: BlockId) -> Self {
        Self {
            id,
            items: Vec::new(),
            text: String::new(),
            spans: Vec::new(),
            lines: Vec::new(),
            leaves: Vec::new(),
            anchors: Vec::new(),
            scrolls: Vec::new(),
        }
    }

    pub(super) fn finish(self, height: f32) -> LaidBlock {
        LaidBlock {
            id: self.id,
            height: height.max(0.0),
            items: self.items,
            text: self.text,
            spans: self.spans,
            lines: self.lines,
            leaves: self.leaves,
            anchors: self.anchors,
            scrolls: self.scrolls,
        }
    }

    /// 追加一个叶子的文字/行几何（不生成绘制项；绘制项由 `append_inline` 生成）。
    pub(super) fn push_inline(
        &mut self,
        fonts: &FontSystem,
        origin_x: f32,
        origin_y: f32,
        inline: &InlineLayout,
    ) {
        if !self.text.is_empty() && !inline.text.is_empty() {
            self.text.push('\n');
        }
        let base = self.text.len();
        self.text.push_str(&inline.text);
        for span in &inline.spans {
            let mut span = span.clone();
            span.range = span.range.start + base..span.range.end + base;
            self.spans.push(span);
        }
        let first_line = self.lines.len();
        for line in &inline.lines {
            self.lines.push(LaidLine {
                range: line.range.start + base..line.range.end + base,
                left: origin_x + line.x,
                top: origin_y + line.top,
                line_h: inline.line_h,
                baseline_y: origin_y + line.top + inline.baseline,
            });
        }
        if !inline.text.is_empty() {
            let measure = |font: Font, s: &str| fonts.measure(font, s);
            let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
            for line in &self.lines[first_line..] {
                let w =
                    inline::measure_range(&measure, &self.spans, &self.text, line.range.clone());
                x0 = x0.min(line.left);
                x1 = x1.max(line.left + w);
                y0 = y0.min(line.top);
                y1 = y1.max(line.top + line.line_h);
            }
            if x0.is_finite() && y0.is_finite() {
                self.leaves.push(super::types::LeafBox {
                    text: inline.text.clone(),
                    rect: Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)),
                    range: base..base + inline.text.len(),
                });
            }
        }
    }
}

pub(super) fn wrap_path(chain: &[u32], leaf: PlacePath) -> PlacePath {
    let mut path = leaf;
    for &index in chain.iter().rev() {
        path = PlacePath::child(index, path);
    }
    path
}

/// 在指定位置排版一个富文本叶子并把绘制项/文字/行几何追加到 `out`。
#[allow(clippy::too_many_arguments)]
pub(super) fn append_inline(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    rich: &RichText,
    font: Font,
    size: f32,
    color: Color,
    line_h: f32,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    strike_all: bool,
    align: Align,
) -> InlineLayout {
    let path = wrap_path(chain, PlacePath::Text);
    let leaf = Leaf {
        block: out.id,
        path: &path,
        rich,
        meta: ctx.meta,
        math: ctx.math,
        cell: false,
    };
    let laid = inline::layout(
        &leaf, ctx.style, ctx.fonts, font, size, color, line_h, width, strike_all, align,
    );
    let items = inline_query::items(&laid, ctx.fonts, origin_x, origin_y);
    out.items.extend(items);
    out.push_inline(ctx.fonts, origin_x, origin_y, &laid);
    laid
}

pub(super) fn align_from_cpui(align: cpui::Align) -> Align {
    match align {
        cpui::Align::Center => Align::Center,
        cpui::Align::End => Align::Right,
        _ => Align::Left,
    }
}
pub(super) fn is_single_image_text(rich: &RichText) -> bool {
    rich.text.chars().count() == 1
        && rich.text.starts_with(OBJECT_CHAR)
        && rich.runs.iter().any(|run| {
            matches!(
                run.marks.inline,
                Some(InlineObject::Image { .. } | InlineObject::ImageRef { .. })
            )
        })
}
pub(super) fn block_spacing(block: &Block, index: usize, typo: &Typography) -> (f32, f32) {
    let z = typo.body.size / 16.0;
    match &block.kind {
        BlockKind::Heading { level } => {
            let spec = typo.heading_at(*level, index == 0);
            (spec.top, spec.bottom)
        }
        BlockKind::Table { .. } => (22.0 * z, 22.0 * z),
        BlockKind::Blockquote { callout: Some(..) } => (16.0 * z, 24.0 * z),
        BlockKind::Image { .. } => (16.0 * z, 18.0 * z),
        BlockKind::Paragraph if is_single_image_text(&block.text) => (16.0 * z, 18.0 * z),
        _ => (typo.block_gap, typo.block_gap),
    }
}

fn has_inline_image(rich: &RichText, defs: &std::collections::HashMap<String, String>) -> bool {
    rich.runs.iter().any(|run| {
        run.marks
            .inline
            .as_ref()
            .is_some_and(|o| image_object_meta(o, defs).is_some())
    })
}

pub(super) fn linear_color(ctx: &Ctx<'_>, env: BlockEnv) -> Color {
    if env.task_done {
        ctx.style.colors.task_done
    } else if env.quote_depth > 0 {
        ctx.style.colors.caption
    } else {
        ctx.style.colors.text
    }
}

/// 把模型块排入 `out`（返回该块高度；`origin_y` 为块顶相对 `out` 顶的纵向位置）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_block_into(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &Block,
    chain: &[u32],
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let colors = ctx.style.colors;
    let z = typo.body.size / 16.0;
    match &block.kind {
        BlockKind::Paragraph => {
            if is_single_image_text(&block.text) {
                if let Some(meta) =
                    aimio_richtext::meta::image_meta(&block.text, &ctx.meta.definitions)
                {
                    return layout_image(ctx, out, chain, &meta, origin_x, origin_y, width);
                }
                return layout_image_placeholder(ctx, out, block, origin_x, origin_y, width);
            }
            if super::html::has_inline_html_image(&block.text, ctx) {
                return super::html::layout_mixed_paragraph(
                    ctx,
                    out,
                    chain,
                    &block.text,
                    origin_x,
                    origin_y,
                    width,
                    env,
                );
            }
            if has_inline_image(&block.text, &ctx.meta.definitions) {
                return layout_paragraph_with_images(
                    ctx,
                    out,
                    chain,
                    &block.text,
                    origin_x,
                    origin_y,
                    width,
                    env,
                );
            }
            let body = typo.body;
            // 含行内公式的段落：预览走 math::inline，正文基准字号取 math.inline_size。
            let size = if inline::has_inline_math(&block.text) {
                typo.math.inline_size
            } else {
                body.size
            };
            let font = Font::ui(size);
            let color = linear_color(ctx, env);
            let items_before = out.items.len();
            let laid = append_inline(
                ctx,
                out,
                chain,
                &block.text,
                font,
                size,
                color,
                body.line_height,
                origin_x,
                origin_y,
                width,
                env.task_done,
                align_from_cpui(env.align),
            );
            if inline::has_inline_math(&block.text) {
                super::math_inline::paragraph_fallback_a11y(
                    ctx,
                    out,
                    items_before,
                    block,
                    Rect::new(origin_x, origin_y, width, laid.height),
                );
            }
            laid.height
        }
        BlockKind::Heading { level } => {
            let spec = typo.heading_at(*level, env.first_doc);
            let font = Font::ui(spec.size).weight(FontWeight(typo.heading_weight));
            let color = linear_color(ctx, env);
            let laid = append_inline(
                ctx,
                out,
                chain,
                &block.text,
                font,
                spec.size,
                color,
                spec.line_height,
                origin_x,
                origin_y,
                width,
                env.task_done,
                align_from_cpui(env.align),
            );
            laid.height
        }
        BlockKind::CodeBlock { lang } => {
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
            {
                layout_mermaid(ctx, out, chain, &block.text.text, origin_x, origin_y, width)
            } else {
                layout_code(
                    ctx,
                    out,
                    chain,
                    block,
                    origin_x,
                    origin_y,
                    width,
                    env,
                    lang.as_deref(),
                )
            }
        }
        BlockKind::MathBlock { tex } => {
            layout_math(ctx, out, chain, tex, origin_x, origin_y, width, env)
        }
        BlockKind::Image { source } => {
            if let Some(meta) =
                aimio_richtext::meta::image_source_meta(source, &ctx.meta.definitions)
            {
                layout_image(ctx, out, chain, &meta, origin_x, origin_y, width)
            } else {
                layout_image_source(ctx, out, chain, source, origin_x, origin_y, width)
            }
        }
        BlockKind::Table {
            align,
            header,
            rows,
        } => layout_table(
            ctx, out, chain, align, header, rows, origin_x, origin_y, width, env,
        ),
        BlockKind::List { ordered, start } => layout_list(
            ctx, out, chain, *ordered, *start, block, origin_x, origin_y, width, env,
        ),
        BlockKind::Blockquote {
            callout: Some(head),
        } => layout_callout(ctx, out, chain, head, block, origin_x, origin_y, width, env),
        BlockKind::Blockquote { callout: None } => {
            layout_quote(ctx, out, chain, block, origin_x, origin_y, width, env)
        }
        BlockKind::FootnoteDefinition { identifier, .. } => {
            let info = ctx
                .meta
                .footnote_numbers
                .get(identifier)
                .copied()
                .map(|number| {
                    let backlinks = ctx
                        .meta
                        .footnote_backlinks
                        .get(&number)
                        .copied()
                        .unwrap_or(0);
                    (number, backlinks)
                });
            let marker_w = 36.0 * z;
            let marker_h = if let Some((number, backlinks)) = info {
                let font = Font::ui(12.0 * z);
                let baseline =
                    origin_y + inline::baseline_in(&ctx.fonts.metrics(font), typo.body.line_height);
                let mut x = origin_x;
                let mut marker_text = String::new();
                let mut push = |text: String, link: Option<String>| {
                    let w = ctx.fonts.measure(font, &text);
                    if let Some(url) = link {
                        out.items.push(Item::Link {
                            rect: Rect::new(x, origin_y, w, typo.body.line_height),
                            url,
                            label: text.clone(),
                            underline_y: baseline - origin_y
                                + (ctx.fonts.metrics(font).descent * 0.4).max(1.0),
                            thickness: (font.size / 14.0).max(1.0),
                            color: colors.link,
                        });
                    }
                    marker_text.push_str(&text);
                    out.items.push(Item::Text {
                        x,
                        baseline_y: baseline,
                        text,
                        font,
                        color: colors.link,
                    });
                    x += w;
                };
                push(number.to_string(), None);
                for index in 0..backlinks {
                    push(" ".to_owned(), None);
                    push(
                        "↩".to_owned(),
                        Some(format!(
                            "{}{number}/{index}",
                            crate::preview::footnote::FOOTNOTE_REF_PREFIX
                        )),
                    );
                }
                out.items.push(Item::Label {
                    rect: Rect::new(origin_x, origin_y, marker_w, typo.body.line_height),
                    text: marker_text,
                });
                typo.body.line_height
            } else {
                0.0
            };
            let indent = if info.is_some() { marker_w } else { 0.0 };
            let mut y = origin_y;
            for (i, child) in block.children.iter().enumerate() {
                if i > 0 {
                    y += typo.block_gap;
                }
                let mut child_chain = chain.to_vec();
                child_chain.push(i as u32);
                let h = layout_block_into(
                    ctx,
                    out,
                    child,
                    &child_chain,
                    origin_x + indent,
                    y,
                    (width - indent).max(1.0),
                    env,
                );
                y += h;
            }
            (y - origin_y).max(marker_h)
        }
        BlockKind::Frontmatter { raw } => {
            if env.editing {
                layout_fallback_source(ctx, out, chain, raw, origin_x, origin_y, width)
            } else {
                layout_frontmatter_summary(ctx, out, chain, raw, origin_x, origin_y, width)
            }
        }
        BlockKind::HtmlBlock { raw } => {
            super::html::layout_html(ctx, out, chain, raw, origin_x, origin_y, width)
        }
        BlockKind::Raw { raw } => {
            layout_fallback_source(ctx, out, chain, raw, origin_x, origin_y, width)
        }
        BlockKind::ListItem { checked } => {
            let mut env = env;
            if *checked == Some(true) {
                env.task_done = true;
            }
            let mut y = origin_y;
            for (i, child) in block.children.iter().enumerate() {
                let mut child_chain = chain.to_vec();
                child_chain.push(i as u32);
                let h = layout_block_into(ctx, out, child, &child_chain, origin_x, y, width, env);
                y += h;
            }
            (y - origin_y).max(typo.body.line_height)
        }
        BlockKind::ThematicBreak => {
            let height = 25.0 * z;
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, origin_y + 12.5 * z, width, 1.0),
                color: colors.divider,
                radius: 0.0,
            });
            height
        }
        BlockKind::Definition { .. } => 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_quote(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    block: &Block,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let indent = typo.quote.bar_width + typo.quote.gap;
    let items_before = out.items.len();
    let mut y = origin_y;
    let mut quote_env = env;
    quote_env.quote_depth += 1;
    for (i, child) in block.children.iter().enumerate() {
        if i > 0 {
            y += typo.block_gap;
        }
        let mut child_chain = chain.to_vec();
        child_chain.push(i as u32);
        let h = layout_block_into(
            ctx,
            out,
            child,
            &child_chain,
            origin_x + indent,
            y,
            (width - indent).max(20.0),
            quote_env,
        );
        y += h;
    }
    let content_h = (y - origin_y).max(typo.body.line_height);
    let bar = Item::Fill {
        rect: Rect::new(origin_x, origin_y, typo.quote.bar_width, content_h),
        color: ctx.style.colors.quote_border,
        radius: typo.quote.bar_width * 0.5,
    };
    out.items.insert(items_before.min(out.items.len()), bar);
    content_h
}
