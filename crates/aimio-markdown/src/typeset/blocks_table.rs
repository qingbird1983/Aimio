//! 基座列表排版：消费 L1 投影块。

use super::inline;
use super::layout::{BlockEnv, BuiltBlock, Ctx};
use super::text::TextEngineExt;
use super::types::Item;
use crate::scene::{FontSpec as Font, Rect};
use crate::semantic::source::{LayoutBlock, LayoutFamily};

/// 任务标记 `[ ]`/`[x]` 在模型源码中的字节偏移（首行内最早出现者；对不上源码时为 `None`）。
fn task_marker_start(source: &str, range: std::ops::Range<usize>) -> Option<usize> {
    let raw = source.get(range.clone())?;
    let head = raw.split('\n').next().unwrap_or(raw);
    let rel = ["[ ]", "[x]", "[X]"]
        .into_iter()
        .filter_map(|marker| head.find(marker))
        .min()?;
    let start = range.start + rel;
    let marker = source.get(start..start + 3)?;
    matches!(marker, "[ ]" | "[x]" | "[X]").then_some(start)
}

/// 任务项无障碍名：子块里的第一段纯文本。
fn task_label(item: &LayoutBlock) -> String {
    item.children
        .iter()
        .find_map(|child| {
            let text = child.plain_text();
            let text = text.trim();
            (!text.is_empty()).then(|| text.to_owned())
        })
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_list(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    ordered: bool,
    start: Option<u32>,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let spec = &typo.list;
    let depth = env.list_depth + 1;
    let indent = depth as f32 * spec.indent;
    let text_x = origin_x + indent;
    let avail = (width - indent).max(20.0);
    let smart_caret = (ctx.options.mark_visibility == crate::typeset::types::MarkVisibility::Smart)
        .then(|| ctx.ui.of(out.id).caret)
        .flatten();
    let mut y = origin_y;
    for (item_index, item) in block.children.iter().enumerate() {
        if item_index > 0 {
            y += spec.item_gap;
        }
        let checked = match &item.family {
            LayoutFamily::ListItem { checked } => *checked,
            _ => None,
        };
        let mut item_env = env;
        item_env.list_depth = depth;
        if checked == Some(true) {
            item_env.task_done = true;
        }
        let marker_x = text_x - spec.marker_offset;
        let line_top = y;
        let head_revealed = smart_caret.as_ref().is_some_and(|caret| {
            caret.offset == 0
                && item
                    .children
                    .first()
                    .is_some_and(|child| caret.path == child.path)
        });
        let marker_baseline = || {
            let font = Font::ui(spec.marker_size);
            line_top + inline::baseline_in(&ctx.engine.font_metrics(font), typo.body.line_height)
        };
        let caption = ctx.style.colors.caption;
        if ordered && checked.is_none() {
            let label = crate::typeset::list::ordered_label(
                start.unwrap_or(1) + item_index as u32,
                env.list_depth,
            );
            let font = Font::ui(spec.marker_size).tabular_nums();
            // 预览 ui.text 元素宽取整到整像素（右对齐定位口径一致）。
            let w = ctx.engine.width(font, &label).ceil();
            let marker_baseline = line_top
                + inline::baseline_in(&ctx.engine.font_metrics(font), typo.body.line_height);
            let marker_x = text_x - spec.marker_right - w;
            out.items.push(Item::Text {
                x: marker_x,
                baseline_y: marker_baseline,
                text: label.clone(),
                font,
                color: if head_revealed {
                    caption
                } else {
                    ctx.style.colors.marker
                },
            });
            out.items.push(Item::Label {
                rect: Rect::new(marker_x, line_top, w, typo.body.line_height),
                text: label,
            });
        } else if let Some(checked) = checked {
            let z = typo.z();
            let size = 16.0 * z;
            let top = line_top + ((typo.body.line_height - size) / 2.0).max(0.0);
            let rect = Rect::new(marker_x, top, size, size);
            out.items.push(Item::Task {
                rect: Rect::new(
                    marker_x,
                    line_top,
                    spec.marker_offset,
                    typo.body.line_height,
                ),
                checked,
                block: out.id,
                start: task_marker_start(ctx.source, item.source.clone()),
                label: task_label(item),
            });
            if head_revealed {
                let font = Font::ui(spec.marker_size);
                out.items.push(Item::Text {
                    x: marker_x,
                    baseline_y: marker_baseline(),
                    text: if checked { "[x]" } else { "[ ]" }.to_owned(),
                    font,
                    color: caption,
                });
            } else {
                out.items.push(Item::Checkbox {
                    rect,
                    checked,
                    radius: 4.0 * z,
                    stroke: 1.0f32.max(z),
                    tick: 1.75 * z,
                    checked_fill: ctx.style.colors.link,
                    border: ctx.style.colors.task_border,
                });
            }
        } else if head_revealed {
            let font = Font::ui(spec.marker_size);
            out.items.push(Item::Text {
                x: text_x - spec.marker_offset,
                baseline_y: marker_baseline(),
                text: "-".to_owned(),
                font,
                color: caption,
            });
        } else {
            let color = ctx.style.colors.marker;
            let cy = line_top + typo.body.line_height / 2.0;
            let dot = spec.dot_size;
            let dot_x = text_x - spec.marker_offset;
            let cx = dot_x + dot / 2.0;
            match env.list_depth % 3 {
                0 => out.items.push(Item::Fill {
                    rect: Rect::new(dot_x, cy - dot / 2.0, dot, dot),
                    color,
                    radius: dot / 2.0,
                }),
                1 => {
                    let stroke = 1.0f32.max(typo.z());
                    out.items.push(Item::Ring {
                        center: (cx, cy),
                        radius: ((dot - stroke) / 2.0).max(0.0),
                        width: stroke,
                        color,
                    });
                }
                _ => {
                    let square = spec.square_size;
                    out.items.push(Item::Fill {
                        rect: Rect::new(cx - square / 2.0, cy - square / 2.0, square, square),
                        color,
                        radius: 0.0,
                    });
                }
            }
        }
        for (child_index, child) in item.children.iter().enumerate() {
            if child_index > 0 {
                y += spec.item_gap;
            }
            let (child_origin, child_width) = match &child.family {
                LayoutFamily::List { .. } => (origin_x, width),
                _ => (text_x, avail),
            };
            let h = super::layout::layout_block_into(
                ctx,
                out,
                child,
                child_origin,
                y,
                child_width,
                item_env,
            );
            y += h;
        }
        if item.children.is_empty() {
            y += typo.body.line_height;
        }
    }
    (y - origin_y).max(typo.body.line_height)
}
