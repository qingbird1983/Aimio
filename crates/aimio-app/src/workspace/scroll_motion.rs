//! 目录跳转的平滑滚动决策（纯逻辑，供 `panes` 每帧调用）。
//!
//! 原版 Aimio 用固定总时长 320ms + easeOutCubic 绝对插值：距离只改变速度曲线，
//! 不改变时长；用户滚动立即让位；终点用实测位置校正。cpui 有绝对 scroll offset，
//! 因此直接对 offset 插值，不需要原版的列表锚点往返探测。
//! 进度 0→1 由官方 `ui.animate_with` 持有（见 `reading_base/shell.rs`），本模块只留
//! 业务状态与打断判定。

/// 跳转动画总时长（秒）。
pub(crate) const JUMP_DURATION: f32 = crate::ui::motion::SCROLL_SECONDS;
/// 用户滚动打断容差（逻辑像素）。
pub(crate) const INTERRUPT_PX: f32 = 24.;
/// 终点实测后的最大校正次数，避免高度表抖动导致无限补帧。
pub(crate) const MAX_CORRECTIONS: u8 = 2;

/// 一次目录/脚注跳转的动画状态。
pub(crate) struct ScrollJump {
    pub(crate) block: usize,
    pub(crate) from: f32,
    pub(crate) target: f32,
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
            last_written: None,
            corrections: 0,
        }
    }
}

/// 动画期间用户是否已经滚动：与本帧计划写入值偏差超过容差。
pub(crate) fn interrupted(offset: f32, last_written: Option<f32>) -> bool {
    last_written.is_some_and(|last| (offset - last).abs() > INTERRUPT_PX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_deviation_interrupts() {
        assert!(!interrupted(48., Some(50.)));
        assert!(interrupted(80., Some(50.)));
        assert!(!interrupted(80., None));
    }
}
