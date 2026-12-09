//! 目录跳转的平滑滚动决策（纯逻辑，供 `outline.rs` 每帧调用）。
//!
//! 固定总时长模型（参考 ArcMD `internal/editor/outline.go` 的 `outlineJump`：
//! `jumpDuration = 320ms` + easeOutCubic 绝对插值）：动画时长是常量，距离只改变
//! 速度曲线的陡度——跳 200px 与跳 8000px 同样约 320ms 收尾，长距离不再「越长越慢」。
//!
//! GPUI `ListState` 没有可读写的绝对滚动坐标，用等效的时间差分实现：先测得起点
//! 视口顶到目标块顶的有向距离 `d0`（向上时由 `smooth_scroll` 的往返探测得到），
//! 每帧推进 `d0 × [e(t) − e(t_prev)]`（`e` 为 easeOutCubic）。曲线单调且
//! `e(1) = 1`，差分累计恰好走满 `d0`，全程不会越过目标块顶；终点由 `scroll_to`
//! 精确对齐块顶收尾。动画期间手动滚动按帧内锚点变化检测打断。

use std::cmp::Ordering;

use gpui_kit::gpui::{ListOffset, Pixels, px};

/// 跳转动画总时长（秒），固定常量、与跨距无关（参考 ArcMD `jumpDuration`）。
pub(crate) const JUMP_DURATION: f64 = 0.32;
/// 到位判定：有向距离绝对值不超过它视为已对齐块顶（与 `smooth_scroll` 的起点早退同一口径）。
const SETTLED_OFFSET: Pixels = px(0.5);
/// 手动滚动打断容差：帧内同块实际位移与计划步长偏差超过它，视为用户正在滚动正文，
/// 立即放弃动画把滚动权交还用户（参考 ArcMD `stepJump` 的打断检测）。
const INTERRUPT_TOLERANCE: Pixels = px(64.);

/// 一帧跳转动效的决策。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum ScrollFrame {
    /// 已到时长终点（或距离可忽略）：`scroll_to` 精确对齐块顶并结束动画。
    Settle,
    /// 本帧推进的像素（带方向，直接交给 `scroll_by`）。
    Advance(Pixels),
}

/// easeOutCubic：归一化进度 `t ∈ [0,1]` → 已走比例。起步最快、末段渐缓，
/// 长距离的前段足够快，短距离也不会显得拖沓。
fn ease_out_cubic(t: f64) -> f64 {
    let u = 1. - t;
    1. - u * u * u
}

/// 跳转动画的一帧决策；`elapsed` / `dt` 是动画累计时间与帧间隔（秒），
/// `d0` 是起点视口顶到目标块顶的有向总距离（向下为正、向上为负）。
///
/// 每帧推进 = `d0 × [e(t) − e(t_prev)]`：按时间进度对总距离做 easeOutCubic 差分，
/// 与绝对插值逐帧等价；`t ≥ 1` 后曲线已走满，交由 [`ScrollFrame::Settle`] 精确落位。
pub(crate) fn scroll_frame(elapsed: f64, dt: f64, d0: Pixels) -> ScrollFrame {
    if f32::from(d0).abs() <= f32::from(SETTLED_OFFSET) || elapsed >= JUMP_DURATION {
        return ScrollFrame::Settle;
    }
    let t_prev = (((elapsed - dt) / JUMP_DURATION).clamp(0., 1.)) as f32;
    let t_now = ((elapsed / JUMP_DURATION).clamp(0., 1.)) as f32;
    let step =
        f32::from(d0) * (ease_out_cubic(t_now as f64) - ease_out_cubic(t_prev as f64)) as f32;
    ScrollFrame::Advance(px(step))
}

/// 动画期间手动滚动打断判定：`before` / `after` 是本帧 `scroll_by` 前后的滚动锚点，
/// `planned` 是计划步长（带方向），`up` 标记动画方向向上。
///
/// 同块内可以精确比较像素位移；跨行时块高不可知，只比较方向——锚点朝动画反方向
/// 移动即为用户在滚动。
pub(crate) fn interrupted(
    up: bool,
    planned: Pixels,
    before: ListOffset,
    after: ListOffset,
) -> bool {
    match after.item_ix.cmp(&before.item_ix) {
        Ordering::Equal => {
            let moved = f32::from(after.offset_in_item) - f32::from(before.offset_in_item);
            (moved - f32::from(planned)).abs() > f32::from(INTERRUPT_TOLERANCE)
        }
        Ordering::Greater => up,
        Ordering::Less => !up,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1. / 60.;

    /// 按块高数组把锚点推进 `delta` 像素：复刻 `ListState::scroll_by` 的内容坐标换算
    /// （落在块边界时按 Bias::Right 停在右侧块、行内偏移归 0）。
    fn advance(offset: ListOffset, delta: f32, heights: &[f32]) -> ListOffset {
        let top: f32 =
            heights[..offset.item_ix].iter().sum::<f32>() + f32::from(offset.offset_in_item);
        let next = (top + delta).max(0.);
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

    /// 跑完一轮跳转动画：`d0` 按真实探测口径计算（起点视口顶到目标块顶的有向距离）。
    /// 断言动画全程单调逼近目标（位置始终留在起点与目标块顶之间，不越过），
    /// 返回 (最终锚点，Settle 时帧数)。
    fn simulate(heights: &[f32], target: usize, start: ListOffset) -> (ListOffset, usize) {
        let start_top: f32 =
            heights[..start.item_ix].iter().sum::<f32>() + f32::from(start.offset_in_item);
        let target_top: f32 = heights[..target].iter().sum::<f32>();
        let d0 = px(target_top - start_top);
        let (lo, hi) = if target_top >= start_top {
            (start_top, target_top)
        } else {
            (target_top, start_top)
        };
        let mut offset = start;
        for frames in 1..=24 {
            match scroll_frame(frames as f64 * DT, DT, d0) {
                ScrollFrame::Settle => {
                    return (
                        ListOffset {
                            item_ix: target,
                            offset_in_item: px(0.),
                        },
                        frames,
                    );
                }
                ScrollFrame::Advance(step) => {
                    offset = advance(offset, f32::from(step), heights);
                    let top: f32 = heights[..offset.item_ix].iter().sum::<f32>()
                        + f32::from(offset.offset_in_item);
                    assert!(
                        top >= lo - 1e-3 && top <= hi + 1e-3,
                        "frame {frames}: position {top} left [{lo}, {hi}]"
                    );
                }
            }
        }
        panic!("jump animation did not settle within 24 frames");
    }

    /// 核心诉求（所有者 2026-12-09）：总时长固定——跳 5 行与跳 200 行在同一帧数收尾，
    /// 距离只改变每帧步长，不改变时长。
    #[test]
    fn jump_duration_is_constant_regardless_of_distance() {
        let heights = [40.; 220];
        let near = simulate(
            &heights,
            5,
            ListOffset {
                item_ix: 0,
                offset_in_item: px(0.),
            },
        )
        .1;
        let far = simulate(
            &heights,
            200,
            ListOffset {
                item_ix: 0,
                offset_in_item: px(0.),
            },
        )
        .1;
        assert!(
            (near as i32 - far as i32).abs() <= 1,
            "near {near} vs far {far}"
        );
        assert!(near <= 21, "jump took {near} frames (expect ≈0.32s ≈ 20)");
    }

    /// 向下（块高 37 非步长整除）：全程不越过目标块顶，终点精确停在块顶偏移 0。
    #[test]
    fn down_jump_lands_exactly_at_target_block_top() {
        let heights = [37.; 10];
        let (end, _) = simulate(
            &heights,
            5,
            ListOffset {
                item_ix: 2,
                offset_in_item: px(12.),
            },
        );
        assert_eq!(
            end,
            ListOffset {
                item_ix: 5,
                offset_in_item: px(0.)
            }
        );
    }

    /// 向上：全程不越过目标块顶（不跨进上一行再回弹），终点精确对齐块顶。
    #[test]
    fn up_jump_lands_exactly_at_target_block_top() {
        let heights = [37.; 10];
        let (end, frames) = simulate(
            &heights,
            5,
            ListOffset {
                item_ix: 8,
                offset_in_item: px(10.),
            },
        );
        assert_eq!(
            end,
            ListOffset {
                item_ix: 5,
                offset_in_item: px(0.)
            }
        );
        assert!(frames <= 21, "up jump took {frames} frames");
    }

    /// 同块内的向上收敛（点击当前段落标题）：从块内偏移处收敛到块顶。
    #[test]
    fn same_block_up_jump_converges_to_block_top() {
        let heights = [37.; 6];
        let (end, _) = simulate(
            &heights,
            3,
            ListOffset {
                item_ix: 3,
                offset_in_item: px(2.),
            },
        );
        assert_eq!(
            end,
            ListOffset {
                item_ix: 3,
                offset_in_item: px(0.)
            }
        );
    }

    /// 起步帧推进总距离的 ~14.8%：`t = dt/时长 ≈ 0.052`，`e(t) = 1-(1-t)³ ≈ 0.1483`，
    /// 起步速度为全程最大（零延迟感，同 ArcMD 触发帧的即时响应）。
    #[test]
    fn first_frame_step_matches_ease_out_cubic() {
        let frame = scroll_frame(DT, DT, px(1000.));
        assert!(
            matches!(
                frame,
                ScrollFrame::Advance(step) if (f32::from(step) - 148.25).abs() < 0.5
            ),
            "unexpected first frame {frame:?}"
        );
    }

    #[test]
    fn settle_triggers_when_duration_reached_or_distance_tiny() {
        assert_eq!(
            scroll_frame(JUMP_DURATION, DT, px(1000.)),
            ScrollFrame::Settle
        );
        assert!(matches!(
            scroll_frame(JUMP_DURATION - DT, DT, px(1000.)),
            ScrollFrame::Advance(_)
        ));
        assert_eq!(scroll_frame(0., DT, px(0.4)), ScrollFrame::Settle);
    }

    #[test]
    fn interrupted_when_same_block_offset_deviates_from_plan() {
        let before = ListOffset {
            item_ix: 4,
            offset_in_item: px(10.),
        };
        // 计划 +50：实际 +50 正常；偏差超出容差（±64）即打断。
        assert!(!interrupted(
            false,
            px(50.),
            before,
            ListOffset {
                item_ix: 4,
                offset_in_item: px(60.)
            }
        ));
        assert!(interrupted(
            false,
            px(50.),
            before,
            ListOffset {
                item_ix: 4,
                offset_in_item: px(174.)
            }
        ));
    }

    #[test]
    fn interrupted_when_anchor_moves_against_animation() {
        let before = ListOffset {
            item_ix: 4,
            offset_in_item: px(10.),
        };
        let after = ListOffset {
            item_ix: 3,
            offset_in_item: px(0.),
        };
        // 向下动画锚点上移一格：用户在向上滚，打断。
        assert!(interrupted(false, px(100.), before, after));
        // 向上动画锚点同向推进：正常（跨行时块高不可知，只比方向）。
        assert!(!interrupted(true, px(-100.), before, after));
    }
}
