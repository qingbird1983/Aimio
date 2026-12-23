//! 宫格槽位布局（即时几何 + 可见行窗口化）。
//!
//! 2026-12-23 移除 W3 布局过渡（卡宽弹簧 / 槽位滑入滑出 / 类型交叉淡化）：拖动窗口或侧栏时
//! 动画总慢于指针、断点处还叠加滑入滑出跳变；改为与 quiet-md 文件夹页同口径的即时布局——
//! 每帧由网格体宽直接算列数/卡宽/行高，重排当帧生效，只保留可见行附近的槽位（大目录窗口化）。
//! 卡片悬停姿态是卡片自身弹簧（`card/mod.rs`），不受影响。

use std::path::{Path, PathBuf};

use super::GRID_PAD_Y;
use super::data::Card;

pub(crate) struct Slot {
    pub(crate) col: usize,
    pub(crate) row: usize,
    pub(crate) card: Card,
}

/// 本帧布局几何：由 [`State::update`] 返回，`gallery::render` 按它绝对定位槽位。
#[derive(Clone, Copy)]
pub(crate) struct FrameGeometry {
    pub(crate) card_w: f32,
    pub(crate) paper_h: f32,
    pub(crate) row_h: f32,
    pub(crate) gap: f32,
    pub(crate) content_h: f32,
}

/// 宫格布局状态（挂 `App`；切目录时重置槽位）。
#[derive(Default)]
pub(crate) struct State {
    dir: Option<PathBuf>,
    slots: Vec<Slot>,
}

impl State {
    /// 由当前网格体宽即时算出本帧几何，并刷新可见行附近的槽位。
    ///
    /// - `dir`：当前宫格目录（变化即重置槽位）；
    /// - `body`：网格体宽（窗口宽 − 侧栏 − 左右行距）；
    /// - `scroll_offset` / `viewport_h`：用于只维护可见行附近槽位（保持大目录窗口化）。
    pub(crate) fn update(
        &mut self,
        dir: Option<&Path>,
        body: f32,
        cards: &[Card],
        has_folders: bool,
        scroll_offset: f32,
        viewport_h: f32,
    ) -> FrameGeometry {
        if self.dir.as_deref() != dir {
            self.dir = dir.map(Path::to_path_buf);
            self.slots.clear();
        }

        let grid = super::grid_geometry(body, has_folders);
        let row_height = if has_folders {
            grid.row_h
        } else {
            grid.paper_h
        };
        let row_stride = grid.row_h + grid.gap;
        let row_count = if cards.is_empty() {
            0
        } else {
            cards.len().div_ceil(grid.cols)
        };
        let content_h = GRID_PAD_Y * 2.
            + row_count as f32 * row_height
            + row_count.saturating_sub(1) as f32 * grid.gap;

        // 只维护可见行附近（上一帧滚动 + 上下各一行余量）的槽位；按 (row, col) 顺序声明，
        // 卡片弹簧等 `ui.local` 状态的 id 派生自声明位置计数，顺序稳定不随滚动漂移。
        let first_row =
            (((scroll_offset - GRID_PAD_Y).max(0.)) / row_stride.max(1.)).floor() as usize;
        let start_row = first_row.saturating_sub(1).min(row_count);
        let end_row =
            (start_row + ((viewport_h / row_stride.max(1.)).ceil() as usize + 2)).min(row_count);
        self.slots.clear();
        for row in start_row..end_row {
            for col in 0..grid.cols {
                let index = row * grid.cols + col;
                if index < cards.len() {
                    self.slots.push(Slot {
                        col,
                        row,
                        card: cards[index].clone(),
                    });
                }
            }
        }

        FrameGeometry {
            card_w: grid.card_w,
            paper_h: grid.paper_h,
            row_h: grid.row_h,
            gap: grid.gap,
            content_h,
        }
    }

    pub(crate) fn slots(&self) -> &[Slot] {
        &self.slots
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(index: usize, dir: bool) -> Card {
        Card {
            path: PathBuf::from(format!("card-{index}.md")),
            dir,
            name: format!("card-{index}"),
            count_label: String::new(),
            front: None,
            layers: 0,
        }
    }

    /// 前 3 张为文件夹卡、其余文档卡（与真实宫格同一卡型分布）。
    fn cards() -> Vec<Card> {
        (0..9).map(|index| card(index, index < 3)).collect()
    }

    fn step(
        state: &mut State,
        body: f32,
        cards: &[Card],
        scroll_offset: f32,
        viewport_h: f32,
    ) -> FrameGeometry {
        state.update(
            Some(Path::new("dir")),
            body,
            cards,
            true,
            scroll_offset,
            viewport_h,
        )
    }

    #[test]
    fn column_change_reflows_immediately_without_animation_state() {
        let cards = cards();
        let mut state = State::default();
        let two = step(&mut state, 472., &cards, 0., 2000.);
        let two_grid = super::super::grid_geometry(472., true);
        assert_eq!(two_grid.cols, 2);
        assert_eq!(two.card_w, two_grid.card_w);
        assert_eq!(state.slots.len(), 9);

        let three = step(&mut state, 652., &cards, 0., 2000.);
        let three_grid = super::super::grid_geometry(652., true);
        assert_eq!(three_grid.cols, 3);
        assert_eq!(three.card_w, three_grid.card_w);
        assert_eq!(state.slots.len(), 9);
        // 列按新宽度即时重排：槽位 (2,0) 就是第 3 张卡，无滑入/淡入延迟。
        let third = state
            .slots
            .iter()
            .find(|slot| slot.col == 2 && slot.row == 0)
            .expect("third column slot reflows in place");
        assert!(third.card == cards[2]);
        // 槽位 (0,1) 在新列数下即时换成第 4 张卡（文件夹区切到文档区）。
        let below = state
            .slots
            .iter()
            .find(|slot| slot.col == 0 && slot.row == 1)
            .expect("second row slot exists");
        assert!(below.card == cards[3]);
    }

    #[test]
    fn narrowing_below_the_column_threshold_switches_columns_immediately() {
        let cards = cards();
        let mut state = State::default();
        step(&mut state, 652., &cards, 0., 2000.);
        assert_eq!(
            state.slots.iter().map(|slot| slot.col).max(),
            Some(2),
            "652 wide holds 3 columns"
        );
        // 498 已低于 3 列阈值，立即回 2 列。
        let narrow = step(&mut state, 498., &cards, 0., 2000.);
        assert_eq!(state.slots.iter().map(|slot| slot.col).max(), Some(1));
        assert_eq!(
            narrow.card_w,
            super::super::grid_geometry(498., true).card_w
        );
    }

    #[test]
    fn same_columns_reordering_swaps_content_instantly() {
        let cards = cards();
        let mut state = State::default();
        step(&mut state, 472., &cards, 0., 2000.);
        let mut reordered = cards.clone();
        reordered.swap(3, 4);
        let frame = step(&mut state, 472., &reordered, 0., 2000.);
        assert_eq!(frame.card_w, super::super::grid_geometry(472., true).card_w);
        let slot = state
            .slots
            .iter()
            .find(|slot| slot.col == 1 && slot.row == 1)
            .unwrap();
        assert!(slot.card == reordered[3]);
    }

    #[test]
    fn visible_slots_stay_windowed_and_in_row_major_order() {
        let cards: Vec<Card> = (0..60).map(|index| card(index, index % 4 == 0)).collect();
        let mut state = State::default();
        // 3 列 × 20 行；视口 300px 只覆盖首行附近，不生成整目录槽位。
        let frame = step(&mut state, 652., &cards, 0., 300.);
        assert!(state.slots.len() < cards.len(), "slot window stays bounded");
        assert!(!state.slots.is_empty());
        let order: Vec<(usize, usize)> = state
            .slots
            .iter()
            .map(|slot| (slot.row, slot.col))
            .collect();
        assert!(
            order.windows(2).all(|pair| pair[0] < pair[1]),
            "slots must be declared in (row, col) order, got {order:?}"
        );
        assert!(frame.content_h > 0.);

        // 滚动到目录后半段：窗口整体后移，仍保持 (row, col) 顺序。
        let scrolled = step(&mut state, 652., &cards, frame.content_h - 300., 300.);
        let last = state.slots.last().expect("bottom rows are visible");
        assert!(last.row > 5, "scroll window moved down: {:?}", last.row);
        assert!(scrolled.content_h == frame.content_h);
    }

    #[test]
    fn changing_directory_resets_slots() {
        let cards = cards();
        let mut state = State::default();
        step(&mut state, 472., &cards, 0., 2000.);
        let other = vec![card(99, false)];
        let frame = state.update(Some(Path::new("other-dir")), 472., &other, false, 0., 2000.);
        assert_eq!(state.slots.len(), 1);
        assert!(state.slots[0].card == other[0]);
        assert_eq!(frame.gap, super::super::DOCUMENT_GAP);
    }
}
