//! 宫格槽位布局过渡(Phase-2 W3;architecture/03-motion-library「布局过渡」)。
//!
//! 无限画布式槽位模型:槽位按 `(col, row)` 存活,列数断点时既有槽位共用同一网格尺寸弹簧
//! (整体回缩/放大)、新槽位右侧滑入、旧槽位右侧滑出;槽位内容按排序瞬时替换,仅文件夹卡 ↔
//! 文档卡切换做淡入淡出。参数在 `ui::motion::layout`(k=300 / c=40 / 滞后带 24px)。

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::ui::motion::Spring;
use crate::ui::motion::layout::{LayoutSpec, Slide, hysteresis_cols};

use super::data::Card;
use super::{CARD_RATIO, DOCUMENT_GAP, FOLDER_GAP, GRID_PAD_Y};

/// 文件夹卡 ↔ 文档卡切换的淡入淡出时长(秒)。
const TYPE_FADE_SECONDS: f32 = 0.18;

pub(crate) struct Slot {
    pub(crate) col: usize,
    pub(crate) row: usize,
    pub(crate) card: Card,
    pub(crate) fade_from: Option<(Card, f32)>,
    pub(crate) slide: Slide,
    pub(crate) exiting: bool,
}

/// 本帧布局几何(动画值):由 `State::update` 返回,`gallery::render` 按它绝对定位槽位。
#[derive(Clone, Copy)]
pub(crate) struct FrameGeometry {
    pub(crate) card_w: f32,
    pub(crate) paper_h: f32,
    pub(crate) row_h: f32,
    pub(crate) gap: f32,
    pub(crate) content_h: f32,
    pub(crate) moving: bool,
}

/// 宫格布局状态(挂 `App`;切目录时重置)。
#[derive(Default)]
pub(crate) struct State {
    spec: LayoutSpec,
    dir: Option<PathBuf>,
    cols: Option<usize>,
    synced_cols: Option<usize>,
    grid_w: Option<Spring>,
    slots: Vec<Slot>,
    last: Option<Duration>,
    initialized: bool,
}

fn update_content(slot: &mut Slot, target: &Card) {
    if slot.card == *target {
        return;
    }
    if slot.card.dir != target.dir {
        slot.fade_from = Some((slot.card.clone(), 0.));
    } else {
        slot.fade_from = None;
    }
    slot.card = target.clone();
}

impl State {
    /// 推进布局过渡并返回本帧几何。
    ///
    /// - `dir`:当前宫格目录(变化即重置状态,不播开场动画);
    /// - `body`:网格体宽(窗口宽 − 侧栏 − 左右行距);
    /// - `scroll_offset` / `viewport_h`:用于只维护可见行附近槽位(保持大目录窗口化)。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        now: Duration,
        dir: Option<&Path>,
        body: f32,
        cards: &[Card],
        has_folders: bool,
        scroll_offset: f32,
        viewport_h: f32,
        reduced: bool,
    ) -> FrameGeometry {
        let raw_dt = self
            .last
            .map(|last| now.saturating_sub(last).as_secs_f32())
            .unwrap_or(1. / 60.);
        let dt = raw_dt.clamp(0.001, 0.032);
        self.last = Some(now);

        if self.dir.as_deref() != dir || self.grid_w.is_none() {
            self.dir = dir.map(Path::to_path_buf);
            self.cols = None;
            self.synced_cols = None;
            self.grid_w = None;
            self.slots.clear();
            self.initialized = false;
        }
        let first = !self.initialized;

        let gap = if has_folders {
            FOLDER_GAP
        } else {
            DOCUMENT_GAP
        };
        let natural = super::grid_geometry(body, has_folders).cols;
        let narrow = super::grid_geometry(body + self.spec.hysteresis, has_folders).cols;
        let cols = hysteresis_cols(self.cols, natural, narrow);
        self.cols = Some(cols);

        let target_w = ((body - gap * cols.saturating_sub(1) as f32) / cols as f32)
            .floor()
            .max(1.);
        let spec = self.spec;
        let (card_w, grid_moving) = {
            let spring = self
                .grid_w
                .get_or_insert_with(|| Spring::settled(target_w, (spec.stiffness, spec.damping)));
            spring.retarget(target_w);
            if reduced {
                spring.snap(target_w);
                (spring.p.max(1.), false)
            } else {
                let moving = spring.step_tol(dt, 0.05, 0.5);
                (spring.p.max(1.), moving)
            }
        };

        let paper_h = card_w * CARD_RATIO;
        let row_h = if has_folders { paper_h / 0.94 } else { paper_h };
        let row_height = if has_folders { row_h } else { paper_h };
        let row_stride = row_height + gap;
        let row_count = if cards.is_empty() {
            0
        } else {
            cards.len().div_ceil(cols)
        };
        let content_h = GRID_PAD_Y * 2.
            + row_count as f32 * row_height
            + row_count.saturating_sub(1) as f32 * gap;

        // 只维护可见行附近(上一帧滚动 + 上下各一行余量)的槽位;大目录保持窗口化。
        let first_row =
            (((scroll_offset - GRID_PAD_Y).max(0.)) / row_stride.max(1.)).floor() as usize;
        let start_row = first_row.saturating_sub(1).min(row_count);
        let end_row =
            (start_row + ((viewport_h / row_stride.max(1.)).ceil() as usize + 2)).min(row_count);
        let mut desired: Vec<(usize, usize, usize)> = Vec::new();
        for row in start_row..end_row {
            for col in 0..cols {
                let index = row * cols + col;
                if index < cards.len() {
                    desired.push((col, row, index));
                }
            }
        }

        let cols_changed = self.synced_cols != Some(cols);
        if reduced {
            self.slots.retain(|slot| {
                desired
                    .iter()
                    .any(|&(col, row, _)| slot.col == col && slot.row == row)
            });
            for &(col, row, index) in &desired {
                let target = &cards[index];
                if let Some(slot) = self
                    .slots
                    .iter_mut()
                    .find(|slot| slot.col == col && slot.row == row)
                {
                    slot.exiting = false;
                    slot.fade_from = None;
                    slot.slide.snap(true);
                    if slot.card != *target {
                        slot.card = target.clone();
                    }
                } else {
                    self.slots.push(Slot {
                        col,
                        row,
                        card: target.clone(),
                        fade_from: None,
                        slide: Slide::in_place(&self.spec),
                        exiting: false,
                    });
                }
            }
            self.synced_cols = Some(cols);
            self.initialized = true;
        } else if first {
            self.slots.clear();
            for &(col, row, index) in &desired {
                self.slots.push(Slot {
                    col,
                    row,
                    card: cards[index].clone(),
                    fade_from: None,
                    slide: Slide::in_place(&self.spec),
                    exiting: false,
                });
            }
            self.synced_cols = Some(cols);
            self.initialized = true;
        } else if cols_changed {
            for &(col, row, index) in &desired {
                let target = &cards[index];
                if let Some(slot) = self
                    .slots
                    .iter_mut()
                    .find(|slot| slot.col == col && slot.row == row)
                {
                    if slot.exiting {
                        slot.exiting = false;
                        slot.slide.retarget(true);
                    }
                    update_content(slot, target);
                } else {
                    self.slots.push(Slot {
                        col,
                        row,
                        card: target.clone(),
                        fade_from: None,
                        slide: Slide::entering(&self.spec),
                        exiting: false,
                    });
                }
            }
            for slot in &mut self.slots {
                let wanted = desired
                    .iter()
                    .any(|&(col, row, _)| slot.col == col && slot.row == row);
                if !wanted && !slot.exiting {
                    slot.exiting = true;
                    slot.slide.retarget(false);
                }
            }
            self.synced_cols = Some(cols);
        } else {
            for &(col, row, index) in &desired {
                let target = &cards[index];
                if let Some(slot) = self
                    .slots
                    .iter_mut()
                    .find(|slot| slot.col == col && slot.row == row)
                {
                    if slot.exiting {
                        slot.exiting = false;
                        slot.slide.snap(true);
                    }
                    update_content(slot, target);
                } else {
                    self.slots.push(Slot {
                        col,
                        row,
                        card: target.clone(),
                        fade_from: None,
                        slide: Slide::in_place(&self.spec),
                        exiting: false,
                    });
                }
            }
            self.slots.retain(|slot| {
                slot.exiting
                    || desired
                        .iter()
                        .any(|&(col, row, _)| slot.col == col && slot.row == row)
            });
        }

        // 声明顺序稳定化（审计 13·30）：渲染按 slots 顺序声明，卡片弹簧等 local 状态的
        // id 派生自声明位置计数——历史 push/retain 让顺序随滚动路径漂移，窗口一移动
        // 全部可见卡的状态重建（按压回弹重放、hover 熄灭）。按 (row, col) 归位、exiting
        // 槽位附尾：在用槽位的相对顺序与滚动历史无关，id 稳定；exiting 短命段的内部
        // 漂移可接受。视觉位置由 col/row 决定，排序不影响布局。
        self.slots
            .sort_by_key(|slot| (slot.exiting, slot.row, slot.col));

        let mut moving = grid_moving;
        if !reduced {
            for slot in &mut self.slots {
                moving |= slot.slide.step(dt);
                if let Some((_, t)) = &mut slot.fade_from {
                    *t = (*t + dt / TYPE_FADE_SECONDS).min(1.);
                    if *t >= 1. {
                        slot.fade_from = None;
                    } else {
                        moving = true;
                    }
                }
            }
            self.slots
                .retain(|slot| !slot.exiting || !slot.slide.removed());
        }

        FrameGeometry {
            card_w,
            paper_h,
            row_h,
            gap,
            content_h,
            moving,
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
            papers: Vec::new(),
            lines: Vec::new(),
        }
    }

    /// 前 3 张文件夹卡 + 6 张文档卡(与 motion_lab 原型同一卡型分布)。
    fn cards() -> Vec<Card> {
        (0..9).map(|index| card(index, index < 3)).collect()
    }

    fn step(
        state: &mut State,
        now_ms: u64,
        body: f32,
        cards: &[Card],
        reduced: bool,
    ) -> FrameGeometry {
        state.update(
            Duration::from_millis(now_ms),
            Some(Path::new("dir")),
            body,
            cards,
            true,
            0.,
            2000.,
            reduced,
        )
    }

    fn settle(state: &mut State, start_ms: u64, body: f32, cards: &[Card]) -> u64 {
        let mut t = start_ms;
        for _ in 0..120 {
            t += 16;
            step(state, t, body, cards, false);
        }
        t
    }

    #[test]
    fn column_change_slides_new_slots_and_crossfades_folder_to_document() {
        let cards = cards();
        let mut state = State::default();
        step(&mut state, 0, 472., &cards, false);
        assert_eq!(state.cols, Some(2));
        assert_eq!(state.slots.len(), 9);

        let frame = step(&mut state, 16, 652., &cards, false);
        assert_eq!(state.cols, Some(3));
        assert!(frame.moving);
        let faded = state
            .slots
            .iter()
            .find(|slot| slot.col == 0 && slot.row == 1)
            .expect("slot (0,1) exists");
        assert!(
            faded.fade_from.is_some(),
            "2→3 columns turns folder slot (0,1) into a document: crossfade required"
        );
        assert!(!faded.card.dir);
        let entering = state
            .slots
            .iter()
            .find(|slot| slot.col == 2 && slot.row == 0)
            .expect("new column slot enters");
        assert!(
            entering.slide.value() < 1.,
            "new slots start right of place"
        );
        assert!(state.slots.iter().any(|slot| slot.exiting));

        let t = settle(&mut state, 16, 652., &cards);
        assert_eq!(state.slots.len(), 9);
        assert!(state.slots.iter().all(|slot| {
            !slot.exiting && slot.fade_from.is_none() && slot.slide.value() > 0.999
        }));
        assert!(!step(&mut state, t + 16, 652., &cards, false).moving);
    }

    #[test]
    fn hysteresis_keeps_three_columns_until_band_is_passed() {
        let cards = cards();
        let mut state = State::default();
        step(&mut state, 0, 652., &cards, false);
        assert_eq!(state.cols, Some(3));
        // 有文件夹 gap=24:3 列阈值 body=528;518(低 10px)在 24px 滞后带内,保持 3 列。
        step(&mut state, 16, 518., &cards, false);
        assert_eq!(state.cols, Some(3));
        // 498(低 30px)越过滞后带,回退 2 列。
        step(&mut state, 32, 498., &cards, false);
        assert_eq!(state.cols, Some(2));
    }

    #[test]
    fn reduced_motion_snaps_slots_without_sliding_or_fading() {
        let cards = cards();
        let mut state = State::default();
        step(&mut state, 0, 472., &cards, false);
        let frame = step(&mut state, 16, 652., &cards, true);
        assert!(!frame.moving);
        assert_eq!(state.cols, Some(3));
        assert_eq!(state.slots.len(), 9);
        assert!(
            state.slots.iter().all(|slot| {
                !slot.exiting && slot.fade_from.is_none() && slot.slide.value() == 1.
            })
        );
    }

    /// 审计 13·30:槽位声明顺序稳定——在用槽位按 (row, col) 在前、exiting 附尾。
    /// 渲染按 slots 顺序声明,卡片弹簧等 local 状态的 id 派生自声明位置计数:
    /// 历史声明序漂移会让窗口一移动全部可见卡的状态重建(按压回弹重放、hover 熄灭)。
    #[test]
    fn slots_stay_ordered_with_exiting_appended() {
        let cards = cards();
        let mut state = State::default();
        // 3 列 → 越过滞后带回 2 列:多出的右列槽位转入 exiting(cols_changed 分支)。
        step(&mut state, 0, 652., &cards, false);
        step(&mut state, 16, 498., &cards, false);
        assert!(state.slots.iter().any(|slot| slot.exiting));

        let in_use: Vec<(usize, usize)> = state
            .slots
            .iter()
            .filter(|slot| !slot.exiting)
            .map(|slot| (slot.row, slot.col))
            .collect();
        assert!(
            in_use.windows(2).all(|pair| pair[0] < pair[1]),
            "in-use slots must be declared in (row, col) order, got {in_use:?}"
        );
        let exiting_before_in_use = state
            .slots
            .windows(2)
            .any(|pair| pair[0].exiting && !pair[1].exiting);
        assert!(
            !exiting_before_in_use,
            "exiting slots must be declared after all in-use slots"
        );

        // 同布局再走一帧(exiting 动画进行中):声明顺序逐槽位一致。
        let before: Vec<(usize, usize, bool)> = state
            .slots
            .iter()
            .map(|slot| (slot.row, slot.col, slot.exiting))
            .collect();
        step(&mut state, 32, 498., &cards, false);
        let after: Vec<(usize, usize, bool)> = state
            .slots
            .iter()
            .map(|slot| (slot.row, slot.col, slot.exiting))
            .collect();
        assert_eq!(before, after, "stable declaration order across frames");
    }

    #[test]
    fn reordering_same_columns_swaps_content_instantly() {
        let mut state = State::default();
        let cards = cards();
        step(&mut state, 0, 472., &cards, false);
        let mut reordered = cards.clone();
        reordered.swap(3, 4); // 两张文档互换 → 内容瞬时替换、无淡化
        let frame = step(&mut state, 16, 472., &reordered, false);
        assert!(!frame.moving);
        let slot = state
            .slots
            .iter()
            .find(|slot| slot.col == 1 && slot.row == 1)
            .unwrap();
        assert!(slot.card == reordered[3]);
        assert!(slot.fade_from.is_none());
        // 文件夹槽位换成文档才触发交叉淡化。
        let mut typed = reordered;
        typed[0] = card(99, false);
        step(&mut state, 32, 472., &typed, false);
        let slot = state
            .slots
            .iter()
            .find(|slot| slot.col == 0 && slot.row == 0)
            .unwrap();
        assert!(slot.fade_from.is_some());
    }
}
