//! 媒体悬停 chrome（1px accent 发丝焦点环 + 按钮组）绘制：编辑页与阅读预览共用（Q-245）。
//! 几何全部来自排版槽（`LaidBlock.media`），按瞬时 `UiState.media_hover` 绘制，不触发布局重排。

use cpui::{Painter, Path, Rect, StrokeStyle};

use crate::preview::document_theme::ReadingStyle;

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
            let expanded = laid.key.display.is_expanded(block.id);
            let open = slot.source.is_some()
                && state.source_open_media(index, block.block_source, expanded);
            let reveal = if open { 1000 } else { 0 };
            if !hovered && reveal == 0 {
                continue;
            }
            // 没有任何按钮的空媒体槽（如占位图）不画悬停焦点环（审计 45 附录）。
            if slot.buttons.is_empty() && !open {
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
