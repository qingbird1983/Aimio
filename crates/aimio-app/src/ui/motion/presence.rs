//! 出现 / 消失状态机(architecture/03-motion-library):展开/收起进度 + 展开途中透明度。
//!
//! 自管时钟(`ui.elapsed`,时长取 fold 档,与 cpui `animate_with` 的 `EaseOut` 同口径),
//! 支持出现/消失中途反向;`reduce_motion` 或 `theme.motion == 0` 时直接落到终态。
//! 状态存 `ui.local_mut`(key 由场景给,和 `fold` 同款);未收敛时自动请求下一帧重绘。

use std::hash::Hash;
use std::time::Duration;

use cpui::Ui;

use super::{fold_seconds, reveal};

/// 出现 / 消失状态(第一次声明直接落在目标:与 cpui `animate_with` 首帧终态一致)。
#[derive(Clone, Copy, Default)]
pub(crate) struct Presence {
    /// 本次过渡起点(中途反向时 = 当前显示值)。
    from: f32,
    /// 目标(0 关、1 开)。
    to: f32,
    /// 本次过渡进度 0..1(线性;显示值再走 EaseOut)。
    progress: f32,
    /// 当前显示值(0..1,缓出后)。
    shown: f32,
    /// 上一次推进的帧时钟(`None` = 尚未声明过)。
    last: Option<Duration>,
}

/// 本帧的出现 / 消失结果:进度 + 透明度 + 是否仍在过渡。
pub(crate) struct PresenceValue {
    /// 宽度 / 位移用的进度(0..1)。
    pub(crate) share: f32,
    /// 展开途中内容的透明度(`reveal`:70% 前不显示)。
    pub(crate) opacity: f32,
    /// 是否仍在过渡(调用方不需要自己请求重绘,`presence` 已处理)。
    pub(crate) animating: bool,
}

impl Presence {
    /// 推进到 `now` 并求本帧值。
    ///
    /// - 首次声明直接落在目标(启动不播开场动画);
    /// - `reduced`(或 `theme.motion == 0`)直接落到目标;
    /// - 目标变化时从当前显示值继续(中途反向不跳)。
    pub(crate) fn update(
        &mut self,
        now: Duration,
        motion: f32,
        reduced: bool,
        present: bool,
    ) -> PresenceValue {
        let target = if present { 1. } else { 0. };
        let first = self.last.is_none();
        let dt = self
            .last
            .map(|last| now.saturating_sub(last).as_secs_f32())
            .unwrap_or(0.);
        self.last = Some(now);
        if first || reduced || motion <= 0. {
            self.from = target;
            self.to = target;
            self.progress = 1.;
            self.shown = target;
            return self.value(false);
        }
        if target != self.to {
            self.from = self.shown;
            self.to = target;
            self.progress = 0.;
        }
        if self.shown != self.to {
            let length = fold_seconds(motion) * (self.to - self.from).abs();
            self.progress = if length > 0. {
                (self.progress + dt / length).min(1.)
            } else {
                1.
            };
            let eased = 1. - (1. - self.progress) * (1. - self.progress);
            self.shown = if self.progress >= 1. {
                self.to
            } else {
                self.from + (self.to - self.from) * eased
            };
        }
        self.value(self.shown != self.to)
    }

    fn value(&self, animating: bool) -> PresenceValue {
        PresenceValue {
            share: self.shown,
            opacity: reveal(self.shown),
            animating,
        }
    }
}

/// 场景入口(用法同 [`super::fold`]):按 key 取/存 `Presence`,推进一帧并返回进度与透明度;
/// 过渡中自动请求重绘。
pub(crate) fn presence(
    ui: &mut Ui<'_>,
    key: impl Hash,
    present: bool,
    reduced: bool,
) -> PresenceValue {
    let now = ui.elapsed();
    let motion = ui.theme().motion;
    let value = ui.local_mut(key, Presence::default, |state| {
        state.update(now, motion, reduced, present)
    });
    if value.animating {
        ui.request_repaint();
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// cpui 默认主题档(0.12s);fold 档 = ×5/3 = 0.2s。
    const MOTION: f32 = 0.12;

    #[test]
    fn first_declaration_snaps_to_the_target() {
        let mut presence = Presence::default();
        let value = presence.update(Duration::ZERO, MOTION, false, true);
        assert_eq!(value.share, 1.);
        assert_eq!(value.opacity, 1.);
        assert!(!value.animating);

        let mut closed = Presence::default();
        let value = closed.update(Duration::ZERO, MOTION, false, false);
        assert_eq!(value.share, 0.);
        assert_eq!(value.opacity, 0.);
        assert!(!value.animating);
    }

    #[test]
    fn closing_eases_out_and_settles_at_zero() {
        let mut presence = Presence::default();
        presence.update(Duration::ZERO, MOTION, false, true);
        let value = presence.update(Duration::from_millis(100), MOTION, false, false);
        assert!(
            value.share > 0. && value.share < 1.,
            "halfway: {}",
            value.share
        );
        assert!(value.animating);

        let value = presence.update(Duration::from_millis(200), MOTION, false, false);
        assert_eq!(value.share, 0.);
        assert_eq!(value.opacity, 0.);
        assert!(!value.animating);
    }

    #[test]
    fn reversing_midway_continues_from_the_shown_value() {
        let mut presence = Presence::default();
        presence.update(Duration::ZERO, MOTION, false, true);
        let closed = presence.update(Duration::from_millis(50), MOTION, false, false);
        assert!(closed.animating && closed.share < 1.);
        let reversed = presence.update(Duration::from_millis(66), MOTION, false, true);
        // 反向那一帧从当前显示值继续,不跳回 0 或 1。
        assert!(reversed.share >= closed.share - 0.001);
        assert!(reversed.share < 1.);
        assert!(reversed.animating);
    }

    #[test]
    fn reduced_motion_jumps_to_the_target() {
        let mut presence = Presence::default();
        presence.update(Duration::ZERO, MOTION, false, true);
        let value = presence.update(Duration::from_millis(16), MOTION, true, false);
        assert_eq!(value.share, 0.);
        assert_eq!(value.opacity, 0.);
        assert!(!value.animating);

        let value = presence.update(Duration::from_millis(32), MOTION, true, true);
        assert_eq!(value.share, 1.);
        assert_eq!(value.opacity, 1.);
        assert!(!value.animating);
    }
}
