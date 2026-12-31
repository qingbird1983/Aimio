//! 只读预览选区高亮与折叠光标标记绘制（Phase-29 M4）。
//!
//! 读取唯一规范选区（源字节）；非空画选区高亮，折叠选区（anchor == caret）画 2px
//! 正文色折叠光标竖条（与源码编辑器同口径，不闪烁、不接收输入）。

use aimio_markdown::document::{RichDoc, SourceSelection};
use aimio_markdown::query;
use aimio_markdown::scene::Rect as CoreRect;
use cpui::{Rect, Ui};

use crate::md_base::{CpuiText, LaidDoc};

fn cpui_rect(rect: &CoreRect) -> Rect {
    Rect::new(rect.x, rect.y, rect.width, rect.height)
}

/// 叠加层选区高亮 / 折叠光标绘制（内容坐标；由 `Md` 覆盖层 canvas 容器平移）。
#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    ui: &mut Ui<'_>,
    rich: &RichDoc,
    laid: &LaidDoc,
    engine: &CpuiText<'_>,
    selection: SourceSelection,
    viewport: (f32, f32),
    page_top: f32,
    width: f32,
    total_h: f32,
) {
    if selection.is_empty() {
        if let Some(rect) = query::caret_rect_for_source(rich, laid, engine, selection.caret) {
            let color = crate::preview::document_theme::colors(ui.theme().is_dark()).text;
            ui.column()
                .absolute()
                .left(0.0)
                .top(page_top)
                .w(width)
                .h(total_h)
                .children(|ui| {
                    ui.canvas(width, total_h)
                        .pointer_events_none()
                        .paint(move |p| {
                            p.rect(cpui_rect(&rect), color);
                        });
                });
        }
        return;
    }
    let (Some(anchor), Some(caret)) = (
        query::source_to_reading_pos(rich, laid, selection.anchor),
        query::source_to_reading_pos(rich, laid, selection.caret),
    ) else {
        return;
    };
    // 视口过滤下推到查询层（审计 27·4）：视口外行不再逐行测量
    let rects = query::text_selection_rects(laid, engine, anchor, caret, Some(viewport));
    let color = ui.theme().selection;
    let highlight: Vec<Rect> = rects
        .into_iter()
        .filter(|r| r.y + r.height >= viewport.0 && r.y <= viewport.1)
        .map(|r| cpui_rect(&r))
        .collect();
    if highlight.is_empty() {
        return;
    }
    ui.column()
        .absolute()
        .left(0.0)
        .top(page_top)
        .w(width)
        .h(total_h)
        .children(|ui| {
            ui.canvas(width, total_h)
                .pointer_events_none()
                .paint(move |p| {
                    for rect in &highlight {
                        p.rect(*rect, color);
                    }
                });
        });
}
