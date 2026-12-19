//! 列表与任务勾选行渲染（Phase-6 W3：任务框可点击回写，从 `md_view` 拆出守 600 行）。

use std::path::Path;

use aimio_i18n::t;
use aimio_md::{Document, Node, NodeKind};
use cpui::{Color, LineCap, LineJoin, Rect, StrokeStyle, Ui};

use crate::preview::code::CodeCtx;
use crate::preview::document_theme::ReadingStyle;
use crate::preview::md_inline::plain_text;
use crate::preview::md_view::{LinkClick, render_block};

/// 列表的编号方式（决定行首标记）。
enum ListMarker {
    /// 有序：顶层 `1.`、嵌套 `a.`/`i.` 循环（从 `start` 或 1 计数）。
    Ordered { start: Option<u32> },
    /// 无序实心圆/空心圆/实心方块循环；任务勾选由 item 的 checked 覆盖。
    Unordered,
}

/// 有序列表标记文本（ArcMD `listNumber`）：层级 %3 → 十进制 / 小写字母 / 小写罗马数字。
pub(crate) fn ordered_label(ordinal: u32, level: usize) -> String {
    let n = ordinal.max(1);
    match level % 3 {
        1 => {
            let mut n = n;
            let mut out = String::new();
            while n > 0 {
                n -= 1;
                out.insert(0, (b'a' + (n % 26) as u8) as char);
                n /= 26;
            }
            format!("{out}.")
        }
        2 => {
            let mut n = n;
            let mut out = String::new();
            for (value, digit) in [
                (1000, "m"),
                (900, "cm"),
                (500, "d"),
                (400, "cd"),
                (100, "c"),
                (90, "xc"),
                (50, "l"),
                (40, "xl"),
                (10, "x"),
                (9, "ix"),
                (5, "v"),
                (4, "iv"),
                (1, "i"),
            ] {
                while n >= value {
                    out.push_str(digit);
                    n -= value;
                }
            }
            format!("{out}.")
        }
        _ => format!("{n}."),
    }
}

/// 列表：有序编号 / 无序圆点（按层级换形）/ 任务勾选；嵌套子列表随内容列缩进。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_list(
    ui: &mut Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    links: &mut Option<LinkClick>,
    code: &mut CodeCtx<'_>,
) {
    let marker = match node.kind() {
        NodeKind::List {
            ordered: true,
            start,
            ..
        } => ListMarker::Ordered { start: *start },
        _ => ListMarker::Unordered,
    };
    let spec = colors.typo.list;
    let level = colors.list_depth;
    let line_height = colors.typo.body.line_height;
    ui.column().w_fill().gap(spec.item_gap).children(|ui| {
        for (index, item) in node.children().iter().enumerate() {
            let checked = match item.kind() {
                NodeKind::ListItem { checked, .. } => *checked,
                _ => None,
            };
            let task_start = checked.and_then(|_| task_checkbox_start(doc, item));
            // ArcMD：已完成任务文本用 TaskDone 色 + 删除线。
            let mut item_style = *colors;
            item_style.list_depth = level + 1;
            if item_style.content_width > 0.0 {
                item_style.content_width = (item_style.content_width - spec.indent).max(1.0);
            }
            if checked == Some(true) {
                item_style.colors.text = colors.task_done;
                item_style.strike = true;
            }
            ui.row().w_fill().items_start().children(|ui| {
                match (checked, task_start) {
                    (Some(checked), Some(start)) => {
                        let label = t!(
                            "preview-task-toggle",
                            text = plain_text(item).trim().to_owned()
                        );
                        if task_checkbox(ui, checked, colors, &label) {
                            *links = Some(LinkClick::Task { start });
                        }
                    }
                    _ => match &marker {
                        ListMarker::Ordered { start } => {
                            let number = start.unwrap_or(1).saturating_add(index as u32).max(1);
                            ui.column().w(spec.indent).h(line_height).children(|ui| {
                                ui.text(ordered_label(number, level))
                                    .absolute()
                                    .right(spec.marker_right)
                                    .top(0.)
                                    .text_color(colors.marker)
                                    .text_size(spec.marker_size)
                                    .line_height(line_height)
                                    .tabular_nums(true);
                            });
                        }
                        ListMarker::Unordered => {
                            let color = colors.marker;
                            let dot_x = spec.indent - spec.marker_offset;
                            let dot = spec.dot_size;
                            let stroke = 1f32.max(colors.typo.body.size / 16.);
                            let square = spec.square_size;
                            ui.canvas(spec.indent, line_height).paint(move |p| {
                                let cy = line_height / 2.;
                                let cx = dot_x + dot / 2.;
                                match level % 3 {
                                    0 => p.rounded(
                                        Rect::new(dot_x, cy - dot / 2., dot, dot),
                                        dot / 2.,
                                        color,
                                    ),
                                    1 => p.circle(
                                        (cx, cy),
                                        ((dot - stroke) / 2.).max(0.),
                                        stroke,
                                        color,
                                    ),
                                    _ => p.rounded(
                                        Rect::new(
                                            cx - square / 2.,
                                            cy - square / 2.,
                                            square,
                                            square,
                                        ),
                                        0.,
                                        color,
                                    ),
                                }
                            });
                        }
                    },
                }
                ui.column().w_fill().gap(spec.item_gap).children(|ui| {
                    for part in item.children() {
                        render_block(
                            ui,
                            base,
                            doc,
                            part,
                            &item_style,
                            colors.list_depth + 1,
                            links,
                            code,
                        );
                    }
                });
            });
        }
    });
}

/// 任务框在原文里的字节偏移（`[ ]` / `[x]` / `[X]`）；列表项首行内查找。
fn task_checkbox_start(doc: &Document, item: &Node) -> Option<usize> {
    let raw = doc.slice(item);
    let head = raw.split('\n').next().unwrap_or(raw);
    // 取三种标记里第一个出现的位置：已勾选项正文里常有字面 `[ ]`，不能按标记种类排序找。
    let relative = ["[ ]", "[x]", "[X]"]
        .into_iter()
        .filter_map(|marker| head.find(marker))
        .min()?;
    Some(item.range().start + relative)
}

/// 自绘任务框（ArcMD 口径：16z 方框圆角 4z；未完成细边 `task_border`，已完成填 `link` 浅蓝 +
/// 白对勾）。描边走 `stroke_path` 保证四边等宽清晰。返回是否点击；点击由调用方记进 `links`
/// （原文预览回写，译文视图忽略）。
fn task_checkbox(ui: &mut Ui<'_>, checked: bool, colors: &ReadingStyle, label: &str) -> bool {
    let z = colors.typo.body.size / 16.;
    let line_height = colors.typo.body.line_height;
    let size = 16. * z;
    let radius = 4. * z;
    // 与无序圆点 / 有序序号共用同一标记列宽，任务正文和列表正文左对齐。
    let width = colors.typo.list.indent;
    let colors = *colors;
    let canvas = ui
        .canvas(width, line_height)
        .aria_role(cpui::accesskit::Role::CheckBox)
        .aria_label(label);
    let canvas = if colors.still {
        canvas.pointer_events_none()
    } else {
        canvas
    };
    let response = canvas.paint(move |p| {
        let x = 0.;
        let y = ((line_height - size) / 2.0).max(0.0);
        let rect = Rect::new(x, y, size, size);
        if checked {
            // 实心块比细字更显饱和，用较轻的品牌蓝（link）追平序号文字观感。
            p.rounded(rect, radius, colors.link);
            let mut check = cpui::Path::new();
            check
                .move_to(x + size * 0.26, y + size * 0.52)
                .line_to(x + size * 0.43, y + size * 0.68)
                .line_to(x + size * 0.74, y + size * 0.34);
            p.stroke_path(
                &check,
                StrokeStyle::new(1.75 * z)
                    .cap(LineCap::Round)
                    .join(LineJoin::Round),
                Color::hex(0xffffffff),
            );
        } else {
            let stroke = 1f32.max(z);
            let inset = stroke / 2.0;
            let mut outline = cpui::Path::new();
            outline.rounded_rect(
                Rect::new(
                    x + inset,
                    y + inset,
                    (size - stroke).max(0.0),
                    (size - stroke).max(0.0),
                ),
                (radius - inset).max(0.0),
            );
            p.stroke_path(
                &outline,
                StrokeStyle::new(stroke).join(LineJoin::Round),
                colors.task_border,
            );
        }
    });
    !colors.still && response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_offset_prefers_earliest_marker() {
        let doc = Document::parse("- [x] write [ ] here\n").unwrap();
        let item = &doc.blocks()[0].children()[0];
        let start = task_checkbox_start(&doc, item).expect("task checkbox");
        assert_eq!(&doc.source()[start..start + 3], "[x]");
    }

    #[test]
    fn ordered_labels_cycle_decimal_alpha_roman_by_level() {
        // 顶层十进制、二级小写字母、三级小写罗马数字（ArcMD listNumber）。
        assert_eq!(ordered_label(1, 0), "1.");
        assert_eq!(ordered_label(12, 0), "12.");
        assert_eq!(ordered_label(1, 1), "a.");
        assert_eq!(ordered_label(26, 1), "z.");
        assert_eq!(ordered_label(27, 1), "aa.");
        assert_eq!(ordered_label(28, 1), "ab.");
        assert_eq!(ordered_label(1, 2), "i.");
        assert_eq!(ordered_label(4, 2), "iv.");
        assert_eq!(ordered_label(14, 2), "xiv.");
        assert_eq!(ordered_label(2024, 2), "mmxxiv.");
        // 层级循环回十进制，且 0 收敛为 1。
        assert_eq!(ordered_label(3, 3), "3.");
        assert_eq!(ordered_label(0, 0), "1.");
    }
}
