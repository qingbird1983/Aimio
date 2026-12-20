//! 统一基座排版切片：RichDoc 顶层块 → 整页方框流 LaidDoc（Phase-12 W0 垂直切片）。
//!
//! 覆盖段落/标题/列表/表格/代码/公式/图片占位/引用/分隔线/HTML·Raw 源码框；块间距与
//! 行盒/折行/列宽沿用现行 `Typography` 与 `preview::table::layout_widths` 口径。
//! W1 补齐完整块环节（callout 卡片、脚注/链接热点、HTML/公式/图表/图片真实渲染等）。

use aimio_richtext::{
    Align, Block, BlockId, BlockKind, InlineObject, OBJECT_CHAR, PlacePath, RichDoc, RichText,
};
use cpui::{Color, Font, FontSystem, FontWeight, Rect};

use crate::preview::document_theme::ReadingStyle;
use crate::preview::typography::Typography;

use super::blocks::{
    layout_code, layout_fallback_source, layout_image_placeholder, layout_image_source,
    layout_list, layout_math, layout_table,
};
use super::inline::{self, InlineLayout, Leaf};
use super::inline_query;
use super::types::{
    DisplayKey, DisplayOptions, Item, LaidBlock, LaidDoc, LaidLine, ScrollRegion, Span,
};

pub(crate) fn layout_doc(
    doc: &RichDoc,
    style: &ReadingStyle,
    fonts: &FontSystem,
    width: f32,
    options: DisplayOptions,
) -> LaidDoc {
    let ctx = Ctx {
        style,
        fonts,
        width: width.max(1.0),
        options,
    };
    let mut blocks: Vec<LaidBlock> = Vec::new();
    let mut tops: Vec<f32> = Vec::new();
    let mut running_y = 0.0f32;
    let mut previous_after = 0.0f32;
    let mut visible_index = 0usize;
    for (index, block) in doc.blocks.iter().enumerate() {
        if matches!(block.kind, BlockKind::Definition { .. }) {
            continue;
        }
        let (before, after) = block_spacing(block, index, &style.typo);
        let gap = if visible_index == 0 {
            0.0
        } else {
            previous_after.max(before)
        };
        let top = running_y + gap;
        let mut out = BuiltBlock::new(block.id);
        let env = BlockEnv {
            quote_depth: 0,
            list_depth: 0,
            task_done: false,
            first_doc: index == 0,
            editing: options.editing,
        };
        let height = layout_block_into(&ctx, &mut out, block, &[], 0.0, top, ctx.width, env);
        let laid = out.finish(height);
        tops.push(top);
        running_y = top + laid.height;
        blocks.push(laid);
        previous_after = after;
        visible_index += 1;
    }
    LaidDoc {
        blocks,
        tops,
        total_height: running_y,
        key: DisplayKey::new(ctx.width, style, options),
    }
}

pub(super) struct Ctx<'a> {
    pub(super) style: &'a ReadingStyle,
    pub(super) fonts: &'a FontSystem,
    pub(super) width: f32,
    pub(super) options: DisplayOptions,
}

#[derive(Clone, Copy)]
pub(super) struct BlockEnv {
    pub(super) quote_depth: usize,
    pub(super) list_depth: usize,
    pub(super) task_done: bool,
    pub(super) first_doc: bool,
    pub(super) editing: bool,
}

pub(super) struct BuiltBlock {
    pub(super) id: BlockId,
    pub(super) items: Vec<Item>,
    pub(super) text: String,
    pub(super) spans: Vec<Span>,
    pub(super) lines: Vec<LaidLine>,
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
            anchors: Vec::new(),
            scrolls: Vec::new(),
        }
    }

    fn finish(self, height: f32) -> LaidBlock {
        LaidBlock {
            id: self.id,
            height: height.max(1.0),
            items: self.items,
            text: self.text,
            spans: self.spans,
            lines: self.lines,
            anchors: self.anchors,
            scrolls: self.scrolls,
        }
    }

    /// 追加一个叶子的文字/行几何（不生成绘制项；绘制项由 `append_inline` 生成）。
    pub(super) fn push_inline(&mut self, origin_x: f32, origin_y: f32, inline: &InlineLayout) {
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
        for line in &inline.lines {
            self.lines.push(LaidLine {
                range: line.range.start + base..line.range.end + base,
                left: origin_x + line.x,
                top: origin_y + line.top,
                line_h: inline.line_h,
                baseline_y: origin_y + line.top + inline.baseline,
            });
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
    };
    let laid = inline::layout(
        &leaf, ctx.style, ctx.fonts, font, size, color, line_h, width, strike_all, align,
    );
    let items = inline_query::items(&laid, ctx.fonts, origin_x, origin_y);
    out.items.extend(items);
    out.push_inline(origin_x, origin_y, &laid);
    laid
}

pub(super) fn align_of(style: &ReadingStyle) -> Align {
    match style.block_align {
        cpui::Align::Center => Align::Center,
        cpui::Align::End => Align::Right,
        _ => Align::Left,
    }
}

fn is_single_image_text(rich: &RichText) -> bool {
    if rich.text.chars().count() != 1 || !rich.text.starts_with(OBJECT_CHAR) {
        return false;
    }
    rich.runs.iter().any(|run| {
        matches!(
            run.marks.inline,
            Some(InlineObject::Image { .. } | InlineObject::ImageRef { .. })
        )
    })
}

fn block_spacing(block: &Block, index: usize, typo: &Typography) -> (f32, f32) {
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
                return layout_image_placeholder(ctx, out, block, origin_x, origin_y, width);
            }
            let body = typo.body;
            let font = Font::ui(body.size);
            let color = linear_color(ctx, env);
            let laid = append_inline(
                ctx,
                out,
                chain,
                &block.text,
                font,
                body.size,
                color,
                body.line_height,
                origin_x,
                origin_y,
                width,
                env.task_done,
                align_of(ctx.style),
            );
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
                align_of(ctx.style),
            );
            laid.height
        }
        BlockKind::CodeBlock { lang } => layout_code(
            ctx,
            out,
            chain,
            block,
            origin_x,
            origin_y,
            width,
            env,
            lang.as_deref(),
        ),
        BlockKind::MathBlock { tex } => {
            layout_math(ctx, out, chain, tex, origin_x, origin_y, width, env)
        }
        BlockKind::Image { source } => {
            layout_image_source(ctx, out, chain, source, origin_x, origin_y, width)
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
        BlockKind::Blockquote { callout } => layout_quote(
            ctx,
            out,
            chain,
            callout.is_some(),
            block,
            origin_x,
            origin_y,
            width,
            env,
        ),
        BlockKind::FootnoteDefinition { identifier, .. } => {
            let font = Font::ui(typo.body.size * 0.72);
            let head = format!("{identifier}.");
            out.items.push(Item::Text {
                x: origin_x,
                baseline_y: origin_y + typo.body.line_height * 0.5 + font.size * 0.35,
                text: head,
                font,
                color: colors.link,
            });
            let indent = 20.0 * z;
            let mut y = origin_y;
            for (i, child) in block.children.iter().enumerate() {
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
            (y - origin_y).max(typo.body.line_height)
        }
        BlockKind::Frontmatter { raw } | BlockKind::HtmlBlock { raw } | BlockKind::Raw { raw } => {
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
    callout: bool,
    block: &Block,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let indent = if callout {
        16.0 * z
    } else {
        typo.quote.bar_width + typo.quote.gap
    };
    let items_before = out.items.len();
    let mut y = origin_y;
    let mut quote_env = env;
    quote_env.quote_depth += 1;
    for (i, child) in block.children.iter().enumerate() {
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
    let bar = if callout {
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, indent, content_h),
            color: ctx.style.colors.quote_border,
            radius: 2.0,
        }
    } else {
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, typo.quote.bar_width, content_h),
            color: ctx.style.colors.quote_border,
            radius: typo.quote.bar_width * 0.5,
        }
    };
    out.items.insert(items_before.min(out.items.len()), bar);
    content_h
}
