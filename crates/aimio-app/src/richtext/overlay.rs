//! 编辑页覆盖层绘制：选区高亮（文本之下）与光标/IME 预编辑（文本之上）。
//! 几何全部来自核心 `query`（`selection_rects`/`caret_rect`），不自行排版。

use aimio_markdown::query;
use aimio_markdown::scene::{FontSpec as CoreFont, Rect as CoreRect};
use aimio_richtext::DocSelection;
use cpui::{Color, FontSystem, Painter, Rect};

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

fn font_box(fonts: &FontSystem, font: cpui::Font) -> (f32, f32) {
    let metrics = fonts.metrics(font);
    let own = if metrics.cap_height > 0.0 {
        (metrics.ascent + metrics.descent + metrics.cap_height) / 2.0
    } else {
        metrics.ascent
    };
    (own, metrics.cap_height)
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

/// 在基座场景绘制之后叠加 IME 预编辑文字与光标矩形（仅聚焦时调用）。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_caret(
    p: &mut Painter<'_>,
    laid: &crate::md_base::LaidDoc,
    engine: &CpuiText<'_>,
    selection: &DocSelection,
    fonts: &FontSystem,
    style: &ReadingStyle,
    caret_visible: bool,
    ink: Color,
) {
    let line_h = style.typo.body.line_height;
    let Some(rect) = caret_rect(laid, engine, selection, line_h) else {
        return;
    };
    let core_font = CoreFont::ui(style.typo.body.size);
    let font = crate::md_base::cpui_font(&core_font);
    let preedit = p
        .ime()
        .map(|ime| ime.preedit().to_owned())
        .unwrap_or_default();
    let mut caret_x = rect.x;
    if !preedit.is_empty() {
        let muted = style.colors.caption;
        let (own, _) = font_box(fonts, font);
        let metrics = fonts.metrics(font);
        let baseline = if metrics.cap_height > 0.0 {
            rect.y + (rect.height + metrics.cap_height) / 2.0
        } else {
            rect.y + (rect.height - metrics.ascent - metrics.descent) / 2.0 + metrics.ascent
        };
        let ty = baseline - own;
        p.text(font, (rect.x, ty), &preedit, muted);
        let width = p.measure(font, &preedit);
        let underline = ty + font.size + 2.0;
        p.line((rect.x, underline), (rect.x + width, underline), 1.0, muted);
        caret_x = rect.x + width;
    }
    let caret_rect = Rect::new(caret_x, rect.y, 2.0, rect.height.max(1.0));
    p.ime_caret(caret_rect);
    if caret_visible {
        p.rect(caret_rect, ink);
    }
}
