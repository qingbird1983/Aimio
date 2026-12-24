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
    /// 视口缩略任务（可见行 + 向下预加载一行；只含窗口内卡片）。
    thumb_tasks: Vec<PathBuf>,
    /// 缩略缓存保留缓冲（加载窗口 + 上方一行已加载行）：滚动后回收缓冲外旧行，保护当前页附近。
    thumb_keep: Vec<PathBuf>,
    /// 加载窗口内文件夹卡路径（可见卡 + 下一行；按需补文件夹摘要用）。
    folder_tasks: Vec<PathBuf>,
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
            self.thumb_tasks.clear();
            self.thumb_keep.clear();
            self.folder_tasks.clear();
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

        // 缩略任务只覆盖视口可见行 + 向下预加载一行：窗口外卡片不加载/不计算（规范 12）；
        // 保留缓冲额外含上方一行已加载行，回收时只淘汰缓冲外最远旧行。
        self.thumb_tasks.clear();
        self.thumb_keep.clear();
        self.folder_tasks.clear();
        if row_count > 0 && viewport_h > 0. {
            let stride = row_stride.max(1.);
            let first_visible = (((scroll_offset - GRID_PAD_Y).max(0.)) / stride).floor() as usize;
            let first_visible = first_visible.min(row_count - 1);
            let last_visible =
                (((scroll_offset + viewport_h - GRID_PAD_Y).max(0.)) / stride).floor() as usize;
            let last_visible = last_visible.min(row_count - 1).max(first_visible);
            let visible_rows = last_visible - first_visible + 1;
            self.thumb_tasks =
                aimio_gallery::thumb_tasks_in_rows(cards, grid.cols, first_visible, visible_rows);
            self.thumb_keep = aimio_gallery::thumb_keep_tasks_in_rows(
                cards,
                grid.cols,
                first_visible,
                visible_rows,
            );
            self.folder_tasks =
                aimio_gallery::folder_paths_in_rows(cards, grid.cols, first_visible, visible_rows);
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

    /// 当前布局目录键（与 `prefetch` 的激活目录核对，避免切目录首帧误用旧任务）。
    pub(crate) fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// 本帧视口缩略任务（可见 + 下一行，有序无重复受预算约束）。
    pub(crate) fn thumb_tasks(&self) -> &[PathBuf] {
        &self.thumb_tasks
    }

    /// 缩略缓存保留缓冲（加载窗口 + 上方一行已加载行）。
    pub(crate) fn thumb_keep(&self) -> &[PathBuf] {
        &self.thumb_keep
    }

    /// 加载窗口内文件夹卡路径（可见卡 + 下一行；摘要懒加载用）。
    pub(crate) fn folder_tasks(&self) -> &[PathBuf] {
        &self.folder_tasks
    }

    /// 空目录/空根视图：重置槽位与缩略任务，并绑定当前目录键。
    pub(crate) fn reset(&mut self, dir: Option<&Path>) {
        self.dir = dir.map(Path::to_path_buf);
        self.slots.clear();
        self.thumb_tasks.clear();
        self.thumb_keep.clear();
        self.folder_tasks.clear();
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
    fn thumb_tasks_follow_visible_rows_and_next_row_only() {
        let cards: Vec<Card> = (0..12).map(|index| card(index, false)).collect();
        let mut state = State::default();
        // 3 列 × 4 行（桩卡宽 220，每行高约 265）：视口 300 只覆盖首行 → 任务含第 0、1 行。
        let frame = step(&mut state, 652., &cards, 0., 300.);
        assert_eq!(
            state.thumb_tasks().len(),
            6,
            "visible row + one preload row"
        );
        assert!(state.thumb_tasks().contains(&PathBuf::from("card-0.md")));
        assert!(state.thumb_tasks().contains(&PathBuf::from("card-5.md")));
        assert!(!state.thumb_tasks().contains(&PathBuf::from("card-6.md")));

        // 滚到后段：任务窗口整体后移，前面行不再加载。
        let scrolled = step(&mut state, 652., &cards, frame.content_h - 300., 300.);
        assert!(scrolled.content_h > 0.);
        assert!(
            !state.thumb_tasks().contains(&PathBuf::from("card-0.md")),
            "rows scrolled out of the window are dropped"
        );
        assert!(
            state.thumb_tasks().contains(&PathBuf::from("card-11.md")),
            "bottom rows become tasks once visible"
        );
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
