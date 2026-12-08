//! 目录跳转的平滑滚动决策（纯逻辑，供 `outline.rs` 每帧调用）。
//!
//! 旧实现靠「滚到 / 滚过目标行」判断停止：向下每帧固定步长，滚进目标标题块后还要把整块
//! 滚完、跨进下一行才 `scroll_to` 弹回，肉眼可见「过头一行再回落」；向上则靠跨行兜底，
//! 过冲最多一帧步长。这里改为按像素距离收敛，两个方向都不滚过目标块顶：
//! - 向下：`bounds_for_item` 给出目标块顶到视口顶的实测像素距离，步长被距离钳住；
//! - 向上：进入目标块后按块内偏移直接收敛到 0，不再靠跨行判断；
//! - 目标尚无实测位置（远距离粗滚）时按行距取步长，一步跨过目标也只回弹一步。

use std::cmp::Ordering;

use gpui_kit::gpui::{Pixels, px};

/// 末段减速区：目标距离小于它时按「距离折半、至少 [`SETTLE_MIN_STEP`]」推进，平滑停住而非撞停。
const SETTLE_ZONE: Pixels = px(36.);
/// 末段最小步长：距离很近时每帧至少推进这么多，收敛不拖沓。
const SETTLE_MIN_STEP: Pixels = px(3.);
/// 向上进入目标块后，按块内偏移收敛到块顶的每帧上限。
const SETTLE_IN_ITEM_STEP: Pixels = px(12.);
/// 到位判定：行内偏移不超过它视为已对齐块顶（与 `smooth_scroll` 的起点早退同一口径）。
const SETTLED_OFFSET: Pixels = px(0.5);

/// 一帧平滑滚动的决策。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ScrollFrame {
    /// 已到位（或一步跨过了目标）：`scroll_to` 精确对齐块顶并结束动画。
    Settle,
    /// 本帧推进的像素（带方向）。
    Advance(Pixels),
}

/// 粗滚步长：距离越远步子越大（远距离封顶约 9000px/s，所有者 2026-12-09 要求跨多段时更快），
/// 最后两个块约 750px/s 收尾。
fn coarse_step(dist: usize) -> Pixels {
    if dist <= 1 {
        px(12.)
    } else {
        px((18. + dist as f32 * 1.8).min(144.))
    }
}

/// 平滑滚动的一帧决策；`cur` / `target` 是当前与目标行，`offset_in_item` 是当前行内偏移。
///
/// - 向下且目标块可实测（`dy_to_target` = 块顶到视口顶的像素距离）：步长被距离钳住，
///   永不滚进目标块；`dy <= 0` 说明已越过块顶（一步跨过了矮块），直接对齐。
/// - 向上：越过目标（`cur < target`）直接对齐；已在目标行则按行内偏移收敛到块顶。
/// - 其余（目标尚未实测、远距离粗滚）按行距取步长。
pub(crate) fn scroll_frame(
    down: bool,
    cur: usize,
    target: usize,
    dy_to_target: Option<Pixels>,
    offset_in_item: Pixels,
) -> ScrollFrame {
    if let Some(dy) = dy_to_target.filter(|_| down) {
        if dy <= SETTLED_OFFSET {
            return ScrollFrame::Settle;
        }
        let step = if dy < SETTLE_ZONE {
            (dy / 2.).max(SETTLE_MIN_STEP)
        } else {
            coarse_step(cur.abs_diff(target))
        };
        return ScrollFrame::Advance(step.min(dy));
    }
    if down {
        if cur >= target {
            return ScrollFrame::Settle;
        }
        return ScrollFrame::Advance(coarse_step(target - cur));
    }
    match cur.cmp(&target) {
        Ordering::Less => ScrollFrame::Settle,
        Ordering::Equal if offset_in_item <= SETTLED_OFFSET => ScrollFrame::Settle,
        // 按块内偏移收敛：滚这么多正好落在块顶（`scroll_by` 在块边界按 Bias::Right 取本块）。
        Ordering::Equal => ScrollFrame::Advance(-offset_in_item.min(SETTLE_IN_ITEM_STEP)),
        Ordering::Greater => ScrollFrame::Advance(-coarse_step(cur - target)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::gpui::ListOffset;

    /// 按块高数组把锚点推进 `delta` 像素：复刻 `ListState::scroll_by` 的内容坐标换算
    /// （落在块边界时按 Bias::Right 停在右侧块、行内偏移归 0）。
    fn advance(offset: ListOffset, delta: Pixels, heights: &[f32]) -> ListOffset {
        let top: f32 =
            heights[..offset.item_ix].iter().sum::<f32>() + f32::from(offset.offset_in_item);
        let next = (top + f32::from(delta)).max(0.);
        let (mut ix, mut acc) = (0., 0.);
        while ix as usize + 1 < heights.len() && acc + heights[ix as usize] <= next {
            acc += heights[ix as usize];
            ix += 1.;
        }
        ListOffset {
            item_ix: ix as usize,
            offset_in_item: px(next - acc),
        }
    }

    /// 跑完一轮向下动画：目标块实测位置恒可用（预览列表 `measure_all` 全量测量）。
    /// 断言每帧步长不超过距块顶的距离（永不滚进目标块），并返回最终锚点。
    fn simulate_down(heights: &[f32], target: usize, start: ListOffset) -> ListOffset {
        let mut offset = start;
        for _ in 0..200 {
            let scroll: f32 =
                heights[..offset.item_ix].iter().sum::<f32>() + f32::from(offset.offset_in_item);
            let dy = px(heights[..target].iter().sum::<f32>() - scroll);
            match scroll_frame(
                true,
                offset.item_ix,
                target,
                Some(dy),
                offset.offset_in_item,
            ) {
                ScrollFrame::Settle => {
                    return ListOffset {
                        item_ix: target,
                        offset_in_item: px(0.),
                    };
                }
                ScrollFrame::Advance(step) => {
                    assert!(
                        f32::from(step) <= f32::from(dy) + 1e-3,
                        "step {} exceeds distance-to-target {}",
                        f32::from(step),
                        f32::from(dy)
                    );
                    offset = advance(offset, step, heights);
                }
            }
        }
        panic!("down animation did not settle within 200 frames");
    }

    /// 跑完一轮向上动画：目标块在视口上方，`bounds_for_item` 不可用（`dy` = None）。
    /// 返回 (最终锚点, 是否越过了目标行)。
    fn simulate_up(heights: &[f32], target: usize, start: ListOffset) -> (ListOffset, bool) {
        let mut offset = start;
        let mut crossed = false;
        for _ in 0..200 {
            match scroll_frame(false, offset.item_ix, target, None, offset.offset_in_item) {
                ScrollFrame::Settle => {
                    return (
                        ListOffset {
                            item_ix: target,
                            offset_in_item: px(0.),
                        },
                        crossed,
                    );
                }
                ScrollFrame::Advance(step) => {
                    offset = advance(offset, step, heights);
                    crossed |= offset.item_ix < target;
                }
            }
        }
        panic!("up animation did not settle within 200 frames");
    }

    /// 复现旧缺陷的场景：向下跳到 5 行，滚进目标块内时旧实现会继续滚过整块、跨到
    /// 第 6 行才停下再弹回；现在步长被距离钳住，必须全程不越过目标行且精确停在块顶。
    #[test]
    fn down_animation_never_overshoots_target_block() {
        let heights = [40.; 10];
        let end = simulate_down(
            &heights,
            5,
            ListOffset {
                item_ix: 2,
                offset_in_item: px(0.),
            },
        );
        assert_eq!(end.item_ix, 5);
        assert_eq!(end.offset_in_item, px(0.));
    }

    #[test]
    fn down_animation_settles_from_half_block_away() {
        let heights = [37.; 10];
        let end = simulate_down(
            &heights,
            5,
            ListOffset {
                item_ix: 4,
                offset_in_item: px(20.),
            },
        );
        assert_eq!(end.item_ix, 5);
        assert_eq!(end.offset_in_item, px(0.));
    }

    /// 向上：旧实现在块高不是步长整数倍时会一步跨过块顶落进上一行再弹回；
    /// 新实现按块内偏移收敛，全程不越过目标行。
    #[test]
    fn up_animation_converges_inside_target_block() {
        let heights = [37.; 10];
        let (end, crossed) = simulate_up(
            &heights,
            5,
            ListOffset {
                item_ix: 7,
                offset_in_item: px(10.),
            },
        );
        assert!(!crossed, "crossed above the target block");
        assert_eq!(end.item_ix, 5);
        assert_eq!(end.offset_in_item, px(0.));
    }

    /// 矮块（高度 < 一帧步长）一步跨过目标时立即对齐收尾，回弹只剩一步之内。
    #[test]
    fn up_crossing_short_block_settles_immediately() {
        let heights = [10.; 10];
        let (end, crossed) = simulate_up(
            &heights,
            5,
            ListOffset {
                item_ix: 6,
                offset_in_item: px(0.),
            },
        );
        assert!(
            crossed,
            "expected the short block to be crossed in one step"
        );
        assert_eq!(end.item_ix, 5);
        assert_eq!(end.offset_in_item, px(0.));
    }

    #[test]
    fn down_frame_settles_when_already_inside_target_block() {
        // 滚进目标块 5px（旧实现此时会继续往下滚完整块）。
        assert_eq!(
            scroll_frame(true, 5, 5, Some(px(-5.)), px(5.)),
            ScrollFrame::Settle
        );
        assert_eq!(
            scroll_frame(true, 5, 5, Some(px(0.)), px(0.)),
            ScrollFrame::Settle
        );
    }

    #[test]
    fn down_frame_settle_zone_halves_the_distance() {
        assert_eq!(
            scroll_frame(true, 4, 5, Some(px(30.)), px(0.)),
            ScrollFrame::Advance(px(15.))
        );
        // 距离小于最小步长时钳到距离本身，不越过块顶。
        assert_eq!(
            scroll_frame(true, 4, 5, Some(px(1.)), px(0.)),
            ScrollFrame::Advance(px(1.))
        );
        assert_eq!(
            scroll_frame(true, 4, 5, Some(px(0.3)), px(0.)),
            ScrollFrame::Settle
        );
    }

    #[test]
    fn far_target_coasts_by_row_distance_until_measured() {
        // 目标未实测（译文列表远距离）：按行距粗滚（coarse_step = min(18 + 48*1.8, 144) ≈ 104.4）。
        assert!(matches!(
            scroll_frame(true, 2, 50, None, px(0.)),
            ScrollFrame::Advance(step) if (f32::from(step) - 104.4).abs() < 1e-2
        ));
        // 一步跨过目标行：立即对齐，不再继续滚。
        assert_eq!(
            scroll_frame(true, 51, 50, None, px(0.)),
            ScrollFrame::Settle
        );
        assert_eq!(
            scroll_frame(false, 49, 50, None, px(0.)),
            ScrollFrame::Settle
        );
    }

    #[test]
    fn up_frame_advance_is_clamped_to_offset_in_item() {
        assert_eq!(
            scroll_frame(false, 5, 5, None, px(30.)),
            ScrollFrame::Advance(px(-12.))
        );
        assert_eq!(
            scroll_frame(false, 5, 5, None, px(8.)),
            ScrollFrame::Advance(px(-8.))
        );
        assert_eq!(
            scroll_frame(false, 5, 5, None, px(0.3)),
            ScrollFrame::Settle
        );
    }
}
