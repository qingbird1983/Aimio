//! 统一基座排版切片：L1 布局投影（`LayoutGroup`）→ 整页方框流 `LaidDoc`（Phase-12 M3）。
//!
//! 覆盖段落/标题/列表/表格/代码/公式/图片/引用/分隔线/HTML 展开/源码回退；块间距与
//! 行盒/折行/列宽沿用现行 `Typography` 口径；L3 不读取 `RawHtml`/`OBJECT_CHAR`/`HtmlBlock.raw`。

use std::cell::RefCell;

use crate::document::meta::DocMeta;
use crate::document::{BlockId, PlacePath, RichDoc};
use crate::media::MediaEnv;
use crate::ports::{Localizer, TextEngine};
use crate::render::highlight::HighlightCache;
use crate::scene::{Align, Color, FontSpec as Font, Rect};
use crate::semantic::DiagramKind;
use crate::semantic::image::MediaRequest;
use crate::semantic::source::{LayoutBlock, LayoutFamily, LayoutGroup};

use super::blocks::{
    layout_callout, layout_empty_paragraph, layout_fallback_source, layout_frontmatter_block,
    layout_math, layout_quote,
};
use super::blocks_table::layout_list;
use super::code::layout_code;
use super::diagram_card::layout_mermaid_card;
use super::footnote_layout::layout_footnote;
use super::images::layout_image_block;
use super::inline_flat::{FlatInline, flatten_inlines};
use super::layout_flow::{layout_html_group, layout_paragraph};
use super::style::RenderStyle;
use super::table_layout::layout_table;
use super::text::TextEngineExt;
use super::types::{DisplayOptions, Item, LaidBlock, LaidDoc, LaidLine, ScrollRegion, Span};
use super::{inline, source_box};

pub fn layout_doc(
    doc: &RichDoc,
    env: &super::LayoutEnv<'_>,
    viewport: Option<(f32, f32)>,
    ui: &super::types::UiState,
) -> LaidDoc {
    super::cache::LayoutCache::default().layout(doc, env, viewport, ui)
}

pub(super) struct Ctx<'a> {
    pub(super) style: &'a RenderStyle,
    pub(super) engine: &'a dyn TextEngine,
    pub(super) media: &'a MediaEnv<'a>,
    pub(super) localizer: &'a dyn Localizer,
    pub(super) width: f32,
    pub(super) options: DisplayOptions,
    pub(super) meta: &'a DocMeta,
    pub(super) highlight: &'a RefCell<HighlightCache>,
    pub(super) source_cards: &'a RefCell<super::media_card::SourceCardCache>,
    pub(super) base_path: Option<&'a std::path::Path>,
    pub(super) scale_factor: f32,
    pub(super) ui: &'a super::types::UiState,
    /// 模型源码镜像（仅用于任务标记/公式回退无障碍等原文范围，不解析 AST）。
    pub(super) source: &'a str,
}

#[derive(Clone, Copy)]
pub(super) struct BlockEnv {
    pub(super) quote_depth: usize,
    pub(super) list_depth: usize,
    pub(super) task_done: bool,
    pub(super) first_doc: bool,
    pub(super) editing: bool,
    pub(super) align: Align,
}

impl BlockEnv {
    pub(super) fn top(index: usize, options: DisplayOptions, align: Align) -> Self {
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

/// 顶层分组排版（单块或 HTML 展开多块共享一个 `LaidBlock`/`BlockId`）。
pub(super) fn layout_group_top(ctx: &Ctx<'_>, group: &LayoutGroup, env: BlockEnv) -> LaidBlock {
    let mut out = BuiltBlock::new(group.id);
    let height = if group.from_html {
        layout_html_group(
            ctx,
            &mut out,
            &group.blocks,
            group.edit_source.as_deref(),
            env,
        )
    } else {
        let mut y = 0.0;
        for block in &group.blocks {
            y += layout_block_into(ctx, &mut out, block, 0.0, y, ctx.width, env);
        }
        y
    };
    // 编辑态与阅读预览都计算媒体槽按钮几何（预览悬停放大按钮，Q-245）；仅缩略静态模式跳过。
    let height = if ctx.options.editing || !ctx.style.still {
        super::media_card::finish_block_chrome(ctx, &mut out, height)
    } else {
        height
    };
    let scroll_x = ctx.ui.of(group.id).scroll_x as f32;
    super::scroll_clip::apply(&mut out.items, &out.scrolls, scroll_x, ctx.engine);
    super::scroll_clip::apply_leaves(&mut out.leaves, &out.scrolls, scroll_x);
    super::scroll_clip::apply_lines(&mut out.lines, &out.scrolls, scroll_x);
    super::scroll_clip::apply_media(&mut out.media, &out.scrolls, scroll_x);
    super::scroll_clip::apply_chrome(&mut out.chrome, &out.scrolls, scroll_x);
    out.finish(height)
}

/// HTML 块编辑态块级源码（默认折叠，由块级源码按钮在内容下方展开）。
#[derive(Clone)]
pub(super) struct BlockSource {
    pub(super) text: String,
    pub(super) editable: bool,
}

#[derive(Clone)]
pub(super) struct BuiltBlock {
    pub(super) id: BlockId,
    pub(super) items: Vec<Item>,
    pub(super) text: String,
    pub(super) spans: Vec<Span>,
    pub(super) lines: Vec<LaidLine>,
    pub(super) leaves: Vec<super::types::LeafBox>,
    pub(super) anchors: Vec<(String, f32)>,
    pub(super) scrolls: Vec<ScrollRegion>,
    pub(super) media_requests: Vec<MediaRequest>,
    /// 媒体槽（统一媒体域；顺序即块内媒体序号）。
    pub(super) media: Vec<super::types::MediaSlot>,
    /// 块级 HTML 源码（编辑态 HTML 块设置）。
    pub(super) block_source: Option<BlockSource>,
    /// 块级悬停操作胶囊（悬停显隐由场景瞬时消费）。
    pub(super) chrome: Vec<super::types::BlockChrome>,
    /// 代码 / Mermaid 卡片悬停蓝色发丝焦点环（场景按 `block_hover` 瞬时发射）。
    pub(super) hover_ring: Option<super::types::HoverRing>,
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
            media_requests: Vec::new(),
            media: Vec::new(),
            block_source: None,
            chrome: Vec::new(),
            hover_ring: None,
        }
    }

    pub(super) fn finish(self, height: f32) -> LaidBlock {
        LaidBlock {
            id: self.id,
            height: height.max(0.0),
            items: self.items,
            media: self.media,
            block_source: self.block_source.is_some(),
            chrome: self.chrome,
            hover_ring: self.hover_ring,
            text: self.text,
            spans: self.spans,
            lines: self.lines,
            leaves: self.leaves,
            anchors: self.anchors,
            scrolls: self.scrolls,
            media_requests: self.media_requests,
        }
    }

    /// 追加一个叶子的文字/行几何（不生成绘制项；绘制项由 `append_inline_at` 生成）。
    pub(super) fn push_inline(
        &mut self,
        engine: &dyn TextEngine,
        origin_x: f32,
        origin_y: f32,
        inline: &super::inline::InlineLayout,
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
                source_card: false,
                html_table: false,
            });
        }
        if !inline.text.is_empty() && inline.text != "\u{200b}" {
            let measure = |font: Font, s: &str| engine.width(font, s);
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

/// 在指定位置排版一组展平行内原子并把绘制项/文字/行几何追加到 `out`。
#[allow(clippy::too_many_arguments)]
pub(super) fn append_inline_at(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    atoms: &[FlatInline],
    font: Font,
    size: f32,
    color: Color,
    line_h: f32,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    strike_all: bool,
    align: Align,
) -> inline::InlineLayout {
    append_inline_impl(
        ctx, out, path, atoms, font, size, color, line_h, origin_x, origin_y, width, None,
        strike_all, align, None,
    )
}

/// 标题行内排版：显示 Markdown 标记时额外合成 `# ` 前缀。
#[allow(clippy::too_many_arguments)]
pub(super) fn append_heading_inline_at(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    atoms: &[FlatInline],
    font: Font,
    size: f32,
    color: Color,
    line_h: f32,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    strike_all: bool,
    align: Align,
    level: u8,
) -> inline::InlineLayout {
    append_inline_impl(
        ctx,
        out,
        path,
        atoms,
        font,
        size,
        color,
        line_h,
        origin_x,
        origin_y,
        width,
        None,
        strike_all,
        align,
        Some(level),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn append_inline_impl(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    atoms: &[FlatInline],
    font: Font,
    size: f32,
    color: Color,
    line_h: f32,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    first_line_width: Option<f32>,
    strike_all: bool,
    align: Align,
    heading_level: Option<u8>,
) -> inline::InlineLayout {
    let smart_caret = (ctx.options.mark_visibility == crate::typeset::types::MarkVisibility::Smart)
        .then(|| ctx.ui.of(out.id).caret)
        .flatten();
    let leaf = inline::Leaf {
        block: out.id,
        path,
        atoms,
        media: ctx.media,
        cell: false,
        mark_visibility: ctx.options.mark_visibility,
        caret: smart_caret.as_ref(),
        heading_level,
    };
    let laid = inline::layout(
        &leaf,
        ctx.style,
        ctx.engine,
        font,
        size,
        color,
        line_h,
        width,
        first_line_width,
        strike_all,
        align,
        ctx.options.editing,
    );
    let items = super::inline_query::items(&laid, ctx.engine, origin_x, origin_y, out.id);
    out.items.extend(items);
    out.push_inline(ctx.engine, origin_x, origin_y, &laid);
    laid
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

/// 把 L1 投影块排入 `out`（返回该块高度；`origin_y` 为块顶相对 `out` 顶的纵向位置）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_block_into(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let colors = ctx.style.colors;
    let z = typo.z();
    if env.editing
        && let Some(height) =
            source_box::layout_editing_block(ctx, out, block, env, origin_x, origin_y, width)
    {
        return height;
    }
    match &block.family {
        LayoutFamily::Paragraph => {
            layout_paragraph(ctx, out, block, origin_x, origin_y, width, env)
        }
        LayoutFamily::EmptyParagraph => {
            layout_empty_paragraph(ctx, out, block, origin_x, origin_y, width, env)
        }
        LayoutFamily::Heading { level } => {
            let spec = typo.heading_at(*level, env.first_doc);
            let atoms = flatten_inlines(&block.inlines);
            let font = Font::ui(spec.size).weight(typo.heading_weight);
            let color = linear_color(ctx, env);
            let align = block.align.unwrap_or(env.align);
            let laid = append_heading_inline_at(
                ctx,
                out,
                &block.path,
                &atoms,
                font,
                spec.size,
                color,
                spec.line_height,
                origin_x,
                origin_y,
                width,
                env.task_done,
                align,
                *level,
            );
            laid.height
        }
        LayoutFamily::CodeBlock { lang, source } => {
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid"))
            {
                layout_mermaid_card(
                    ctx,
                    out,
                    &block.path,
                    source,
                    origin_x,
                    origin_y,
                    width,
                    env.editing,
                )
            } else {
                layout_code(
                    ctx,
                    out,
                    &block.path,
                    source,
                    origin_x,
                    origin_y,
                    width,
                    env,
                    lang.as_deref(),
                )
            }
        }
        LayoutFamily::MathBlock { tex } => {
            layout_math(ctx, out, &block.path, tex, origin_x, origin_y, width, env)
        }
        LayoutFamily::Diagram { kind, source } => match kind {
            DiagramKind::Mermaid => layout_mermaid_card(
                ctx,
                out,
                &block.path,
                source,
                origin_x,
                origin_y,
                width,
                env.editing,
            ),
        },
        LayoutFamily::ImageBlock(image) => {
            let items_before = out.items.len();
            let height = layout_image_block(
                ctx,
                out,
                &block.path,
                image,
                block.object_anchor,
                block.align.unwrap_or(env.align),
                origin_x,
                origin_y,
                width,
                true,
            );
            // 阅读预览（非编辑）也登记图片媒体槽：悬停放大按钮 + 媒体槽命中（Q-245）；
            // 缩略静态模式（still）与编辑态（source_box 已登记）不重复登记。
            if !env.editing && !ctx.style.still {
                let mut info: Option<(Rect, f32, bool)> = None;
                for item in &out.items[items_before..] {
                    match item {
                        Item::Image { rect, radius, .. } => info = Some((*rect, *radius, true)),
                        Item::A11yImage { rect, .. } if info.is_none() => {
                            info = Some((*rect, 8.0 * super::media_card::z(ctx), false));
                        }
                        _ => {}
                    }
                }
                // 仅已加载可放大的图片登记预览媒体槽（Q-245）；失败/未加载占位不登记，
                // 避免悬停只画 accent 空环却没有任何按钮（审计 45 附录）。
                if let Some((rect, radius, zoomable)) = info
                    && zoomable
                {
                    let mut spec = super::media_card::MediaSpec::new(
                        super::types::MediaKind::Image,
                        rect,
                        rect,
                        radius,
                    );
                    spec.zoomable = zoomable;
                    super::media_card::register_media(ctx, out, spec);
                }
            }
            height
        }
        LayoutFamily::Table(table) => layout_table(ctx, out, table, origin_x, origin_y, width, env),
        LayoutFamily::List { ordered, start } => layout_list(
            ctx, out, block, *ordered, *start, origin_x, origin_y, width, env,
        ),
        LayoutFamily::Blockquote => layout_quote(ctx, out, block, origin_x, origin_y, width, env),
        LayoutFamily::Callout { kind, title, fold } => layout_callout(
            ctx,
            out,
            block,
            *kind,
            title.as_deref(),
            *fold,
            origin_x,
            origin_y,
            width,
            env,
        ),
        LayoutFamily::FootnoteDef { identifier, .. } => {
            layout_footnote(ctx, out, block, identifier, origin_x, origin_y, width, env)
        }
        LayoutFamily::Frontmatter { raw } => {
            layout_frontmatter_block(ctx, out, &block.path, raw, origin_x, origin_y, width)
        }
        LayoutFamily::RawFallback { raw } => {
            layout_fallback_source(ctx, out, &block.path, raw, origin_x, origin_y, width)
        }
        LayoutFamily::ListItem { .. } => {
            let mut y = origin_y;
            for child in &block.children {
                let h = layout_block_into(ctx, out, child, origin_x, y, width, env);
                y += h;
            }
            (y - origin_y).max(typo.body.line_height)
        }
        LayoutFamily::ThematicBreak => {
            let height = 25.0 * z;
            out.items.push(Item::Fill {
                rect: Rect::new(origin_x, origin_y + 12.5 * z, width, 1.0),
                color: colors.divider,
                radius: 0.0,
            });
            height
        }
        LayoutFamily::Definition { .. } => {
            // Q-241·D2：链接引用定义只服务解析与导出，阅读/编辑两态都不渲染
            // （GitHub 口径，定义行不显示；两态几何必须一致——ADR-0023 共享基座；
            // 源码级维护走编辑页源码框）。
            0.0
        }
    }
}
