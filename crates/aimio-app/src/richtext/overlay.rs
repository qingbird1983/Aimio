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

/// 光标逻辑锚点（位置与高度）：视图层先用它推进平滑光标，再把平滑后的位置交给绘制。
/// 光标竖条取落点文字的字高（按标题/正文/代码等实际字号，不超过行高）并在行盒内垂直居中。
pub(crate) fn caret_anchor(
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    selection: &DocSelection,
    line_h: f32,
    fallback_size: f32,
) -> Option<CoreRect> {
    let fallback_h = (fallback_size * 1.25).clamp(1.0, line_h.max(1.0));
    if laid.blocks.is_empty() {
        return Some(CoreRect::new(
            0.0,
            (line_h - fallback_h) / 2.0,
            2.0,
            fallback_h,
        ));
    }
    let mut rect = query::caret_rect(laid, engine, &selection.caret)?;
    let font_size = query::caret_font_size(laid, &selection.caret).unwrap_or(fallback_size);
    let height = (font_size * 1.25).clamp(1.0, rect.height.max(1.0));
    rect.y += (rect.height - height) / 2.0;
    rect.height = height;
    Some(rect)
}

/// 在基座场景绘制之后叠加 IME 预编辑下划线（预编辑文本已由基座排版占位）与光标矩形。
/// `anchor` 是逻辑光标矩形（IME 定位保持即时），`shown` 是平滑后的绘制位置与高度。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_caret(
    p: &mut Painter<'_>,
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    preedit: Option<&DocSelection>,
    style: &ReadingStyle,
    caret_visible: bool,
    ink: Color,
    anchor: CoreRect,
    shown: (f32, f32, f32),
) {
    if let Some(preedit) = preedit {
        let muted = style.colors.caption;
        for rect in query::selection_rects(laid, engine, preedit) {
            let y = rect.y + rect.height - 1.5;
            p.line((rect.x, y), (rect.x + rect.width, y), 1.0, muted);
        }
    }
    let height = anchor.height.max(1.0);
    p.ime_caret(Rect::new(anchor.x, anchor.y, 2.0, height));
    if caret_visible {
        p.rect(Rect::new(shown.0, shown.1, 2.0, shown.2.max(1.0)), ink);
    }
}
