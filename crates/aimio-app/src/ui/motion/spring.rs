//! 物理弹簧原语:一维阻尼弹簧 + 临界阻尼解析曲线(architecture/03-motion-library)。
//!
//! 物理积分与 `ui.animate` 的时长插值是两套机制:弹簧保留速度、可 retarget 不重启,
//! 欠阻尼带一点回弹——卡片姿态的层次感靠三张纸各自常数错峰跟上。
//! 手感常数是业务参数,归场景组(宫格 = `gallery/motion.rs`)。

/// 一维阻尼弹簧:半隐式欧拉积分、每帧 4 子步(gallery-cards §5.1;参数与原版 / plinth 同源)。
#[derive(Clone)]
pub(crate) struct Spring {
    /// 当前值。
    pub(crate) p: f32,
    /// 目标值。
    pub(crate) to: f32,
    v: f32,
    k: f32,
    c: f32,
}

impl Spring {
    /// 静止在 `to` 的弹簧,常数为 `(刚度 k, 阻尼 c)`。
    pub(crate) fn settled(to: f32, constants: (f32, f32)) -> Self {
        Self {
            p: to,
            to,
            v: 0.,
            k: constants.0,
            c: constants.1,
        }
    }

    /// 改目标(保留速度:动画中途换向不从头起算)。
    pub(crate) fn retarget(&mut self, to: f32) {
        self.to = to;
    }

    /// 立即落在 `to`(reduce_motion / 关动效:保留目标,速度清零)。
    pub(crate) fn snap(&mut self, to: f32) {
        self.p = to;
        self.to = to;
        self.v = 0.;
    }

    /// 速度冲量(按下回弹用)。
    pub(crate) fn impulse(&mut self, dv: f32) {
        self.v += dv;
    }

    /// 推进 `dt` 秒;返回是否仍在动(未收敛;归一化量收敛判定 |Δp|<0.002 且 |v|<0.02)。
    pub(crate) fn step(&mut self, dt: f32) -> bool {
        self.step_tol(dt, 0.002, 0.02)
    }

    /// 同 [`Self::step`],收敛阈值由调用方给(像素量级的布局弹簧用 0.05 / 0.5)。
    pub(crate) fn step_tol(&mut self, dt: f32, eps_p: f32, eps_v: f32) -> bool {
        if self.p == self.to && self.v == 0. {
            return false;
        }
        for _ in 0..4 {
            self.v += (self.k * (self.to - self.p) - self.c * self.v) * dt / 4.;
            self.p += self.v * dt / 4.;
        }
        if (self.p - self.to).abs() < eps_p && self.v.abs() < eps_v {
            self.p = self.to;
            self.v = 0.;
            false
        } else {
            true
        }
    }
}

/// 临界阻尼弹簧曲线(§7.2):`spring_curve(t, ω)`,转场新画面用(ω = 7.5)。
pub(crate) fn spring_curve(t: f32, omega: f32) -> f32 {
    let denom = 1. - (1. + omega) * (-omega).exp();
    (1. - (1. + omega * t) * (-omega * t).exp()) / denom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_settles_at_the_target_and_snaps() {
        let mut spring = Spring::settled(0., (260., 21.));
        spring.retarget(1.);
        // 推进 1 秒(60 帧):必收敛且 snap 到目标。
        let mut frames = 0;
        while spring.step(1. / 60.) {
            frames += 1;
            assert!(frames < 600, "spring did not settle in 10s");
        }
        assert_eq!(spring.p, 1.);
    }

    #[test]
    fn spring_is_still_moving_shortly_after_retarget() {
        let mut spring = Spring::settled(0., (260., 17.));
        spring.retarget(1.);
        assert!(spring.step(1. / 120.), "just retargeted, still moving");
        assert!(spring.p > 0., "moved toward the target");
    }

    #[test]
    fn spring_impulse_pushes_then_returns() {
        let mut spring = Spring::settled(0., (520., 15.));
        spring.impulse(2.2);
        let mut peak: f32 = 0.;
        for _ in 0..600 {
            spring.step(1. / 120.);
            peak = peak.max(spring.p);
        }
        assert!(peak > 0., "impulse moved the value");
        assert_eq!(spring.p, 0., "returned to rest at the target");
    }

    #[test]
    fn snap_jumps_to_the_new_target() {
        let mut spring = Spring::settled(0., (260., 17.));
        spring.retarget(1.);
        spring.step(1. / 120.);
        spring.snap(1.);
        assert_eq!(spring.p, 1.);
        assert_eq!(spring.to, 1.);
        assert!(!spring.step(1. / 120.), "already settled after snap");
    }

    #[test]
    fn spring_curve_hits_its_endpoints() {
        assert!((spring_curve(0., 7.5)).abs() < 0.001);
        assert!((spring_curve(1., 7.5) - 1.).abs() < 0.001);
    }
}
