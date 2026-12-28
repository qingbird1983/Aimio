//! 基座代码块排版：语法着色 + 行号 + 语言胶囊 + 卡头操作按钮（折行/复制）+ 横滚区。

use super::text::TextEngineExt;
use crate::document::PlacePath;
use crate::scene::{FontSpec as Font, IconName, Rect};

use super::inline;
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx};
use super::types::{ActionKind, Item, ScrollRegion};
use crate::render::highlight::Token;

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_code(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    value: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
    lang: Option<&str>,
) -> f32 {
    use crate::render::highlight::{TokenKind, language_label, resolve_fence};
    let _ = TokenKind::Text;

    let typo = &ctx.style.typo;
    let spec = &typo.code;
    let colors = ctx.style.colors;
    let ui = ctx.ui.of(out.id);
    let language = lang.and_then(resolve_fence);
    let label = if lang.is_some_and(|value| value.trim().eq_ignore_ascii_case("mermaid")) {
        "Mermaid".to_owned()
    } else {
        language_label(lang, language)
    };
    let content_hash = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        lang.unwrap_or("").hash(&mut hasher);
        value.hash(&mut hasher);
        hasher.finish()
    };
    let token_lines = {
        let mut cache = ctx.highlight.borrow_mut();
        cache.lines_cached(language, value, content_hash)
    };
    let mut source_lines: Vec<&str> = value.split('\n').collect();
    // 缩略行数预算（审计 16·8）：截断发生在度量与生成绘制项之前，正文不受影响。
    if let Some(max) = ctx.options.max_code_lines
        && source_lines.len() > max
    {
        source_lines.truncate(max);
    }
    let show_numbers = source_lines.len() >= 2;
    let wrap = !ui.code_unwrapped;
    let max_line_width = if wrap {
        0.0
    } else {
        source_lines
            .iter()
            .map(|line| {
                ctx.engine
                    .width(Font::mono(spec.size).weight(typo.code_weight), line)
            })
            .fold(0.0f32, f32::max)
            .ceil()
    };
    let wrap_w = (width - spec.code_left - spec.code_right).max(1.0);
    let line_w = if wrap {
        wrap_w
    } else {
        max_line_width.max(1.0)
    };
    let items_before = out.items.len();
    let body_top = origin_y + spec.header_height + spec.body_pad_top;
    let token_count: usize = token_lines.iter().map(Vec::len).sum();
    out.text.reserve(value.len() + source_lines.len());
    out.spans.reserve(token_count + source_lines.len());
    out.lines.reserve(source_lines.len() * 2);
    out.leaves.reserve(source_lines.len());
    out.items.reserve(token_count * 2 + source_lines.len() * 4);
    let body_h = layout_code_lines(
        ctx,
        out,
        path,
        &source_lines,
        &token_lines,
        env,
        origin_x,
        body_top,
        line_w,
        show_numbers,
    );
    let height = spec.header_height + spec.body_pad_top + body_h + spec.code_bottom;
    if !wrap {
        out.scrolls.push(ScrollRegion {
            rect: Rect::new(
                origin_x,
                body_top,
                (width - spec.code_right).max(1.0),
                body_h,
            ),
            content_w: spec.code_left + line_w,
        });
    }
    let header_h = (spec.header_height - 1.0).max(1.0);
    push_code_card_background(
        out,
        items_before,
        origin_x,
        origin_y,
        width,
        height,
        header_h,
        spec,
        colors,
    );
    push_code_language_pill(
        ctx, out, path, origin_x, origin_y, header_h, &label, lang, spec,
    );
    push_code_header_buttons(
        ctx, out, origin_x, origin_y, width, header_h, wrap, value, spec,
    );
    // 扁平卡：无内缘高光、悬停不改外框（与表格同色、同静态外观）。
    out.items.push(Item::Border {
        rect: Rect::new(origin_x, origin_y, width, height),
        color: colors.code_border,
        width: spec.border,
        radius: spec.radius,
        inside: true,
    });
    height
}

#[allow(clippy::too_many_arguments)]
fn layout_code_lines(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source_lines: &[&str],
    token_lines: &[Vec<Token>],
    env: BlockEnv,
    origin_x: f32,
    body_top: f32,
    line_w: f32,
    show_numbers: bool,
) -> f32 {
    let spec = &ctx.style.typo.code;
    let colors = ctx.style.colors;
    let number_font = Font::chrome(spec.gutter_size).tabular_nums();
    let number_metrics = ctx.engine.font_metrics(number_font);
    let number_baseline = inline::baseline_in(&number_metrics, spec.line_height);
    let mut number_widths = [f32::NAN; 8];
    let mut y = body_top;
    let mut line_offset = 0usize;
    for (index, line) in source_lines.iter().enumerate() {
        let line_tokens: &[Token] = token_lines.get(index).map_or(&[], Vec::as_slice);
        let chunks = code_chunks(line, line_tokens, line_offset, ctx.style);
        let (laid, widths) = inline::layout_code_line(
            ctx.style,
            ctx.engine,
            out.id,
            path,
            &chunks,
            spec.size,
            spec.line_height,
            line_w,
            env.editing,
        );
        if show_numbers {
            let label = (index + 1).to_string();
            let slot = &mut number_widths[label.len().min(number_widths.len() - 1)];
            let number_w = if slot.is_finite() {
                *slot
            } else {
                let width = ctx.engine.width(number_font, &label);
                *slot = width;
                width
            };
            let number_x = origin_x + spec.gutter_right - number_w;
            out.items.push(Item::Text {
                x: number_x,
                baseline_y: y + number_baseline,
                text: label.clone(),
                font: number_font,
                color: colors.code_line_number,
            });
            out.items.push(Item::Label {
                rect: Rect::new(number_x, y, number_w.max(1.0), spec.line_height),
                text: label,
            });
        }
        let line_x = origin_x + spec.code_left;
        let line_h = laid.height;
        if widths.is_empty() {
            inline_query::items_into(&mut out.items, &laid, ctx.engine, line_x, y, out.id);
            out.push_inline(ctx.engine, line_x, y, &laid);
        } else {
            append_fast_code_items(&mut out.items, &laid, &widths, ctx.engine, line_x, y);
            push_fast_code_line(out, laid, line_x, y, widths.iter().sum());
        }
        y += line_h;
        line_offset += line.len() + 1;
    }
    y - body_top
}

#[allow(clippy::too_many_arguments)]
fn push_code_card_background(
    out: &mut BuiltBlock,
    items_before: usize,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
    header_h: f32,
    spec: &crate::render::typography::CodeSpec,
    colors: crate::render::DocumentColors,
) {
    // 卡片底 → 卡头（顶部两角圆角）→ 卡头分隔线。
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: colors.code_fill,
            radius: spec.radius,
        },
    );
    out.items.insert(
        (items_before + 1).min(out.items.len()),
        Item::FillCorners {
            rect: Rect::new(origin_x, origin_y, width, header_h),
            color: colors.code_header_fill,
            corners: crate::scene::Corners {
                top_left: spec.radius,
                top_right: spec.radius,
                bottom_right: 0.0,
                bottom_left: 0.0,
            },
        },
    );
    out.items.insert(
        (items_before + 2).min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y + header_h, width, 1.0),
            color: colors.code_header_divider,
            radius: 0.0,
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn push_code_language_pill(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    origin_x: f32,
    origin_y: f32,
    header_h: f32,
    label: &str,
    lang: Option<&str>,
    spec: &crate::render::typography::CodeSpec,
) {
    let colors = ctx.style.colors;
    let ui = ctx.ui.of(out.id);
    let fence_shown = ctx.options.mark_visibility == crate::typeset::types::MarkVisibility::Smart
        && ui
            .caret
            .as_ref()
            .is_some_and(|caret| caret.path == *path && caret.offset == 0);
    let pill_label = if fence_shown {
        format!("```{}", lang.unwrap_or(""))
    } else {
        label.to_owned()
    };
    // 语言胶囊（常显）：最小宽 56z，圆角 6，高 24，水平/垂直居中于卡头。
    let z = spec.size / 14.0;
    let pill_font = Font::chrome(spec.header_size).weight(500);
    // 与 cpui 文本元素同口径：元素宽取整到整像素，居中/最小宽再按取整宽计算。
    let text_w = ctx.engine.width(pill_font, &pill_label).ceil();
    let pill_w = (text_w + spec.pill_pad_x * 2.0).max(56.0 * z);
    let pill_x = origin_x + spec.pill_edge;
    let pill_y = origin_y + (header_h - spec.pill_height) * 0.5;
    out.items.push(Item::Fill {
        rect: Rect::new(pill_x, pill_y, pill_w, spec.pill_height),
        color: colors.code_pill_fill,
        radius: spec.pill_radius,
    });
    let baseline =
        pill_y + inline::baseline_in(&ctx.engine.font_metrics(pill_font), spec.pill_height);
    out.items.push(Item::Text {
        x: pill_x + (pill_w - text_w) * 0.5,
        baseline_y: baseline,
        text: pill_label.clone(),
        font: pill_font,
        color: colors.code_header_ink,
    });
    out.items.push(Item::Label {
        rect: Rect::new(pill_x, pill_y, pill_w, spec.pill_height),
        text: pill_label,
    });
    if ctx.options.editing {
        // 编辑页语言胶囊可点击改语言（阅读态不生成，保持只读语义）。
        out.items.push(Item::Action {
            kind: ActionKind::CodeLanguage,
            rect: Rect::new(pill_x, pill_y, pill_w, spec.pill_height),
            payload: String::new(),
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn push_code_header_buttons(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    header_h: f32,
    wrap: bool,
    value: &str,
    spec: &crate::render::typography::CodeSpec,
) {
    let colors = ctx.style.colors;
    let ui = ctx.ui.of(out.id);
    // 卡头右侧操作胶囊：几何/文案在排版期算好，悬停显隐与悬停底色由场景按瞬时 UiState 消费。
    let copied = ui.copied;
    let gap = 6.0;
    let button_font = Font::chrome(spec.pill_font);
    let metrics = ctx.engine.font_metrics(button_font);
    let icon_size = spec.pill_font + 2.0;
    type Pill = (
        ActionKind,
        IconName,
        String,
        f32,
        crate::scene::Color,
        crate::scene::Color,
        Option<crate::scene::Color>,
        bool,
    );
    let mut buttons: Vec<Pill> = Vec::new();
    {
        // 折行切换：不折行时常态可见（active）；折行中仅悬停显示（可切回不折行）。
        let (icon, text) = if wrap {
            (
                IconName::ArrowLeftRight,
                ctx.localizer.text("preview-code-scroll"),
            )
        } else {
            (IconName::Text, ctx.localizer.text("preview-code-wrap"))
        };
        let (fill, ink, hover_fill, visible) = if !wrap {
            (
                colors.code_active_pill_fill,
                colors.code_active_pill_ink,
                None,
                true,
            )
        } else {
            (
                colors.code_pill_fill,
                colors.code_header_ink,
                Some(colors.code_pill_hover),
                false,
            )
        };
        let w = spec.pill_pad_x * 2.0 + icon_size + gap + ctx.engine.width(button_font, &text);
        buttons.push((
            ActionKind::CodeWrap,
            icon,
            text,
            w,
            fill,
            ink,
            hover_fill,
            visible,
        ));
    }
    {
        // 复制：复制反馈期常态可见；否则悬停显示。
        let (icon, text) = if copied {
            (IconName::Check, ctx.localizer.text("preview-code-copied"))
        } else {
            (IconName::Copy, ctx.localizer.text("preview-code-copy"))
        };
        let (fill, ink, hover_fill, visible) = if copied {
            (colors.code_copied_fill, colors.code_copied_ink, None, true)
        } else {
            (
                colors.code_pill_fill,
                colors.code_header_ink,
                Some(colors.code_pill_hover),
                false,
            )
        };
        let w = spec.pill_pad_x * 2.0 + icon_size + gap + ctx.engine.width(button_font, &text);
        buttons.push((
            ActionKind::CodeCopy,
            icon,
            text,
            w,
            fill,
            ink,
            hover_fill,
            visible,
        ));
    }
    let total_w: f32 = buttons.iter().map(|b| b.3).sum::<f32>()
        + spec.pill_gap * buttons.len().saturating_sub(1) as f32;
    let mut x = origin_x + width - spec.pill_edge - total_w;
    let button_y = origin_y + (header_h - spec.pill_height) * 0.5;
    for (kind, icon, text, w, fill, ink, hover_fill, visible) in buttons {
        let rect = Rect::new(x, button_y, w, spec.pill_height);
        out.chrome.push(super::types::BlockChrome {
            kind,
            rect,
            radius: spec.pill_radius,
            icon,
            icon_rect: Rect::new(
                x + spec.pill_pad_x,
                button_y + (spec.pill_height - icon_size) * 0.5,
                icon_size,
                icon_size,
            ),
            text,
            text_x: x + spec.pill_pad_x + icon_size + gap,
            baseline_y: button_y + inline::baseline_in(&metrics, spec.pill_height),
            font: button_font,
            fill,
            hover_fill,
            ink,
            visible,
            payload: if kind == ActionKind::CodeCopy {
                value.to_owned()
            } else {
                String::new()
            },
        });
        x += w + spec.pill_gap;
    }
}

/// 单行未折行快路径：分片宽度已测好，直接生成文本项，免 `inline_query::items` 再测。
fn append_fast_code_items(
    out: &mut Vec<Item>,
    laid: &inline::InlineLayout,
    widths: &[f32],
    engine: &dyn crate::ports::TextEngine,
    line_x: f32,
    y: f32,
) {
    let baseline_y = y + laid.baseline;
    let end = laid
        .lines
        .first()
        .map_or(laid.text.len(), |line| line.range.end);
    let mut x = line_x;
    for (span, full_w) in laid.spans.iter().zip(widths) {
        if span.range.start >= end {
            break;
        }
        let hi = span.range.end.min(end);
        let slice = &laid.text[span.range.start..hi];
        let w = if hi == span.range.end {
            *full_w
        } else {
            engine.width(span.font, slice)
        };
        out.push(Item::Text {
            x,
            baseline_y: baseline_y + span.shift,
            text: slice.to_owned(),
            font: span.font,
            color: span.color,
        });
        x += w;
    }
}

/// 单行免折行行盒入块：消费 `InlineLayout`（免 `push_inline` 克隆 span 与二次测宽）。
fn push_fast_code_line(
    out: &mut BuiltBlock,
    inline: inline::InlineLayout,
    origin_x: f32,
    origin_y: f32,
    line_width: f32,
) {
    let inline::InlineLayout {
        text,
        spans,
        lines,
        line_h,
        baseline,
        ..
    } = inline;
    if !out.text.is_empty() && !text.is_empty() {
        out.text.push('\n');
    }
    let base = out.text.len();
    out.text.push_str(&text);
    for mut span in spans {
        span.range = base + span.range.start..base + span.range.end;
        out.spans.push(span);
    }
    for line in lines {
        out.lines.push(super::types::LaidLine {
            range: base + line.range.start..base + line.range.end,
            left: origin_x + line.x,
            top: origin_y + line.top,
            line_h,
            baseline_y: origin_y + line.top + baseline,
            source_card: false,
            html_table: false,
        });
    }
    if !text.is_empty() && text != "\u{200b}" {
        let len = text.len();
        out.leaves.push(super::types::LeafBox {
            text,
            rect: Rect::new(origin_x, origin_y, line_width.max(0.0), line_h),
            range: base..base + len,
        });
    }
}

fn code_chunks(
    line: &str,
    tokens: &[crate::render::highlight::Token],
    line_offset: usize,
    style: &crate::typeset::style::RenderStyle,
) -> Vec<(usize, String, crate::scene::Color)> {
    use crate::render::highlight::TokenKind;
    let mut chunks = Vec::new();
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
            chunks.push((
                line_offset + at,
                line[at..start].to_owned(),
                style.colors.code_text,
            ));
        }
        let color = match token.kind {
            TokenKind::Text => style.colors.code_text,
            kind => style.colors.syntax.of(kind),
        };
        chunks.push((line_offset + start, line[start..end].to_owned(), color));
        at = end;
    }
    if at < line.len() {
        chunks.push((
            line_offset + at,
            line[at..].to_owned(),
            style.colors.code_text,
        ));
    }
    if chunks.is_empty() {
        chunks.push((line_offset, " ".to_owned(), style.colors.code_text));
    }
    chunks
}
