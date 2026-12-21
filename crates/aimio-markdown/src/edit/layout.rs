//! 编辑页叶布局核心（Phase-12 M4b，自 app `richtext/layout*.rs` 迁入核心并去 cpui）：
//! 按展示项叶身份缓存几何；块内规格/块间距与预览同口径。

use std::rc::Rc;

use crate::document::callout::CalloutKind;
use crate::render::highlight::HighlightCache;
use crate::render::typography::Typography;
use crate::scene::{FontSpec as Font, Rect};
use crate::typeset::text::TextEngineExt;
use crate::typeset::types::Item;

pub use super::inline::{
    Line, OBJECT_PAD, StyleSpan, first_span_index, font_at, hit_line, line_for_offset,
    measure_range, object_label, spans_in_range,
};

use super::code;
use super::display::{DisplayBlock, DisplayKind, SourceKind};
use super::image::{ImageLayoutKind, ImageVisual, LayoutImage};
use super::inline;
use super::{EditEnv, image, items};

/// 源码框/代码块的预览媒体（布局期已向 `MediaProvider` 取好，绘制项直接引用）。
#[derive(Clone)]
pub enum PreviewMedia {
    Math(Rc<crate::ports::MathAsset>),
    Mermaid(Rc<crate::ports::DiagramAsset>),
}

#[derive(Clone)]
pub struct BlockLayout {
    /// 块自身高度（不含块外间距；块间距由 `table::layout_positions` 计算）。
    pub height: f32,
    /// 文本内容顶（行盒顶）相对块顶（代码卡标题栏/源码框内边距/单元格垂直居中）。
    pub top_pad: f32,
    /// 文本左缘相对正文列左（引用/列表/callout/脚注缩进 + 卡片内边距）。
    pub text_x: f32,
    /// 文本/内容可用宽（去缩进与右内边距）。
    pub inner_w: f32,
    /// 文本内容总高（不含 top_pad）。
    pub content_h: f32,
    /// 行盒基准字号（决定基线/字形框，与预览 `inline_text` 的 para_font 一致）。
    pub font_size: f32,
    pub line_h: f32,
    /// 段落基线（行盒内）与字形框（背景矩形用）。
    pub baseline: f32,
    pub glyph_top: f32,
    pub glyph_h: f32,
    /// 展示文本（隐藏态 = `block.text`；显示标记态在模型文本间插入次要色标记字符）。
    /// `spans`/`lines`/高亮均以本文本字节为坐标；模型↔展示偏移经 `markup` 映射。
    pub display_text: String,
    /// 当前布局是否真的插入了标记（`Shown` 且该块有标记）；映射函数据此选择展示/模型坐标。
    pub markup_shown: bool,
    pub spans: Vec<StyleSpan>,
    pub lines: Vec<Line>,
    /// 卡片（代码卡/源码框）：位置相对列左、内容顶；`card_h` 为卡片自身高度。
    pub card: bool,
    pub card_x: f32,
    pub card_w: f32,
    pub card_h: f32,
    /// 代码块行号列（源行数 ≥2）。
    pub code_numbers: bool,
    /// 代码卡标题栏语言 pill / 复制按钮 / 展开 frontmatter 折叠按钮（相对卡片左上）。
    pub chrome_pill: Option<Rect>,
    pub chrome_copy: Option<Rect>,
    pub chrome_fold: Option<Rect>,
    /// 表格单元格：等高后的行高与上下内边距。
    pub cell_h: f32,
    pub cell_pad_y: f32,
    /// 卡片后的预览区（公式/Mermaid/HTML）高度、顶部偏移（相对块顶）。
    pub preview_h: f32,
    pub preview_top: f32,
    pub preview_text: String,
    pub preview_spans: Vec<StyleSpan>,
    pub preview_lines: Vec<Line>,
    pub preview_line_h: f32,
    pub preview_baseline: f32,
    pub preview_glyph_top: f32,
    pub preview_glyph_h: f32,
    /// 独占段落图片/源码框图片预览的显示几何。
    pub image: Option<LayoutImage>,
    /// 公式/Mermaid 预览资产。
    pub preview_media: Option<PreviewMedia>,
    /// 选区/查找高亮之下的装饰绘制项（卡片底/标题栏/胶囊/行号/标记/分隔线；块内坐标，
    /// x 相对正文列左、y 相对块顶）。
    pub pre_items: Vec<Item>,
    /// 行内主文本与预览绘制项（块内坐标）。
    pub items: Vec<Item>,
    /// 最近一次布局是否处于复制反馈态。
    pub copied: bool,
}

pub struct CachedLayout {
    pub rev: u64,
    pub width: f32,
    /// 多列宽（表格单元格列宽；其余 0）：列宽随内容权重变化时失效。
    pub cell_w: f32,
    /// 图片加载态戳记（未变则复用布局）。
    pub image_stamp: u64,
    /// 复制反馈态（影响代码卡复制按钮图标/底色）。
    pub copied: bool,
    /// 源码标记显隐（设置开关变化时该块重排）。
    pub mark_visibility: super::MarkVisibility,
    /// 大文档降级下的占位估算布局（滚入视口后替换为真实布局）。
    pub estimated: bool,
    pub layout: BlockLayout,
}

/// 预览同口径的基础缩进（相对正文列左）：引用层 + 列表层 + callout/脚注额外左缩进。
pub fn base_x(block: &DisplayBlock, typo: &Typography) -> f32 {
    let z = typo.body.size / 16.0;
    block.quote_depth as f32 * (typo.quote.bar_width + typo.quote.gap)
        + block.list_depth as f32 * typo.list.indent
        + block.extra_left * z
}

/// 不依赖字体的空白版式（大文档估算占位用）。
pub fn blank_layout(size: f32, line_h: f32) -> BlockLayout {
    BlockLayout {
        height: 0.0,
        top_pad: 0.0,
        text_x: 0.0,
        inner_w: 0.0,
        content_h: 0.0,
        font_size: size,
        line_h,
        baseline: line_h * 0.5,
        glyph_top: 0.0,
        glyph_h: 0.0,
        display_text: String::new(),
        markup_shown: false,
        spans: Vec::new(),
        lines: Vec::new(),
        card: false,
        card_x: 0.0,
        card_w: 0.0,
        card_h: 0.0,
        code_numbers: false,
        chrome_pill: None,
        chrome_copy: None,
        chrome_fold: None,
        cell_h: 0.0,
        cell_pad_y: 0.0,
        preview_h: 0.0,
        preview_top: 0.0,
        preview_text: String::new(),
        preview_spans: Vec::new(),
        preview_lines: Vec::new(),
        preview_line_h: 0.0,
        preview_baseline: 0.0,
        preview_glyph_top: 0.0,
        preview_glyph_h: 0.0,
        image: None,
        preview_media: None,
        pre_items: Vec::new(),
        items: Vec::new(),
        copied: false,
    }
}

/// 与预览 `inline_text` 同口径的空白版式（行盒基线/字形高度按 `Font::ui(size)` 计算）。
pub fn base_layout(env: &EditEnv<'_>, size: f32, line_h: f32) -> BlockLayout {
    let metrics = env.engine.font_metrics(Font::ui(size));
    let mut layout = blank_layout(size, line_h);
    layout.glyph_h = (metrics.ascent + metrics.descent).ceil();
    layout.baseline = inline::baseline_in(&metrics, line_h);
    layout.glyph_top = (line_h - layout.glyph_h) * 0.5;
    layout
}

/// 行内叶统一排版：模型 spans →（显示标记态）插入次要色标记 → 展示文本折行。
#[allow(clippy::too_many_arguments)]
fn inline_block_layout(
    env: &EditEnv<'_>,
    block: &DisplayBlock,
    font: Font,
    size: f32,
    base_color: crate::scene::Color,
    strike_all: bool,
    width: f32,
    line_h: f32,
) -> (String, Vec<StyleSpan>, Vec<Line>) {
    let spans = inline::text_spans(
        env.engine,
        block,
        font,
        size,
        base_color,
        env.typo(),
        env.colors(),
        strike_all,
    );
    let (text, spans) = if env.mark_visibility == super::MarkVisibility::Shown {
        let (own, xh) = inline::font_box(env.engine, font);
        super::markup::decorate(block, &spans, font, env.colors().caption, own, xh)
    } else {
        (block.text.clone(), spans)
    };
    let lines = inline::wrap_text(env.engine, &text, &spans, width, line_h);
    (text, spans, lines)
}

/// 单个展示项叶的排版（几何 + 绘制项）。表格单元格的绘制项在表格等高后生成。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_block(
    env: &EditEnv<'_>,
    highlight: &mut HighlightCache,
    block: &DisplayBlock,
    cell: Option<(f32, f32)>,
    image_visual: Option<&ImageVisual>,
    copied: bool,
) -> BlockLayout {
    let typo = env.typo();
    let colors = env.colors();
    let z = typo.body.size / 16.0;
    let base = base_x(block, typo);
    let right_pad = block.extra_right * z;
    let avail = (env.width - base - right_pad).max(20.0);
    let text_color = if block.task_done {
        colors.task_done
    } else if block.quote_depth > 0 {
        colors.caption
    } else {
        colors.text
    };
    let strike_all = block.task_done;
    let mut layout = match block.kind {
        DisplayKind::Paragraph => {
            if let Some(meta) = &block.image {
                let visual = image_visual.cloned().unwrap_or(ImageVisual::Pending);
                let geo = image::image_geometry(
                    visual,
                    base,
                    base + avail,
                    &meta.alt,
                    env.engine,
                    typo,
                    colors,
                );
                let body = typo.body;
                let spans = inline::text_spans(
                    env.engine,
                    block,
                    Font::ui(body.size),
                    body.size,
                    text_color,
                    typo,
                    colors,
                    strike_all,
                );
                let lines = vec![Line {
                    range: 0..block.text.len(),
                    top: 0.0,
                    x: 0.0,
                    source_line: 0,
                }];
                let mut layout = base_layout(env, body.size, body.line_height);
                layout.height = geo.total_h;
                layout.content_h = geo.total_h;
                layout.text_x = base;
                layout.inner_w = avail;
                layout.spans = spans;
                layout.lines = lines;
                layout.image = Some(geo.image);
                layout
            } else {
                let body = typo.body;
                let font = Font::ui(body.size);
                let (text, spans, lines) = inline_block_layout(
                    env,
                    block,
                    font,
                    body.size,
                    text_color,
                    strike_all,
                    avail,
                    body.line_height,
                );
                let mut layout = base_layout(env, body.size, body.line_height);
                layout.content_h = lines.len().max(1) as f32 * body.line_height;
                layout.height = layout.content_h;
                layout.text_x = base;
                layout.inner_w = avail;
                layout.display_text = text;
                layout.spans = spans;
                layout.lines = lines;
                layout
            }
        }
        DisplayKind::Heading(level) => {
            let spec = typo.heading_at(level.clamp(1, 6), block.first_doc);
            let font = Font::ui(spec.size).weight(typo.heading_weight);
            let (text, spans, lines) = inline_block_layout(
                env,
                block,
                font,
                spec.size,
                text_color,
                strike_all,
                avail,
                spec.line_height,
            );
            let mut layout = base_layout(env, spec.size, spec.line_height);
            layout.content_h = lines.len().max(1) as f32 * spec.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.display_text = text;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::Code => code::layout_code(env, highlight, block, base, avail),
        DisplayKind::Source(kind) => {
            code::layout_source(env, block, kind, base, avail, image_visual)
        }
        DisplayKind::TableCell => {
            let (cell_x, cell_w) = cell.unwrap_or((base, avail));
            let spec = typo.table;
            let pad_x = spec.pad_x;
            let mut font = Font::ui(spec.size);
            if block.table.as_ref().is_some_and(|meta| meta.header) {
                font = font.weight(typo.table_header_weight);
            }
            let inner_w = (cell_w - pad_x * 2.0).max(1.0);
            let (text, spans, mut lines) = inline_block_layout(
                env,
                block,
                font,
                spec.size,
                text_color,
                strike_all,
                inner_w,
                spec.line_height,
            );
            if let Some(meta) = &block.table {
                let measure = |font: Font, text: &str| env.engine.width(font, text);
                inline::align_lines(&measure, &mut lines, &spans, &text, inner_w, meta.align);
            }
            let mut layout = base_layout(env, spec.size, spec.line_height);
            layout.content_h = lines.len().max(1) as f32 * spec.line_height;
            layout.height = layout.content_h + spec.pad_y * 2.0;
            layout.cell_h = layout.height;
            layout.cell_pad_y = spec.pad_y;
            layout.top_pad = spec.pad_y;
            layout.card_x = cell_x;
            layout.card_w = cell_w;
            layout.text_x = cell_x + pad_x;
            layout.inner_w = inner_w;
            layout.display_text = text;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::CalloutHead => {
            let kind = block.callout_kind.unwrap_or(CalloutKind::Note);
            let tone = crate::render::colors::callout_tone(kind, colors.is_dark);
            let body = typo.body;
            let font = Font::ui(body.size).weight(typo.bold_weight);
            let (text, spans, lines) = inline_block_layout(
                env,
                block,
                font,
                body.size,
                tone.ink,
                false,
                avail,
                body.line_height,
            );
            let mut layout = base_layout(env, body.size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.display_text = text;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::FootnoteHead => {
            let body = typo.body;
            let size = 12.0 * z;
            let font = Font::ui(size);
            let inner_w = 36.0 * z;
            let (text, spans, lines) = inline_block_layout(
                env,
                block,
                font,
                size,
                colors.link,
                false,
                inner_w,
                body.line_height,
            );
            let mut layout = base_layout(env, size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = inner_w;
            layout.display_text = text;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::Frontmatter => {
            let body = typo.body;
            let font = Font::ui(body.size);
            let (text, spans, lines) = inline_block_layout(
                env,
                block,
                font,
                body.size,
                colors.caption,
                false,
                avail,
                body.line_height,
            );
            let mut layout = base_layout(env, body.size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base + 40.0 * z;
            layout.inner_w = (avail - 40.0 * z).max(1.0);
            layout.display_text = text;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::Raw => {
            let body = typo.body;
            let font = Font::ui(body.size);
            let (text, spans, lines) = inline_block_layout(
                env,
                block,
                font,
                body.size,
                text_color,
                strike_all,
                avail,
                body.line_height,
            );
            let mut layout = base_layout(env, body.size, body.line_height);
            layout.content_h = lines.len().max(1) as f32 * body.line_height;
            layout.height = layout.content_h;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.display_text = text;
            layout.spans = spans;
            layout.lines = lines;
            layout
        }
        DisplayKind::ThematicBreak => {
            let body = typo.body;
            let height = 25.0 * z;
            let mut layout = base_layout(env, body.size, height);
            layout.height = height;
            layout.text_x = base;
            layout.inner_w = avail;
            layout.top_pad = 12.5 * z;
            layout
        }
    };
    if layout.display_text.is_empty() && !block.text.is_empty() {
        // 代码卡/源码框/独占图片题注的行内坐标直接按模型文本排版（不叠标记）。
        layout.display_text = block.text.clone();
    }
    layout.markup_shown =
        env.mark_visibility == super::MarkVisibility::Shown && !block.markup.is_empty();
    layout.copied = copied;
    if !matches!(block.kind, DisplayKind::TableCell) {
        items::emit_block(env, block, &mut layout);
    }
    layout
}

/// 图片预览需要的源码路径解析辅助（供字符度量等小工具复用）。
#[allow(dead_code)]
pub(crate) fn _layout_kind_hint(kind: ImageLayoutKind, kind2: SourceKind, _: &dyn Fn() -> Rect) {
    let _ = (kind, kind2);
}
