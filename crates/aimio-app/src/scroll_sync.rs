//! 分屏滚动同步（Q-069）：Split 布局下编辑器 ↔ 右栏（预览 / 译文）双向跟随。
//!
//! 两侧的滚轮都被 gpui 内部消化，应用层拿不到事件（与窗口翻译轮询同源结论），所以沿用
//! 本仓库既有的轮询模式（窗口翻译 400ms、目录跟随 220ms）：150ms 读一次两侧位置，谁动了
//! 谁是主导，把对方写到对应比例上。
//!
//! 同步货币是「滚动进度比例」（风险簿钦定的近似起步）：编辑器 = `scroll_y / 可滚高度`
//! （可滚高度 = 内容高 − 可见行高，视口高度由此间接得出），列表 = 首可见块的浮点块位
//! `ix + offset/块高` 归一到 `0..=1`（块数 − 1）。两端各自满滚时都落在 1，中间按线性——
//! 块高不均匀时有偏差。
//! `shortcut: 比例近似未做块锚定，两侧内容高度不可比；出现明显错位时改按块锚定 + 块内像素映射。`
//!
//! 防回弹靠锚点吸收（[`ScrollSyncAnchor`]）：一轮触发同步后，把**两侧的当前读数**都记进
//! 锚点；下一轮被动侧读到 ≈ 写入值，差值在容差内不触发反向同步。用户手动滚动任何一侧
//! 都会产生锚点之外的新位移，立即夺回主导。

use std::time::Duration;

use gpui_kit::gpui::{Context, ListOffset, ListState, px};

use crate::app::App;
use crate::panes::Layout;

/// 轮询周期：与流式刷新一致（150ms 是"跟手"与省电的折中）。
const SCROLL_SYNC_POLL: Duration = Duration::from_millis(150);

/// 触发同步的最小位移：两侧统一为进度比例（0.2% 内容高，约一格滚轮的十分之一，
/// 压掉 overscroll 回弹与布局抖动）。注意两侧读数都已归一成 0..=1，死区是比例
/// 而不是像素/块位——长文档上 5% 的死区等于几千行，会把真实滚动整个吞掉。
const EDITOR_EPSILON: f64 = 0.002;
const LIST_EPSILON: f64 = 0.002;

/// 一侧本轮是否动了：首轮（锚点为空、读到读数）视为动了，立即建立基准并对齐。
fn moved(now: Option<f64>, then: Option<f64>, epsilon: f64) -> bool {
    match (now, then) {
        (Some(now), Some(then)) => (now - then).abs() > epsilon,
        (Some(_), None) => true,
        _ => false,
    }
}

/// 两侧上次认可的滚动位置：被动写入的值下一轮被吸收，不触发反向同步。
#[derive(Default)]
pub(crate) struct ScrollSyncAnchor {
    editor: Option<f64>,
    list: Option<f64>,
}

/// 一轮采样后的同步决策。
#[derive(Debug, PartialEq)]
pub(crate) enum SyncStep {
    /// 两侧都没动（或位移在容差内）。
    None,
    /// 编辑器是主导：右侧列表滚到该进度（0..=1）。
    ToList { progress: f64 },
    /// 右侧列表是主导：编辑器滚到该进度（0..=1）。
    ToEditor { progress: f64 },
}

/// 纯决策：比较两侧读数与锚点，产出同步方向。两侧同动时编辑器优先（列表常因
/// 窗口变化整帧重排，此时不应反过来拖编辑器）。
///
/// 锚点时机是防回弹的关键：触发同步时，**被动侧锚点记写入的目标值**（下一轮读回
/// ≈ 目标，被容差吸收）；主导侧锚点记本轮读数。锚点若记旧读数，被动侧每次被写入
/// 都会被误判为「用户在动」，两侧互相拖拽永不停。
pub(crate) fn sync_step(
    editor: Option<f64>,
    list: Option<f64>,
    anchor: &mut ScrollSyncAnchor,
) -> SyncStep {
    let editor_moved = moved(editor, anchor.editor, EDITOR_EPSILON);
    let list_moved = moved(list, anchor.list, LIST_EPSILON);
    match (editor_moved, list_moved) {
        (true, _) => {
            let progress = editor.unwrap_or(0.).clamp(0., 1.);
            anchor.editor = editor;
            anchor.list = Some(progress);
            SyncStep::ToList { progress }
        }
        (false, true) => {
            let progress = list.unwrap_or(0.).clamp(0., 1.);
            anchor.list = list;
            anchor.editor = Some(progress);
            SyncStep::ToEditor { progress }
        }
        _ => {
            anchor.editor = editor;
            anchor.list = list;
            SyncStep::None
        }
    }
}

/// 列表进度 → 首可见块位（浮点）：`progress × (块数-1)`，钳进有效区间。
pub(crate) fn list_target(progress: f64, count: usize) -> f64 {
    if count <= 1 {
        return 0.;
    }
    progress.clamp(0., 1.) * (count - 1) as f64
}

impl App {
    /// Split 布局且开关打开时确保滚动同步轮询在跑；切走布局后任务自行退出。
    pub(crate) fn ensure_scroll_sync(&mut self, cx: &mut Context<Self>) {
        if self.scroll_sync_task.is_some() || !self.config.scroll_sync_enabled() {
            return;
        }
        self.scroll_sync_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SCROLL_SYNC_POLL).await;
                let keep = this
                    .update(cx, |this, cx| {
                        if this.layout != Layout::Split || !this.config.scroll_sync_enabled() {
                            this.scroll_sync_task = None;
                            return false;
                        }
                        this.scroll_sync_tick(cx);
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        }));
    }

    /// 一轮采样：读两侧位置 → 决策 → 把主导写入被动侧。
    fn scroll_sync_tick(&mut self, cx: &mut Context<Self>) {
        let editor = self.editor_progress(cx);
        let list = self.list_progress(cx);
        match sync_step(editor, list, &mut self.sync_anchor) {
            SyncStep::None => {}
            SyncStep::ToList { progress } => {
                let Some((list, count)) = self.active_list(cx) else {
                    return;
                };
                let target = list_target(progress, count);
                let item_ix = (target as usize).min(count.saturating_sub(1));
                let fraction = target - item_ix as f64;
                let height = list
                    .bounds_for_item(item_ix)
                    .map(|bounds| f64::from(bounds.size.height))
                    .unwrap_or(0.);
                list.scroll_to(ListOffset {
                    item_ix,
                    offset_in_item: px((fraction * height) as f32),
                });
            }
            SyncStep::ToEditor { progress } => {
                let scrollable = editor_scrollable(self.editor_state.read(cx));
                if scrollable > 0. {
                    // 编辑器坐标向下为负：进度 0 = 顶部（0），1 = 底部（-可滚高度）。
                    let y = -progress.clamp(0., 1.) * scrollable;
                    self.editor_state
                        .update(cx, |editor, cx| editor.set_scroll_y_f64(y, cx));
                }
            }
        }
    }

    /// 编辑器滚动进度：`-scroll_y / 可滚高度`；内容不满屏（无可滚）时为 `None`。
    ///
    /// gpui 编辑器的滚动坐标向下为**负**（`scroll_y_f64()` 恒 `<= 0`，顶部为 0），
    /// 取负后归一到 `0..=1`。
    fn editor_progress(&self, cx: &Context<Self>) -> Option<f64> {
        let editor = self.editor_state.read(cx);
        let scrollable = editor_scrollable(editor);
        if scrollable <= 0. {
            return None;
        }
        Some((-editor.scroll_y_f64() / scrollable).clamp(0., 1.))
    }

    /// 右栏列表进度：首可见块的浮点块位归一到 `0..=1`。
    ///
    /// 块高拿不到（尚未布局）时按块顶计——轮询很快会再校准。
    fn list_progress(&self, cx: &Context<Self>) -> Option<f64> {
        let (list, count) = self.active_list(cx)?;
        if count <= 1 {
            return None;
        }
        let top = list.logical_scroll_top();
        let height = list
            .bounds_for_item(top.item_ix)
            .map(|bounds| f64::from(bounds.size.height))
            .unwrap_or(0.);
        let position = top.item_ix as f64
            + if height > 0. {
                f64::from(top.offset_in_item) / height
            } else {
                0.
            };
        Some(position / (count - 1) as f64)
    }

    /// 当前右栏的列表：翻译开着是译文列表，否则是原文预览（`Split` 布局下必有其一）。
    fn active_list<'a>(&'a self, cx: &'a Context<Self>) -> Option<(&'a ListState, usize)> {
        if self.translation_on {
            let count = self.translation.list.item_count();
            (count > 0).then_some((&self.translation.list, count))
        } else {
            let list = self.preview_state.read(cx).list_state();
            let count = list.item_count();
            (count > 0).then_some((list, count))
        }
    }
}

/// 编辑器的可滚高度：内容高 − 视口高（可见显示行 × 行高）。
///
/// 行高未布局（首次渲染前）时拿不到视口高，按不可滚处理。
fn editor_scrollable(editor: &gpui_kit::component::input::EditorState) -> f64 {
    let content = editor.content_height_f64();
    let viewport = match (editor.visible_row_range(), editor.line_height()) {
        (Some(rows), Some(line)) => (rows.end - rows.start) as f64 * f64::from(line),
        _ => 0.,
    };
    content - viewport
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_movement_produces_no_step() {
        let mut anchor = ScrollSyncAnchor::default();
        // 首轮（锚点为空）视为动了：编辑器主导，立即对齐两侧。
        assert_eq!(
            sync_step(Some(0.3), Some(0.3), &mut anchor),
            SyncStep::ToList { progress: 0.3 }
        );
        // 被动侧读回 ≈ 写入目标：锚点吸收，不反向拖拽。
        assert_eq!(sync_step(Some(0.3), Some(0.3), &mut anchor), SyncStep::None);
        assert_eq!(sync_step(Some(0.3), Some(0.3), &mut anchor), SyncStep::None);
    }

    #[test]
    fn first_tick_aligns_both_sides_with_editor_leading() {
        let mut anchor = ScrollSyncAnchor::default();
        assert_eq!(
            sync_step(Some(0.4), Some(0.1), &mut anchor),
            SyncStep::ToList { progress: 0.4 }
        );
    }

    #[test]
    fn editor_scroll_drags_the_list() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(0.2), Some(0.2), &mut anchor);
        assert_eq!(
            sync_step(Some(0.8), Some(0.2), &mut anchor),
            SyncStep::ToList { progress: 0.8 }
        );
        // 被动侧被写到 0.8 后，下一轮不再触发反向同步（锚点吸收）。
        assert_eq!(sync_step(Some(0.8), Some(0.8), &mut anchor), SyncStep::None);
    }

    #[test]
    fn list_scroll_drags_the_editor() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(0.2), Some(0.2), &mut anchor);
        assert_eq!(
            sync_step(Some(0.2), Some(0.7), &mut anchor),
            SyncStep::ToEditor { progress: 0.7 }
        );
        // 编辑器被写到 0.7：下一轮不反弹回列表。
        assert_eq!(sync_step(Some(0.7), Some(0.7), &mut anchor), SyncStep::None);
    }

    #[test]
    fn editor_wins_when_both_move() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(0.2), Some(0.2), &mut anchor);
        assert_eq!(
            sync_step(Some(0.9), Some(0.1), &mut anchor),
            SyncStep::ToList { progress: 0.9 }
        );
    }

    #[test]
    fn jiggles_within_epsilon_are_ignored() {
        let mut anchor = ScrollSyncAnchor::default();
        sync_step(Some(0.5), Some(0.5), &mut anchor);
        // 两侧读数在死区（0.2% 内容高）内的抖动不触发。
        assert_eq!(
            sync_step(Some(0.5 + 0.0015), Some(0.5 + 0.0015), &mut anchor),
            SyncStep::None
        );
        // 超过死区的真实滚动照常触发。
        assert_eq!(
            sync_step(Some(0.5 + 0.0015), Some(0.5 + 0.01), &mut anchor),
            SyncStep::ToEditor { progress: 0.51 }
        );
    }

    #[test]
    fn list_target_clamps_into_valid_range() {
        assert_eq!(list_target(-0.5, 10), 0.);
        assert_eq!(list_target(1.5, 10), 9.);
        assert_eq!(list_target(0.5, 0), 0.);
        assert_eq!(list_target(0.5, 1), 0.);
        assert!((list_target(0.25, 9) - 2.).abs() < f64::EPSILON);
    }
}
