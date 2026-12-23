//! 目录跳转的平滑滚动决策（纯逻辑，供 `panes` 每帧调用）。
//!
//! 原版 Aimio 用固定总时长 320ms + easeOutCubic 绝对插值：距离只改变速度曲线，
//! 不改变时长；用户滚动立即让位；终点用实测位置校正。cpui 有绝对 scroll offset，
//! 因此直接对 offset 插值，不需要原版的列表锚点往返探测。

use std::time::Instant;

/// 跳转动画总时长（秒）。
pub(crate) const JUMP_DURATION: f64 = 0.32;
/// 目录面板跟随当前项的动画时长（秒；比正文跳转短，跟手为主）。
pub(crate) const FOLLOW_DURATION: f64 = 0.20;
/// 用户滚动打断容差（逻辑像素）。
pub(crate) const INTERRUPT_PX: f32 = 24.;
/// 终点实测后的最大校正次数，避免高度表抖动导致无限补帧。
pub(crate) const MAX_CORRECTIONS: u8 = 2;

/// 一次目录/脚注跳转的动画状态。
pub(crate) struct ScrollJump {
    pub(crate) block: usize,
    pub(crate) from: f32,
    pub(crate) target: f32,
    pub(crate) started: Instant,
    /// 本帧写入的 offset；用于区分「动画自己移动」和「用户滚动」。
    pub(crate) last_written: Option<f32>,
    pub(crate) corrections: u8,
}

impl ScrollJump {
    pub(crate) fn new(block: usize, from: f32, target: f32) -> Self {
        Self {
            block,
            from,
            target,
            started: Instant::now(),
            last_written: None,
            corrections: 0,
        }
    }

    pub(crate) fn elapsed(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }
}

/// easeOutCubic：归一化进度 `t ∈ [0,1]` → 已走比例。
pub(crate) fn ease_out_cubic(t: f64) -> f64 {
    let u = 1. - t.clamp(0., 1.);
    1. - u * u * u
}

/// 当前应写入的 offset；`t >= 1` 时正好等于 target。
pub(crate) fn jump_offset(from: f32, target: f32, elapsed: f64) -> f32 {
    from + (target - from) * ease_out_cubic(elapsed / JUMP_DURATION) as f32
}

/// 目录面板跟随的当前 offset：同一 easeOutCubic，时长 [`FOLLOW_DURATION`]。
pub(crate) fn follow_offset(from: f32, target: f32, elapsed: f64) -> f32 {
    from + (target - from) * ease_out_cubic(elapsed / FOLLOW_DURATION) as f32
}

/// 动画期间用户是否已经滚动：与本帧计划写入值偏差超过容差。
pub(crate) fn interrupted(offset: f32, last_written: Option<f32>) -> bool {
    last_written.is_some_and(|last| (offset - last).abs() > INTERRUPT_PX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_hits_both_endpoints() {
        assert_eq!(ease_out_cubic(0.), 0.);
        assert_eq!(ease_out_cubic(1.), 1.);
        assert!((jump_offset(100., 500., 0.) - 100.).abs() < 0.01);
        assert!((jump_offset(100., 500., JUMP_DURATION) - 500.).abs() < 0.01);
    }

    #[test]
    fn same_duration_for_near_and_far_jumps() {
        let near = jump_offset(0., 100., JUMP_DURATION / 2.);
        let far = jump_offset(0., 8000., JUMP_DURATION / 2.);
        assert!((near / 100. - far / 8000.).abs() < 1e-4);
    }

    #[test]
    fn first_frame_is_immediate() {
        let step = jump_offset(0., 1000., 1. / 60.);
        assert!(step > 100., "first frame should move promptly: {step}");
    }

    #[test]
    fn only_a_real_deviation_interrupts() {
        assert!(!interrupted(48., Some(50.)));
        assert!(interrupted(80., Some(50.)));
        assert!(!interrupted(80., None));
    }

    #[test]
    fn follow_reaches_target_in_its_duration() {
        assert!((follow_offset(0., 200., 0.) - 0.).abs() < 0.01);
        assert!((follow_offset(0., 200., FOLLOW_DURATION) - 200.).abs() < 0.01);
        let mid = follow_offset(0., 200., FOLLOW_DURATION / 2.);
        assert!(
            mid > 100. && mid < 200.,
            "ease-out lands past halfway: {mid}"
        );
    }
}
