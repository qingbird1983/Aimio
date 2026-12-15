//! 代码块环节（Phase-3 W1）：自研词法高亮 + 标题栏（语言标签 / 复制 / 折行切换）+ 行号。
//!
//! 非代码块环节（math / mermaid / html）继续用 [`render_fallback`] 的纯源码卡片。
//! 折行↔横滚与复制成功态按块记在 [`CodeSession`]（会话内，不改配置 schema）。

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::time::Duration;

use aimio_i18n::{Locale, Text, tr};
use cpui::{IconName, Rect, Ui};

use crate::preview::document_theme::{CodeSpec, DocumentColors, SyntaxColors, TYPOGRAPHY};
use crate::preview::highlight::{HighlightCache, Token, language_label, resolve_fence};

/// 复制成功勾的保持时间。
const COPY_FEEDBACK: Duration = Duration::from_millis(1200);
/// 会话内记忆的代码块上限（超出时清空重收；极端会话场景）。
const MAX_BLOCKS: usize = 256;
/// 标题栏图标按钮尺寸（`ui/components::icon_button` 口径）与间距。
const HEADER_BUTTON: f32 = 24.;
const HEADER_BUTTON_GAP: f32 = 2.;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct BlockKey {
    /// 内容哈希（lang + value；与高亮缓存键共用一次计算，审计 13·32）。不含块起始
    /// 偏移：编辑代码块上方任意一行会把其后所有块的键集体平移失配，折行开关与
    /// 复制反馈全部静默重置（审计 13·34）——同文档内 (lang, value) 唯一性足够。
    content_hash: u64,
}

/// 每帧只读的块派生量。随块结果缓存（审计 13·32）：`split` + 逐行 `measure` 是
/// O(块字节)/帧 的重复工作，内容哈希不变就直接复用。
#[derive(Debug, Clone, Copy)]
struct LinesMeta {
    max_line_width: f32,
    show_numbers: bool,
    number_width: f32,
}

struct BlockState {
    wrap: bool,
    copied_until: Option<Duration>,
    last_rect: Option<Rect>,
    lines_meta: LinesMeta,
    /// 最近使用时刻（秒）。超 [`MAX_BLOCKS`] 时按它逐出最旧，不再整表清空
    /// （审计 13·34：>256 块的文档滚动时折行开关/复制反馈被静默重置）。
    touched: u64,
}

/// 代码块会话状态：折行/复制反馈/命中矩形 + 高亮 spans 缓存。挂在 `App` 上。
#[derive(Default)]
pub(crate) struct CodeSession {
    blocks: HashMap<BlockKey, BlockState>,
    highlights: HighlightCache,
}

/// 文案与状态句柄：`md_view` 递归传它，避免每个函数再多几个参数（兼作渲染会话通道，
/// 携带公式布局缓存）。
pub(crate) struct CodeCtx<'a> {
    pub(crate) session: &'a mut CodeSession,
    pub(crate) math: &'a mut crate::preview::math::MathCache,
    pub(crate) mermaid: &'a mut crate::preview::mermaid::MermaidCache,
    pub(crate) remote: &'a mut crate::preview::md_image::remote::RemoteImages,
    pub(crate) lightbox: &'a mut crate::preview::lightbox::Lightbox,
    pub(crate) locale: Locale,
    /// 当前文档的脚注索引。整篇预览由 `App.footnote_index` 在解析落地时构建一次
    /// （Rc 共享，渲染每帧不再全树重建——审计 13·21）；译文视图的单段索引由
    /// `render_markdown` 按段覆盖（单段树小，构建便宜）。
    pub(crate) footnotes: std::rc::Rc<crate::preview::footnote::FootnoteIndex>,
}

impl<'a> CodeCtx<'a> {
    pub(crate) fn new(
        session: &'a mut CodeSession,
        math: &'a mut crate::preview::math::MathCache,
        mermaid: &'a mut crate::preview::mermaid::MermaidCache,
        remote: &'a mut crate::preview::md_image::remote::RemoteImages,
        lightbox: &'a mut crate::preview::lightbox::Lightbox,
        locale: Locale,
    ) -> Self {
        Self {
            session,
            math,
            mermaid,
            remote,
            lightbox,
            locale,
            footnotes: std::rc::Rc::new(crate::preview::footnote::FootnoteIndex::default()),
        }
    }
}

/// 渲染代码块。块会话键 = 内容哈希（lang + value），不含起始偏移——编辑上方文本
/// 会平移所有偏移、让键集体失配（审计 13·34）。
pub(crate) fn render_block(
    ui: &mut Ui<'_>,
    lang: Option<&str>,
    value: &str,
    colors: &DocumentColors,
    code: &mut CodeCtx<'_>,
) {
    let locale = code.locale;
    let spec = &TYPOGRAPHY.code;
    let language = lang.and_then(resolve_fence);
    let label = language_label(lang, language);
    // 内容哈希一次,块会话键与高亮缓存键共用(审计 13·32:此前每帧对同一块做两次
    // 全量 SipHash)。
    let content_hash = hash_content(lang, value);
    let key = BlockKey { content_hash };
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
        )
    });
    let (mut wrap, mut copied_until, last_rect, lines_meta) = match cached_meta {
        Some((wrap, copied_until, last_rect, lines_meta)) => {
            code.session
                .blocks
                .get_mut(&key)
                .expect("just read")
                .touched = now.as_secs();
            (wrap, copied_until, last_rect, Some(lines_meta))
        }
        None => (true, None, None, None),
    };

    if copied_until.is_some_and(|until| now >= until) {
        copied_until = None;
    }
    let copied = copied_until.is_some();
    if let Some(until) = copied_until {
        ui.request_repaint_after(until.saturating_sub(now));
    }
    let hovered =
        last_rect.is_some_and(|rect| ui.pointer().is_some_and(|(x, y)| rect.contains(x, y)));
    let show_copy = hovered || copied;

    let lines = code
        .session
        .highlights
        .lines_cached(language, value, content_hash);
    let source_lines: Vec<&str> = value.split('\n').collect();
    // 派生量命中缓存直接用;未命中(内容变化或首见)算一次并随块状态保存。
    let (max_line_width, show_numbers, number_width) = match lines_meta {
        Some(meta) => (meta.max_line_width, meta.show_numbers, meta.number_width),
        None => {
            let show_numbers = source_lines.len() >= 2;
            let max_line_width = source_lines
                .iter()
                .map(|line| ui.font_system().measure(cpui::Font::mono(spec.size), line))
                .fold(0.0f32, f32::max)
                .ceil();
            let digit_width = ui
                .font_system()
                .measure(cpui::Font::mono(spec.gutter_size), "0")
                .ceil();
            let digits = source_lines.len().to_string().len() as f32;
            let number_width = (digit_width * digits).ceil();
            (max_line_width, show_numbers, number_width)
        }
    };
    let gutter_width = if show_numbers {
        number_width + spec.gutter_gap
    } else {
        0.
    };

    let card = ui
        .column()
        .w_fill()
        .bg(colors.code_bg)
        .border(spec.border, colors.border)
        .rounded(spec.radius)
        .children_with_response(|ui| {
            ui.row()
                .w_fill()
                .h(spec.header_height)
                .px(spec.padding)
                .justify_between()
                .items_center()
                .children(|ui| {
                    ui.text(label.clone())
                        .text_size(spec.header_size)
                        .text_color(colors.caption);
                    ui.row()
                        .gap(HEADER_BUTTON_GAP)
                        .items_center()
                        .children(|ui| {
                            let (toggle_icon, toggle_text) = if wrap {
                                (IconName::ArrowLeftRight, tr(locale, Text::CodeScroll))
                            } else {
                                (IconName::Text, tr(locale, Text::CodeWrap))
                            };
                            if header_button(ui, toggle_icon, toggle_text, toggle_text).clicked() {
                                wrap = !wrap;
                            }
                            if show_copy {
                                let (icon, text) = if copied {
                                    (IconName::Check, tr(locale, Text::CodeCopied))
                                } else {
                                    (IconName::Copy, tr(locale, Text::CodeCopy))
                                };
                                if header_button(ui, icon, text, text).clicked() {
                                    ui.copy_text(value.to_owned());
                                    copied_until = Some(now + COPY_FEEDBACK);
                                }
                            } else {
                                ui.column()
                                    .w(HEADER_BUTTON)
                                    .h(HEADER_BUTTON)
                                    .children(|_| {});
                            }
                        });
                });
            ui.column()
                .w_fill()
                .px(spec.padding)
                .pt(spec.body_pad_top)
                .pb(spec.padding)
                .children(|ui| {
                    if wrap {
                        render_wrapped(
                            ui,
                            &source_lines,
                            &lines,
                            show_numbers,
                            number_width,
                            spec,
                            colors,
                        );
                    } else {
                        render_scrollable(
                            ui,
                            &source_lines,
                            &lines,
                            show_numbers,
                            number_width,
                            gutter_width,
                            max_line_width,
                            spec,
                            colors,
                        );
                    }
                });
        });
    let rect = card.1.rect();
    let lines_meta = lines_meta.unwrap_or(LinesMeta {
        max_line_width,
        show_numbers,
        number_width,
    });
    code.session.blocks.insert(
        key,
        BlockState {
            wrap,
            copied_until,
            last_rect: Some(rect),
            lines_meta,
            touched: now.as_secs(),
        },
    );
}

/// 非代码块环节的纯源码回退卡片（与 W0 代码块外观一致）。
pub(crate) fn render_fallback(ui: &mut Ui<'_>, value: &str, colors: &DocumentColors) {
    let spec = &TYPOGRAPHY.code;
    ui.column()
        .w_fill()
        .bg(colors.code_bg)
        .border(spec.border, colors.border)
        .rounded(spec.radius)
        .p(spec.padding)
        .children(|ui| {
            ui.text(value.to_owned())
                .mono()
                .text_size(spec.size)
                .line_height(spec.line_height)
                .text_color(colors.text);
        });
}

/// 标题栏 24×24 ghost 图标按钮；`label` 作无障碍名，`tooltip` 作悬停提示。
fn header_button(ui: &mut Ui<'_>, icon: IconName, label: &str, tooltip: &str) -> cpui::Response {
    let (response, _) = ui
        .column()
        .w(HEADER_BUTTON)
        .h(HEADER_BUTTON)
        .rounded(HEADER_BUTTON / 2.)
        .overflow_hidden()
        .children_with_response(|ui| {
            ui.button(label.to_owned())
                .ghost()
                .small()
                .icon(icon)
                .icon_only()
                .tooltip(tooltip.to_owned())
                .response()
        });
    response
}

fn hash_content(lang: Option<&str>, value: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    lang.unwrap_or("").hash(&mut hasher);
    value.hash(&mut hasher);
    hasher.finish()
}

/// 默认软折行：逐行 [行号列（可选）| 高亮代码行]。
fn render_wrapped(
    ui: &mut Ui<'_>,
    lines: &[&str],
    tokens: &Rc<Vec<Vec<Token>>>,
    show_numbers: bool,
    number_width: f32,
    spec: &CodeSpec,
    colors: &DocumentColors,
) {
    for (index, line) in lines.iter().enumerate() {
        let line_tokens = tokens.get(index).map(Vec::as_slice).unwrap_or(&[]);
        let row = ui.row().w_fill().items_start();
        let row = if show_numbers {
            row.gap(spec.gutter_gap)
        } else {
            row
        };
        row.children(|ui| {
            if show_numbers {
                render_number(ui, index, number_width, spec, colors);
            }
            render_code_line(ui, line, line_tokens, colors, spec, false, 0.);
        });
    }
}

/// 横滚：整行不折行置于水平滚动容器；内容宽度 = 行号列 + 最长行宽。
#[allow(clippy::too_many_arguments)]
fn render_scrollable(
    ui: &mut Ui<'_>,
    lines: &[&str],
    tokens: &Rc<Vec<Vec<Token>>>,
    show_numbers: bool,
    number_width: f32,
    gutter_width: f32,
    max_line_width: f32,
    spec: &CodeSpec,
    colors: &DocumentColors,
) {
    let content_width = (gutter_width + max_line_width).max(1.);
    let line_width = max_line_width.max(1.);
    ui.scroll().flex_row().w_fill().children(|ui| {
        ui.column().w(content_width).children(|ui| {
            for (index, line) in lines.iter().enumerate() {
                let line_tokens = tokens.get(index).map(Vec::as_slice).unwrap_or(&[]);
                let row = ui.row().w(content_width).items_start();
                let row = if show_numbers {
                    row.gap(spec.gutter_gap)
                } else {
                    row
                };
                row.children(|ui| {
                    if show_numbers {
                        render_number(ui, index, number_width, spec, colors);
                    }
                    render_code_line(ui, line, line_tokens, colors, spec, true, line_width);
                });
            }
        });
    });
}

fn render_number(
    ui: &mut Ui<'_>,
    index: usize,
    number_width: f32,
    spec: &CodeSpec,
    colors: &DocumentColors,
) {
    ui.text((index + 1).to_string())
        .mono()
        .text_size(spec.gutter_size)
        .line_height(spec.line_height)
        .text_color(colors.caption)
        .text_align(cpui::Align::End)
        .w(number_width);
}

fn render_code_line(
    ui: &mut Ui<'_>,
    line: &str,
    tokens: &[Token],
    colors: &DocumentColors,
    spec: &CodeSpec,
    scroll: bool,
    line_width: f32,
) {
    let syntax = &colors.syntax;
    let element = ui
        .rich_text::<()>(|t| push_line_runs(t, line, tokens, syntax))
        .text_size(spec.size)
        .line_height(spec.line_height)
        .text_color(colors.text);
    if scroll {
        element.truncate().w(line_width);
    } else {
        element.w_fill();
    }
}

/// 一行 token 转 `rich_text` runs：token 之间的间隙用普通文本色补齐，空行补空格保行高。
fn push_line_runs(
    t: &mut cpui::RichTextUi<'_, '_, ()>,
    line: &str,
    tokens: &[Token],
    syntax: &SyntaxColors,
) {
    if line.is_empty() {
        t.text(" ").mono().text_color(syntax.text);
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
            t.text(&line[at..start]).mono().text_color(syntax.text);
        }
        t.text(&line[start..end])
            .mono()
            .text_color(syntax.of(token.kind));
        at = end;
    }
    if at < line.len() {
        t.text(&line[at..]).mono().text_color(syntax.text);
    }
}
