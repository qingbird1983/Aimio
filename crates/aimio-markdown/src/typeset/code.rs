//! 基座代码块排版：语法着色 + 行号 + 统一卡片头（折叠/语言名/横滚/复制）+ 横滚区。

use super::code_card::{self, HeaderExtras};
use super::media_card;
use super::text::TextEngineExt;
use crate::document::PlacePath;
use crate::scene::{FontSpec as Font, Rect};

use super::inline;
use super::inline_query;
use super::layout::{BlockEnv, BuiltBlock, Ctx};
use super::types::{Item, ScrollRegion};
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
    let folded = ui.code_folded.min(1000);
    let collapsed = folded >= 1000;
    let open = 1.0 - folded as f32 / 1000.0;
    let header_h = spec.header_height;
    let max_line_width = if wrap || collapsed {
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
    let body_top = origin_y + header_h + spec.body_pad_top;
    let height = if collapsed {
        code_card::push_background(
            ctx,
            out,
            items_before,
            origin_x,
            origin_y,
            width,
            header_h,
            header_h,
            spec,
            true,
        );
        header_h
    } else if folded == 0 {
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
        let height = header_h + spec.body_pad_top + body_h + spec.code_bottom;
        code_card::push_background(
            ctx,
            out,
            items_before,
            origin_x,
            origin_y,
            width,
            height,
            header_h,
            spec,
            false,
        );
        if !wrap {
            // 横向滚动容器 = 卡片正文区（左右内边距 + 底部内边距直到卡片底）：
            // cpui 滚动条画在容器底边内，底部留白让条贴块下边且不压代码内容。
            out.scrolls.push(ScrollRegion {
                rect: Rect::new(
                    origin_x,
                    body_top,
                    width.max(1.0),
                    (origin_y + height - body_top).max(1.0),
                ),
                content_w: spec.code_left + line_w + spec.code_right,
            });
        }
        height
    } else {
        // 折叠/展开动画帧：正文只取可见高内的绘制项（不生成可选择文本/命中/滚动区）。
        let mut temp = BuiltBlock::new(out.id);
        let body_h = layout_code_lines(
            ctx,
            &mut temp,
            path,
            &source_lines,
            &token_lines,
            env,
            origin_x,
            body_top,
            line_w,
            show_numbers,
        );
        let full_body = spec.body_pad_top + body_h + spec.code_bottom;
        let height = header_h + full_body * open;
        code_card::push_background(
            ctx,
            out,
            items_before,
            origin_x,
            origin_y,
            width,
            height,
            header_h,
            spec,
            false,
        );
        let visible_bottom = origin_y + height;
        for item in &temp.items {
            if media_card::item_bottom(item) <= visible_bottom + 0.5
                && !matches!(item, Item::Label { .. } | Item::Action { .. })
            {
                out.items.push(item.clone());
            }
        }
        height
    };
    code_card::push_border(
        out,
        origin_x,
        origin_y,
        width,
        height,
        spec,
        ctx.style.colors.code_border,
    );
    code_card::push_header(
        ctx,
        out,
        path,
        origin_x,
        origin_y,
        width,
        header_h,
        &label,
        lang,
        env.editing,
        wrap,
        ui.copied,
        value,
        HeaderExtras::default(),
    );
    code_card::set_hover_ring(ctx, out, origin_x, origin_y, width, height, spec);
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
