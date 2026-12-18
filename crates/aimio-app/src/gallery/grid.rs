//! 宫格网格几何与纯渲染（真实页与转场快照同一条管线；自 `gallery/mod.rs` 拆出守体积）。

use aimio_i18n::t;
use cpui::Ui;

use super::CARD_RATIO;
use super::card::{CardButtons, card_view};
use super::data::Card;
use super::thumb;
use super::{DOCUMENT_GAP, FOLDER_GAP, GRID_PAD_Y, ROW_PAD};

/// 网格几何(gallery-cards §1):列数、卡宽、纸高、行高。
pub(crate) struct GridGeometry {
    pub(crate) gap: f32,
    pub(crate) cols: usize,
    pub(crate) card_w: f32,
    pub(crate) paper_h: f32,
    pub(crate) row_h: f32,
}

/// 由网格体宽与是否含文件夹层推导几何:目标列宽 240(宽)/160(窄)、断点 200,
/// 宽 ≥4 列、窄 1~3 列;行高在有文件夹层时 ×1/0.94。
pub(crate) fn grid_geometry(body: f32, has_folders: bool) -> GridGeometry {
    let gap = if has_folders {
        FOLDER_GAP
    } else {
        DOCUMENT_GAP
    };
    let capacity = |width: f32| ((body + gap) / (width + gap)).floor() as usize;
    let cols = if capacity(200.) >= 4 {
        capacity(240.).max(4)
    } else {
        capacity(160.).clamp(1, 3)
    };
    let card_w = ((body - gap * (cols - 1) as f32) / cols as f32)
        .floor()
        .max(1.);
    let paper_h = card_w * CARD_RATIO;
    let row_h = if has_folders { paper_h / 0.94 } else { paper_h };
    GridGeometry {
        gap,
        cols,
        card_w,
        paper_h,
        row_h,
    }
}

/// 宫格网格的纯渲染(真实页与转场快照同一条管线;动作/交互在真实页外层处理)。
pub(crate) fn render_grid(
    ui: &mut Ui<'_>,
    cards: &[Card],
    body: f32,
    viewport_h: Option<f32>,
    mut thumbs: Option<&mut thumb::ThumbLayer<'_>>,
    menus: &mut crate::ui::menu_system::MenuSystem,
) {
    if cards.is_empty() {
        ui.column()
            .w_fill()
            .h_fill()
            .items_center()
            .justify_center()
            .children(|ui| {
                ui.text(t!("workspace-gallery-empty")).muted();
            });
        return;
    }
    let has_folders = cards.iter().any(|card| card.dir);
    let grid = grid_geometry(body, has_folders);
    ui.column()
        .w_fill()
        .pt(GRID_PAD_Y)
        .pb(GRID_PAD_Y)
        .gap(grid.gap)
        .children(|ui| {
            for (row_index, row) in cards.chunks(grid.cols).enumerate() {
                let row_top = GRID_PAD_Y + row_index as f32 * (grid.row_h + grid.gap);
                if viewport_h.is_some_and(|height| row_top > height + grid.gap) {
                    break;
                }
                ui.row()
                    .w_fill()
                    .px(ROW_PAD)
                    .gap(grid.gap)
                    .items_end()
                    .children(|ui| {
                        for card in row {
                            let height = if card.dir { grid.row_h } else { grid.paper_h };
                            card_view(
                                ui,
                                card,
                                grid.card_w,
                                height,
                                false,
                                CardButtons::for_card(card.dir),
                                thumbs.as_deref_mut(),
                                menus,
                            );
                        }
                    });
            }
        });
}
