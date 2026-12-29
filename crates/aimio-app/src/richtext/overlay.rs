//! 编辑页覆盖层绘制：选区高亮（文本之下）与光标/IME 预编辑（文本之上）。
//! 几何全部来自核心 `query`（`selection_rects`/`caret_rect`），不自行排版。

use aimio_markdown::document::DocSelection;
use aimio_markdown::query;
use aimio_markdown::scene::Rect as CoreRect;
use cpui::{Color, Painter, Path, Rect, StrokeStyle};

use crate::md_base::CpuiText;
use crate::preview::document_theme::ReadingStyle;

/// 媒体悬停 chrome（发丝 1px accent 焦点环 + 按钮组）：几何全部来自排版槽，按瞬时状态绘制，
/// 不触发布局重排；绘制在画布 ops 之上（媒体元素先绘制、画布后绘制）。
pub(crate) fn paint_media_chrome(
    p: &mut Painter<'_>,
    laid: &crate::md_base::LaidDoc,
    ui: &crate::md_base::UiState,
    style: &ReadingStyle,
) {
    let colors = style.colors;
    let accent = p.theme().accent;
    for (bi, block) in laid.blocks.iter().enumerate() {
        let Some(&top) = laid.tops.get(bi) else {
            continue;
        };
        let state = ui.of(block.id);
        for (index, slot) in block.media.iter().enumerate() {
            // Mermaid 归代码家族卡片（块级框承担）；块公式与行内公式统一浮层编辑、无源码卡，
            // 两者都不画媒体槽悬停焦点环。
            if matches!(
                slot.kind,
                aimio_markdown::typeset::MediaKind::Mermaid
                    | aimio_markdown::typeset::MediaKind::Math
            ) {
                continue;
            }
            let hovered = ui.media_hover == Some((block.id, index as u32));
            let open = slot.source.is_some() && state.source_open_media(index, block.block_source);
            let reveal = if open { state.source_reveal } else { 0 };
            if !hovered && reveal == 0 {
                continue;
            }
            let ring = slot.ring_rect;
            let (x0, y0) = (ring.x.round(), (top + ring.y).round());
            let (x1, y1) = (
                (ring.x + ring.width).round(),
                (top + ring.y + ring.height).round(),
            );
            let (w, h) = ((x1 - x0 - 1.0).max(0.0), (y1 - y0 - 1.0).max(0.0));
            if w > 0.0 && h > 0.0 {
                let mut path = Path::new();
                path.rounded_rect(Rect::new(x0 + 0.5, y0 + 0.5, w, h), slot.ring_radius);
                p.stroke_path(&path, StrokeStyle::new(1.0), accent);
            }
            for button in &slot.buttons {
                let rect = Rect::new(
                    button.rect.x,
                    top + button.rect.y,
                    button.rect.width,
                    button.rect.height,
                );
                // 媒体按钮会叠在图片/徽标上：底色取不透明 token，避免图形透出导致图标看不清。
                let bg = if ui.media_action_hover == Some((block.id, button.kind)) {
                    colors.code_border_hover
                } else {
                    colors.code_fill
                };
                p.rounded(rect, 6.0, bg);
                let icon = match button.kind {
                    aimio_markdown::scene::ActionKind::MediaZoom => cpui::IconName::Expand,
                    aimio_markdown::scene::ActionKind::MediaSourceToggle => {
                        if open {
                            cpui::IconName::Close
                        } else {
                            cpui::IconName::AngleBrackets
                        }
                    }
                    _ => continue,
                };
                let inset = ((rect.w - 16.0) * 0.5).max(0.0);
                let top_inset = ((rect.h - 16.0) * 0.5).max(0.0);
                p.icon(
                    icon,
                    Rect::new(rect.x + inset, rect.y + top_inset, 16.0, 16.0),
                    colors.code_header_ink,
                );
            }
        }
    }
}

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
