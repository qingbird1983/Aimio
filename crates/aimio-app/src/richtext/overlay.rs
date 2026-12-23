//! 编辑页覆盖层绘制：选区高亮（文本之下）与光标/IME 预编辑（文本之上）。
//! 几何全部来自核心 `query`（`selection_rects`/`caret_rect`），不自行排版。

use aimio_markdown::document::DocSelection;
use aimio_markdown::query;
use aimio_markdown::scene::Rect as CoreRect;
use cpui::{Color, Painter, Rect};

use crate::md_base::CpuiText;
use crate::preview::document_theme::ReadingStyle;

pub(crate) fn paint_selection(
    p: &mut Painter<'_>,
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    selection: &DocSelection,
    color: Color,
) {
    if selection.is_empty() {
        return;
    }
    for rect in query::selection_rects(laid, engine, selection) {
        p.rect(Rect::new(rect.x, rect.y, rect.width, rect.height), color);
    }
}

fn caret_rect(
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    selection: &DocSelection,
    line_h: f32,
) -> Option<CoreRect> {
    if laid.blocks.is_empty() {
        return Some(CoreRect::new(0.0, 0.0, 2.0, line_h));
    }
    query::caret_rect(laid, engine, &selection.caret)
}

/// 在基座场景绘制之后叠加 IME 预编辑下划线（预编辑文本已由基座排版占位）与光标矩形。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_caret(
    p: &mut Painter<'_>,
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    selection: &DocSelection,
    preedit: Option<&DocSelection>,
    style: &ReadingStyle,
    caret_visible: bool,
    ink: Color,
) {
    if let Some(preedit) = preedit {
        let muted = style.colors.caption;
        for rect in query::selection_rects(laid, engine, preedit) {
            let y = rect.y + rect.height - 1.5;
            p.line((rect.x, y), (rect.x + rect.width, y), 1.0, muted);
        }
    }
    let line_h = style.typo.body.line_height;
    let Some(rect) = caret_rect(laid, engine, selection, line_h) else {
        return;
    };
    let caret_rect = Rect::new(rect.x, rect.y, 2.0, rect.height.max(1.0));
    p.ime_caret(caret_rect);
    if caret_visible {
        p.rect(caret_rect, ink);
    }
}
