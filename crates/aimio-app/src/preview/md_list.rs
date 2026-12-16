//! 列表与任务勾选行渲染（Phase-6 W3：任务框可点击回写，从 `md_view` 拆出守 600 行）。

use std::path::Path;

use aimio_i18n::t;
use aimio_md::{Document, Node, NodeKind};
use cpui::{Rect, Ui};

use crate::preview::code::CodeCtx;
use crate::preview::document_theme::ReadingStyle;
use crate::preview::md_inline::plain_text;
use crate::preview::md_view::{LinkClick, render_block};

/// 列表的编号方式（决定行首标记）。
enum ListMarker {
    /// 有序：`1.`、`2.`…（从 `start` 或 1 计数）。
    Ordered { start: Option<u32> },
    /// 无序圆点；任务勾选由 item 的 checked 覆盖。
    Unordered,
}

/// 列表：有序编号 / 无序圆点 / 任务勾选；嵌套子列表缩进。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_list(
    ui: &mut Ui<'_>,
    base: &Path,
    doc: &Document,
    node: &Node,
    colors: &ReadingStyle,
    depth: usize,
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
    let indent = colors.typo.list.indent * depth as f32;
    ui.column()
        .w_fill()
        .gap(colors.typo.list.item_gap)
        .pl(indent)
        .children(|ui| {
            for (index, item) in node.children().iter().enumerate() {
                let checked = match item.kind() {
                    NodeKind::ListItem { checked, .. } => *checked,
                    _ => None,
                };
                let task_start = checked.and_then(|_| task_checkbox_start(doc, item));
                let text_marker = match checked {
                    Some(true) => "☑ ".to_owned(),
                    Some(false) => "☐ ".to_owned(),
                    None => match &marker {
                        ListMarker::Ordered { start } => {
                            let number = start.unwrap_or(1).saturating_add(index as u32);
                            format!("{number}. ")
                        }
                        ListMarker::Unordered => "• ".to_owned(),
                    },
                };
                // ArcMD：已完成任务文本用 TaskDone 色 + 删除线。
                let mut item_style = *colors;
                if checked == Some(true) {
                    item_style.colors.text = colors.task_done;
                    item_style.strike = true;
                }
                ui.row().w_fill().children(|ui| {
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
                        _ => {
                            ui.text(text_marker)
                                .text_color(colors.marker)
                                .text_size(colors.typo.list.marker_size)
                                .line_height(colors.typo.body.line_height);
                        }
                    }
                    ui.column()
                        .w_fill()
                        .gap(colors.typo.list.item_gap)
                        .children(|ui| {
                            for part in item.children() {
                                render_block(
                                    ui,
                                    base,
                                    doc,
                                    part,
                                    &item_style,
                                    depth + 1,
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

/// 自绘任务框（ArcMD：14z 方框，未完成边框 `task_border`，已完成填 `task_done` + 对勾）。
/// 返回是否点击；点击由调用方记进 `links`（原文预览回写，译文视图忽略）。
fn task_checkbox(ui: &mut Ui<'_>, checked: bool, colors: &ReadingStyle, label: &str) -> bool {
    let z = colors.typo.body.size / 16.;
    let line_height = colors.typo.body.line_height;
    let size = 14. * z;
    let width = size + 8. * z;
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
        let background = p.theme().background;
        let x = 0.5;
        let y = ((line_height - size) / 2.0).max(0.0);
        let rect = Rect::new(x, y, size, size);
        if checked {
            p.rounded(rect, 3.0 * z, colors.task_done);
            let cy = y + size * 0.5;
            p.line(
                (x + size * 0.24, cy + size * 0.02),
                (x + size * 0.43, cy + size * 0.22),
                1.6 * z,
                background,
            );
            p.line(
                (x + size * 0.43, cy + size * 0.22),
                (x + size * 0.78, cy - size * 0.22),
                1.6 * z,
                background,
            );
        } else {
            p.rounded(rect, 3.0 * z, colors.task_border);
            let inset = 1.4 * z;
            p.rounded(
                Rect::new(
                    x + inset,
                    y + inset,
                    (size - 2.0 * inset).max(0.0),
                    (size - 2.0 * inset).max(0.0),
                ),
                2.0 * z,
                background,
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
}
