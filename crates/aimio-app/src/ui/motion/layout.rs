//! 布局过渡原语(Phase-2 W3;architecture/03-motion-library「布局过渡」)。
//!
//! 只放通用参数与数学:槽位/内容/App 状态在 `gallery/layout.rs`(`ui/` 不读 `App`)。
//! 参数:2026-12-15 实机确认 `k=300`、`c=40`、`滞后带=24px`;2026-12-21 所有者修订
//! 先 `c=40→30`(拖影偏慢),再整体提速一倍:`k=300→1200`、`c=30→60`(阻尼比不变)。
//! k 是弹簧刚度(不是延迟):响应角频率 ω=√k,收敛时间 ∝ 1/ω;要快一倍需 k×4、c×2 保持 ζ=c/(2√k)。

use super::Spring;

/// 布局过渡手感参数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LayoutSpec {
    /// 网格尺寸弹簧刚度 k(2026-12-21 提速一倍:300→1200,k 是刚度、时间尺度 ∝ 1/√k)。
    pub(crate) stiffness: f32,
    /// 阻尼 c(2026-12-21 先 40→30,再随 k 按 √k 同倍放大 30→60,保持 ζ≈0.866 轻微过冲)。
    pub(crate) damping: f32,
    /// 列数切换滞后带(像素):加宽即时切列,缩窄需低于阈值 − 滞后带才回退。
    pub(crate) hysteresis: f32,
}

impl Default for LayoutSpec {
    fn default() -> Self {
        Self {
            stiffness: 1200.,
            damping: 60.,
            hysteresis: 24.,
        }
    }
}

/// 列数切换带滞后:加宽即时采用更多列;缩窄需低于阈值 − 滞后带才回退。
pub(crate) fn hysteresis_cols(current: Option<usize>, natural: usize, narrow: usize) -> usize {
    match current {
        None => natural,
        Some(cols) if natural > cols => natural,
        Some(cols) if natural < cols && narrow < cols => narrow,
        Some(cols) => cols,
    }
}

/// 槽位侧滑(0 = 右移一格未就位,1 = 就位):新槽位进入 retarget 1,旧槽位退出 retarget 0。
pub(crate) struct Slide(Spring);

impl Slide {
    fn new(spec: &LayoutSpec, in_place: bool) -> Self {
        Self(Spring::settled(
            if in_place { 1. } else { 0. },
            (spec.stiffness, spec.damping),
        ))
    }

    /// 直接在就位状态(首帧 / 滚动新出现的槽位 / reduce_motion)。
    pub(crate) fn in_place(spec: &LayoutSpec) -> Self {
        Self::new(spec, true)
    }

    /// 从右侧一格处开始滑入(列数断点新出现的槽位)。
    pub(crate) fn entering(spec: &LayoutSpec) -> Self {
        let mut slide = Self::new(spec, false);
        slide.retarget(true);
        slide
    }

    pub(crate) fn retarget(&mut self, in_place: bool) {
        self.0.retarget(if in_place { 1. } else { 0. });
    }

    /// reduce_motion:直接到目标(就位 / 移除)。
    pub(crate) fn snap(&mut self, in_place: bool) {
        self.0.snap(if in_place { 1. } else { 0. });
    }

    /// 推进 dt;返回是否仍在动。
    pub(crate) fn step(&mut self, dt: f32) -> bool {
        self.0.step(dt)
    }

    /// 当前进度 0..1。
    pub(crate) fn value(&self) -> f32 {
        self.0.p
    }

    /// 向右侧滑的位移:未就位时右移一格(`step` = 卡宽 + 间距)。
    pub(crate) fn offset(&self, step: f32) -> f32 {
        (1. - self.0.p.clamp(0., 1.)) * step
    }

    /// 退出槽位是否已滑到可回收的位置。
    pub(crate) fn removed(&self) -> bool {
        self.0.p <= 0.001
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hysteresis_switches_up_immediately_and_down_only_past_the_band() {
        assert_eq!(hysteresis_cols(None, 2, 2), 2);
        // 加宽:natural 3 > current 2 → 立刻切 3。
        assert_eq!(hysteresis_cols(Some(2), 3, 2), 3);
        // 缩窄:natural 2 < current 3,但带滞后仍说 3 → 保持 3。
        assert_eq!(hysteresis_cols(Some(3), 2, 3), 3);
        // 低于阈值 − 滞后带:narrow 也降到 2 → 回退 2。
        assert_eq!(hysteresis_cols(Some(3), 2, 2), 2);
        assert_eq!(hysteresis_cols(Some(3), 3, 3), 3);
    }

    #[test]
    fn slide_offsets_from_one_cell_right_to_zero() {
        let spec = LayoutSpec::default();
        let mut entering = Slide::entering(&spec);
        assert!((entering.offset(100.) - 100.).abs() < 0.001);
        for _ in 0..600 {
            if !entering.step(1. / 60.) {
                break;
            }
        }
        assert!((entering.value() - 1.).abs() < 0.001);
        assert!(entering.offset(100.) < 0.001);

        let mut slide = Slide::in_place(&spec);
        assert_eq!(slide.offset(100.), 0.);
        slide.retarget(false);
        slide.step(1. / 60.);
        assert!(slide.offset(100.) > 0.);
        let mut frames = 0;
        while slide.step(1. / 60.) {
            frames += 1;
            assert!(frames < 600, "slide did not settle in 10s");
        }
        assert!(slide.removed());
        assert!((slide.offset(100.) - 100.).abs() < 0.001);
    }

    #[test]
    fn default_spec_matches_owner_tuned_values() {
        let spec = LayoutSpec::default();
        assert_eq!(spec.stiffness, 1200.);
        assert_eq!(spec.damping, 60.);
        assert_eq!(spec.hysteresis, 24.);
    }
}
