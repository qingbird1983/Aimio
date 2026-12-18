//! 代码块环节（Phase-3 W1；Phase-6 W1 改 ArcMD 静态阅读态卡片）：
//! 自研词法高亮 + 胶囊标题栏（语言 / 折行 / 复制）+ 行号。
//!
//! 非代码块环节（math / mermaid / html）继续用 [`render_fallback`] 的纯源码卡片。
//! 折行↔横滚与复制成功态按块记在 [`CodeSession`]（会话内，不改配置 schema）。

use aimio_i18n::t;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

use cpui::{FontWeight, IconName, Rect, Ui};

use crate::preview::document_theme::{CodeSpec, ReadingStyle, SyntaxColors};
use crate::preview::highlight::{HighlightCache, Token, TokenKind, language_label, resolve_fence};
use crate::preview::inline_text;

/// 复制成功态的保持时间（ArcMD pill：1500ms）。
const COPY_FEEDBACK: Duration = Duration::from_millis(1500);
/// 会话内记忆的代码块上限（超出时清空重收；极端会话场景）。
const MAX_BLOCKS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct BlockKey {
    /// 内容哈希（lang + value；与高亮缓存键共用一次计算，审计 13·32）。不含块起始
    /// 偏移：编辑代码块上方任意一行会把其后所有块的键集体平移失配，折行开关与
    /// 复制反馈全部静默重置（审计 13·34）——同文档内 (lang, value) 唯一性足够。
    content_hash: u64,
    /// 测量行宽时的字号：阅读字号改了旧宽度就失效，不能只按内容复用。
    size_bits: u32,
}

/// 每帧只读的块派生量。随块结果缓存（审计 13·32）：`split` + 逐行 `measure` 是
/// O(块字节)/帧 的重复工作，内容哈希不变就直接复用。
#[derive(Debug, Clone, Copy)]
struct LinesMeta {
    max_line_width: f32,
    show_numbers: bool,
}

struct BlockState {
    wrap: bool,
    copied_until: Option<Duration>,
    last_rect: Option<Rect>,
    lines_meta: LinesMeta,
    /// 按内容缓存的逐行文本：滚动时不再每帧 `split('\n')`。
    source_lines: Rc<Vec<String>>,
    /// 最近使用时刻（秒）。超 [`MAX_BLOCKS`] 时按它逐出最旧，不再整表清空
    /// （审计 13·34：>256 块的文档滚动时折行开关/复制反馈被静默重置）。
    touched: u64,
}

/// 代码块会话状态：折行/复制反馈/命中矩形 + 高亮 spans 缓存。挂在 `App` 上。
#[derive(Default)]
pub(crate) struct CodeSession {
    blocks: HashMap<BlockKey, BlockState>,
    highlights: HighlightCache,
    /// 表格复制按钮的悬停命中与成功态反馈（Phase-6 W3）。
    pub(crate) tables: crate::preview::table::TableSession,
    /// GIF 动画播放状态（Phase-6 W3）。
    pub(crate) gifs: crate::preview::md_image::gif::GifPlayer,
    /// Callout 正文解析缓存（内容哈希键控）。
    pub(crate) callouts: crate::preview::callout::CalloutCache,
    /// HTML 片段解析缓存（内容+亮暗键控）。
    pub(crate) html: crate::preview::html::HtmlCache,
}

/// 文案与状态句柄：`md_view` 递归传它，避免每个函数再多几个参数（兼作渲染会话通道，
/// 携带公式布局缓存）。
pub(crate) struct CodeCtx<'a> {
    pub(crate) session: &'a mut CodeSession,
    pub(crate) math: &'a mut crate::preview::math::MathCache,
    pub(crate) mermaid: &'a mut crate::preview::mermaid::MermaidCache,
    pub(crate) remote: &'a mut crate::preview::md_image::remote::RemoteImages,
    pub(crate) lightbox: &'a mut crate::preview::lightbox::Lightbox,
    /// 当前文档的脚注索引。整篇预览由 `App.footnote_index` 在解析落地时构建一次
    /// （Rc 共享，渲染每帧不再全树重建——审计 13·21）；译文视图的单段索引由
    /// `render_markdown` 按段覆盖（单段树小，构建便宜）。
    pub(crate) footnotes: std::rc::Rc<crate::preview::footnote::FootnoteIndex>,
    /// 缩略渲染预算（正文恒 `None`，审计 16·8）：单个代码块/表格的行数上限。
    /// 首块无条件渲染、行数不受顶层裁剪控制——64KiB 代码块（日志导出/SQL dump）
    /// 会在每张可见卡上全量声明 ~1600 行文本节点。
    pub(crate) max_code_lines: Option<usize>,
    pub(crate) max_table_rows: Option<usize>,
    /// 本地图缓存（App / ThumbStore 持有，审计 16·11）：不依附 ui locals 的声明
    /// 位置——转场离屏捕获与宫格列数变化不再把缓存打空。
    pub(crate) images: &'a mut crate::preview::md_image::ImageCache,
}

impl<'a> CodeCtx<'a> {
    pub(crate) fn new(
        session: &'a mut CodeSession,
        math: &'a mut crate::preview::math::MathCache,
        mermaid: &'a mut crate::preview::mermaid::MermaidCache,
        remote: &'a mut crate::preview::md_image::remote::RemoteImages,
        lightbox: &'a mut crate::preview::lightbox::Lightbox,
        images: &'a mut crate::preview::md_image::ImageCache,
    ) -> Self {
        Self {
            session,
            math,
            mermaid,
            remote,
            lightbox,
            footnotes: std::rc::Rc::new(crate::preview::footnote::FootnoteIndex::default()),
            max_code_lines: None,
            max_table_rows: None,
            images,
        }
    }
}

/// 渲染代码块（ArcMD 静态阅读态卡片）。块会话键 = 内容哈希（lang + value），不含起始偏移——
/// 编辑上方文本会平移所有偏移、让键集体失配（审计 13·34）。
pub(crate) fn render_block(
    ui: &mut Ui<'_>,
    lang: Option<&str>,
    value: &str,
    colors: &ReadingStyle,
    code: &mut CodeCtx<'_>,
) {
    let spec = &colors.typo.code;
    let language = lang.and_then(resolve_fence);
    let label = language_label(lang, language);
    // 内容哈希一次,块会话键与高亮缓存键共用(审计 13·32:此前每帧对同一块做两次
    // 全量 SipHash)。
    let content_hash = hash_content(lang, value);
    let key = BlockKey {
        content_hash,
        size_bits: spec.size.to_bits(),
    };
    let now = ui.elapsed();
    // 超限按最近使用逐出最旧(审计 13·34):整表 clear 会把折行开关/复制反馈全部重置。
    if !code.session.blocks.contains_key(&key)
        && code.session.blocks.len() >= MAX_BLOCKS
        && let Some(oldest) = code
            .session
            .blocks
            .iter()
            .min_by_key(|(_, state)| state.touched)
            .map(|(key, _)| *key)
    {
        code.session.blocks.remove(&oldest);
    }
    let cached_meta = code.session.blocks.get(&key).map(|state| {
        (
            state.wrap,
            state.copied_until,
            state.last_rect,
            state.lines_meta,
            Rc::clone(&state.source_lines),
        )
    });
    let (mut wrap, mut copied_until, last_rect, lines_meta, source_lines) = match cached_meta {
        Some((wrap, copied_until, last_rect, lines_meta, source_lines)) => {
            code.session
                .blocks
                .get_mut(&key)
                .expect("just read")
                .touched = now.as_secs();
            (
                wrap,
                copied_until,
                last_rect,
                Some(lines_meta),
                source_lines,
            )
        }
        None => (
            true,
            None,
            None,
            None,
            Rc::new(value.split('\n').map(str::to_owned).collect::<Vec<_>>()),
        ),
    };

    if copied_until.is_some_and(|until| now >= until) {
        copied_until = None;
    }
    let copied = copied_until.is_some();
    if let Some(until) = copied_until {
        ui.request_repaint_after(until.saturating_sub(now));
    }
    let hovered = !colors.still
        && last_rect.is_some_and(|rect| ui.pointer().is_some_and(|(x, y)| rect.contains(x, y)));
    let show_copy = hovered || copied;

    let lines = code
        .session
        .highlights
        .lines_cached(language, value, content_hash);
    // 缩略行数预算（审计 16·8）：正文不受影响（None）。截断发生在缓存读取之后、
    // 度量与声明之前，节点数与块内容长度解耦；截断副本只含预算内行。
    let mut source_lines = source_lines;
    let mut lines = lines;
    if let Some(max) = code.max_code_lines
        && source_lines.len() > max
    {
        source_lines = Rc::new(source_lines.iter().take(max).cloned().collect());
        lines = Rc::new(lines.iter().take(max).cloned().collect());
    }
    // 派生量命中缓存直接用;未命中(内容或字号变化/首见)算一次并随块状态保存。
    let (max_line_width, show_numbers) = match lines_meta {
        Some(meta) => (meta.max_line_width, meta.show_numbers),
        None => {
            let show_numbers = source_lines.len() >= 2;
            let max_line_width = source_lines
                .iter()
                .map(|line| ui.font_system().measure(cpui::Font::mono(spec.size), line))
                .fold(0.0f32, f32::max)
                .ceil();
            (max_line_width, show_numbers)
        }
    };

    let border_color = if hovered {
        colors.code_border_hover
    } else {
        colors.code_border
    };
    let z = colors.typo.body.size / 16.;
    let card = ui
        .column()
        .w_fill()
        .rounded(spec.radius)
        .bg(colors.code_fill)
        .shadow(8. * z, 1.5 * z, colors.code_shadow)
        .children_with_response(|ui| {
            ui.row()
                .w_fill()
                .h((spec.header_height - 1.).max(1.))
                .bg(colors.code_header_fill)
                .rounded_t(spec.radius)
                .pl(spec.pill_edge)
                .pr(spec.pill_edge)
                .justify_between()
                .items_center()
                .children(|ui| {
                    language_pill(ui, &label, spec, colors);
                    ui.row().gap(spec.pill_gap).items_center().children(|ui| {
                        if hovered || !wrap {
                            let (icon, text) = if wrap {
                                (IconName::ArrowLeftRight, t!("preview-code-scroll"))
                            } else {
                                (IconName::Text, t!("preview-code-wrap"))
                            };
                            if pill_button(ui, icon, text, !wrap, false, spec, colors) {
                                wrap = !wrap;
                            }
                        }
                        if show_copy {
                            let (icon, text) = if copied {
                                (IconName::Check, t!("preview-code-copied"))
                            } else {
                                (IconName::Copy, t!("preview-code-copy"))
                            };
                            if pill_button(ui, icon, text, false, copied, spec, colors) {
                                ui.copy_text(value.to_owned());
                                copied_until = Some(now + COPY_FEEDBACK);
                            }
                        }
                    });
                });
            // 卡头底部的 1px 分隔线（ArcMD HeaderDivider）：与卡头内容合计 36。
            ui.column()
                .w_fill()
                .h(1.)
                .bg(colors.code_header_divider)
                .children(|_| {});
            ui.column()
                .w_fill()
                .pt(spec.body_pad_top)
                .pb(spec.code_bottom)
                .pr(spec.code_right)
                .children(|ui| {
                    if wrap {
                        render_wrapped(ui, &source_lines, &lines, show_numbers, spec, colors);
                    } else {
                        render_scrollable(
                            ui,
                            &source_lines,
                            &lines,
                            show_numbers,
                            max_line_width,
                            spec,
                            colors,
                        );
                    }
                });
            // 内缘 1px 高光（ArcMD InnerRim）：叠在边缘，不占布局。
            ui.column()
                .absolute()
                .left(1.)
                .top(1.)
                .right(1.)
                .bottom(1.)
                .rounded((spec.radius - 1.).max(0.))
                .border(1., colors.code_inner_rim)
                .children(|_| {});
            // 外边框叠在卡头/内容之上（先画的容器边框会被卡头底色盖住，与 W5 表格同因）。
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .right(0.)
                .bottom(0.)
                .rounded(spec.radius)
                .border(spec.border, border_color)
                .children(|_| {});
        });
    let rect = card.1.rect();
    let lines_meta = lines_meta.unwrap_or(LinesMeta {
        max_line_width,
        show_numbers,
    });
    code.session.blocks.insert(
        key,
        BlockState {
            wrap,
            copied_until,
            last_rect: Some(rect),
            lines_meta,
            source_lines,
            touched: now.as_secs(),
        },
    );
}

/// 非代码块环节的纯源码回退卡片（ArcMD raw 口径：圆角 8 / 左右 20 / 上下 16 / 无卡头）。
pub(crate) fn render_fallback(ui: &mut Ui<'_>, value: &str, colors: &ReadingStyle) {
    let spec = &colors.typo.code;
    ui.column()
        .w_fill()
        .bg(colors.code_fill)
        .border(spec.border, colors.code_border)
        .rounded(spec.fallback_radius)
        .px(spec.fallback_pad_x)
        .py(spec.fallback_pad_y)
        .children(|ui| {
            ui.text(value.to_owned())
                .mono()
                .text_size(spec.size)
                .line_height(spec.line_height)
                .text_color(colors.code_text);
        });
}

/// 语言 pill：常显，高 24 / 圆角 6 / 12 号字重 500 `HeaderInk`、底 `PillFill`、最小宽 56（×z）。
fn language_pill(ui: &mut Ui<'_>, label: &str, spec: &CodeSpec, colors: &ReadingStyle) {
    let z = spec.size / 14.;
    ui.row()
        .h(spec.pill_height)
        .min_w(56. * z)
        .rounded(spec.pill_radius)
        .bg(colors.code_pill_fill)
        .px(spec.pill_pad_x)
        .items_center()
        .justify_center()
        .children(|ui| {
            ui.text(label.to_owned())
                .text_size(spec.header_size)
                .font_weight(FontWeight(500))
                .text_color(colors.code_header_ink);
        });
}

/// 胶囊按钮（复制 / 折行）：高 24 / 圆角 6 / 字号 11.5 字重 500 / 图标 12.5。
pub(crate) fn pill_button(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    active: bool,
    copied: bool,
    spec: &CodeSpec,
    colors: &ReadingStyle,
) -> bool {
    let (bg, hover, ink) = if copied {
        (
            colors.code_copied_fill,
            colors.code_copied_fill,
            colors.code_copied_ink,
        )
    } else if active {
        (
            colors.code_active_pill_fill,
            colors.code_active_pill_fill,
            colors.code_active_pill_ink,
        )
    } else {
        (
            colors.code_pill_fill,
            colors.code_pill_hover,
            colors.code_header_ink,
        )
    };
    crate::ui::buttons::pill_button(
        ui,
        icon,
        label,
        crate::ui::buttons::PillStyle {
            bg,
            hover,
            ink,
            height: spec.pill_height,
            radius: spec.pill_radius,
            pad_x: spec.pill_pad_x,
            font_size: spec.pill_font,
            icon_size: spec.pill_font + 2.0,
        },
    )
}

fn hash_content(lang: Option<&str>, value: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    lang.unwrap_or("").hash(&mut hasher);
    value.hash(&mut hasher);
    hasher.finish()
}

/// 默认软折行：逐行 [行号列 | 代码行]；行号右对齐锚点 x=38，代码文本自 x=56 起。
/// 调用方已给 body 加右内边距 `code_right`；本函数不设左内边距。
fn render_wrapped(
    ui: &mut Ui<'_>,
    lines: &[String],
    tokens: &Rc<Vec<Vec<Token>>>,
    show_numbers: bool,
    spec: &CodeSpec,
    colors: &ReadingStyle,
) {
    for (index, line) in lines.iter().enumerate() {
        let line_tokens = tokens.get(index).map(Vec::as_slice).unwrap_or(&[]);
        if show_numbers {
            ui.row()
                .w_fill()
                .items_start()
                .gap(spec.code_left - spec.gutter_right)
                .children(|ui| {
                    render_number(ui, index, spec, colors);
                    render_code_line(ui, line, line_tokens, colors, spec, false, 0.);
                });
        } else {
            ui.row()
                .w_fill()
                .items_start()
                .pl(spec.code_left)
                .children(|ui| {
                    render_code_line(ui, line, line_tokens, colors, spec, false, 0.);
                });
        }
    }
}

/// 横滚：整行不折行置于水平滚动容器；内容宽度 = 代码左缩进 + 最长行宽。
#[allow(clippy::too_many_arguments)]
fn render_scrollable(
    ui: &mut Ui<'_>,
    lines: &[String],
    tokens: &Rc<Vec<Vec<Token>>>,
    show_numbers: bool,
    max_line_width: f32,
    spec: &CodeSpec,
    colors: &ReadingStyle,
) {
    let line_width = max_line_width.max(1.);
    let content_width = spec.code_left + line_width;
    ui.scroll().flex_row().w_fill().children(|ui| {
        ui.column().w(content_width).children(|ui| {
            for (index, line) in lines.iter().enumerate() {
                let line_tokens = tokens.get(index).map(Vec::as_slice).unwrap_or(&[]);
                if show_numbers {
                    ui.row()
                        .w(content_width)
                        .items_start()
                        .gap(spec.code_left - spec.gutter_right)
                        .children(|ui| {
                            render_number(ui, index, spec, colors);
                            render_code_line(ui, line, line_tokens, colors, spec, true, line_width);
                        });
                } else {
                    ui.row()
                        .w(content_width)
                        .items_start()
                        .pl(spec.code_left)
                        .children(|ui| {
                            render_code_line(ui, line, line_tokens, colors, spec, true, line_width);
                        });
                }
            }
        });
    });
}

/// 行号：右对齐至 x=`gutter_right`（38），宽 38，字号 12，等宽数字，`LineNumber` 色。
fn render_number(ui: &mut Ui<'_>, index: usize, spec: &CodeSpec, colors: &ReadingStyle) {
    ui.text((index + 1).to_string())
        .text_size(spec.gutter_size)
        .line_height(spec.line_height)
        .text_color(colors.code_line_number)
        .tabular_nums(true)
        .text_align(cpui::Align::End)
        .w(spec.gutter_right);
}

#[allow(clippy::too_many_arguments)]
fn render_code_line(
    ui: &mut Ui<'_>,
    line: &str,
    tokens: &[Token],
    colors: &ReadingStyle,
    spec: &CodeSpec,
    scroll: bool,
    line_width: f32,
) {
    let syntax = &colors.syntax;
    let element = inline_text::rich_text(ui, |t| {
        push_line_runs(t, line, tokens, syntax, colors.code_text)
    })
    .text_size(spec.size)
    .line_height(spec.line_height)
    .text_color(colors.code_text);
    if scroll {
        element.truncate().w(line_width);
    } else if colors.content_width > 0.0 {
        // 折行宽度 = 卡内内容宽（扣除卡右内边距与行号列），不依赖新容器首 pass 的
        // `available_width`（会回退窗口宽，长代码块高度来回跳）。
        element.w((colors.content_width - spec.code_right - spec.code_left).max(1.0));
    } else {
        element.w_fill();
    }
}

/// 一行 token 转 `rich_text` runs：纯文本/token 间隙用代码文字色补齐，空行补空格保行高。
fn push_line_runs(
    t: &mut inline_text::InlineUi<'_>,
    line: &str,
    tokens: &[Token],
    syntax: &SyntaxColors,
    code_text: cpui::Color,
) {
    if line.is_empty() {
        t.text(" ").mono().text_color(code_text);
        return;
    }
    let mut at = 0usize;
    for token in tokens {
        let start = token.start.min(line.len());
        let end = token.end.min(line.len());
        if start < at
            || start >= end
            || !line.is_char_boundary(start)
            || !line.is_char_boundary(end)
        {
            continue;
        }
        if start > at {
            t.text(&line[at..start]).mono().text_color(code_text);
        }
        let color = match token.kind {
            TokenKind::Text => code_text,
            kind => syntax.of(kind),
        };
        t.text(&line[start..end]).mono().text_color(color);
        at = end;
    }
    if at < line.len() {
        t.text(&line[at..]).mono().text_color(code_text);
    }
}
