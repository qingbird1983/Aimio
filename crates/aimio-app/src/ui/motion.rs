//! 展开 / 收起与悬停动效的唯一入口。
//!
//! 口径与 cpui 内建动画对齐:cpui 的对话框、`accordion` / `collapsible` 展开收起用
//! `theme.motion × REVEAL`(REVEAL = 5/3 ≈ 0.2s),缓动是它的默认 `EaseOut`;浮层弹层
//! (`float_shown`)用 `theme.motion`(0.12s)。这里复用同一条口径,不再引入第二套时长或曲线。
//!
//! 规范:凡「展开 / 收起」都走 [`fold`];悬停抬升等小反馈走 [`hover`];宫格卡片的
//! 姿态动效走 [`Spring`](物理积分,§gallery-cards);不要把像素值直接喂给
//! `ui.animate`——它的时长按数值跨度缩放(0→240 会慢 240 倍)。

use std::hash::Hash;

use cpui::{Motion, Ui};

/// 展开 / 收起相对主题 motion 的倍数,与 cpui 内建折叠和对话框一致(≈0.2s)。
const REVEAL: f32 = 5. / 3.;
/// 展开到该比例后内容才显形(参照 Winc 的 `REVEAL_FROM`)。
const REVEAL_FROM: f32 = 0.7;

/// 展开 / 收起的进度(0 关、1 开):侧栏、目录面板、文件树子树共用。
///
/// 调用方把进度乘到目标高度 / 宽度 / 位移上,不要在内部换算像素。
pub(crate) fn fold(ui: &mut Ui<'_>, key: impl Hash, open: bool) -> f32 {
    ui.animate_with(
        key,
        if open { 1. } else { 0. },
        Motion::new(ui.theme().motion * REVEAL),
    )
}

/// 悬停反馈的进度(0..1):宫格卡片抬升等小位移,时长取主题 motion(0.12s)。
pub(crate) fn hover(ui: &mut Ui<'_>, key: impl Hash, hovered: bool) -> f32 {
    ui.animate_with(
        key,
        if hovered { 1. } else { 0. },
        Motion::new(ui.theme().motion),
    )
}

/// 展开途中内容的不透明度:70% 之前不显示,之后平滑到 1,避免露出被裁掉的半个字。
pub(crate) fn reveal(progress: f32) -> f32 {
    smooth(progress, REVEAL_FROM, 1.)
}

/// 垂直折叠:按 [`fold`] 的进度裁剪内容高度。
///
/// 内容自然高度未知,调用方把上次测得的高度传入、接住返回的新高度放在状态里。
/// 展开首帧进度从 0 起,这一帧内容在零高裁剪容器里仍按自然高度布局,量出高度后
/// 下一帧起开始长高;收起进度归零后不再声明内容。
pub(crate) fn fold_vertical(
    ui: &mut Ui<'_>,
    key: impl Hash,
    open: bool,
    height: f32,
    gap: f32,
    content: impl FnOnce(&mut Ui<'_>),
) -> f32 {
    let progress = fold(ui, key, open);
    if !open && progress <= 0.001 {
        return height;
    }
    if progress < 1.0 {
        let mut measured = height;
        ui.column()
            .w_fill()
            .h(height * progress)
            .overflow_hidden()
            .children(|ui| {
                let (_, response) = ui
                    .column()
                    .w_fill()
                    .gap(gap)
                    .children_with_response(content);
                measured = response.rect().h;
            });
        return measured;
    }
    let (_, response) = ui
        .column()
        .w_fill()
        .gap(gap)
        .children_with_response(content);
    response.rect().h
}

/// 一维阻尼弹簧:半隐式欧拉积分、每帧 4 子步(gallery-cards §5.1;参数与原版 / plinth 同源)。
///
/// 物理积分与 `ui.animate` 的时长插值是两套机制:弹簧保留速度、可 retarget 不重启,
/// 欠阻尼带一点回弹——卡片姿态的层次感靠三张纸各自常数错峰跟上。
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

    /// 速度冲量(按下回弹用)。
    pub(crate) fn impulse(&mut self, dv: f32) {
        self.v += dv;
    }

    /// 推进 `dt` 秒;返回是否仍在动(未收敛;收敛判定 |Δp|<0.002 且 |v|<0.02)。
    pub(crate) fn step(&mut self, dt: f32) -> bool {
        if self.p == self.to && self.v == 0. {
            return false;
        }
        for _ in 0..4 {
            self.v += (self.k * (self.to - self.p) - self.c * self.v) * dt / 4.;
            self.p += self.v * dt / 4.;
        }
        if (self.p - self.to).abs() < 0.002 && self.v.abs() < 0.02 {
            self.p = self.to;
            self.v = 0.;
            false
        } else {
            true
        }
    }
}

/// 宫格卡片弹簧常数 (k, c)(gallery-cards §5.1;盖 / 三张纸 / 按压各一组)。
///
/// 阻尼 c 按 2026-12-14 所有者手感校准调低(plinth 原值 21/21/18/15.5):
/// 欠阻尼过冲从 ≈7~10% 加大到 ≈15~21%,纸张收回时「沉过头再弹回」肉眼可辨;
/// k 保持 plinth 口径(频率与三纸错峰节奏不变)。
pub(crate) const GALLERY_FLAP: (f32, f32) = (260., 17.);
/// 文档卡悬停弹簧 (k, c):过冲 ≈4.6%,上浮与阴影回落不夸张(gallery-cards §5.1)。
pub(crate) const GALLERY_DOCUMENT_FLAP: (f32, f32) = (300., 24.);
pub(crate) const GALLERY_PAPERS: [(f32, f32); 3] = [(320., 16.), (230., 14.), (170., 12.)];
pub(crate) const GALLERY_DIP: (f32, f32) = (520., 15.);
/// 按下文件夹卡的回弹冲量(§5.2)。
pub(crate) const GALLERY_DIP_IMPULSE: f32 = 2.2;

/// Hermite 平滑段:区间外分别取 0 / 1,两端变化率为 0。
fn smooth(t: f32, start: f32, end: f32) -> f32 {
    let x = ((t - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reveal_stays_hidden_until_the_content_fits() {
        assert_eq!(reveal(0.), 0.);
        assert_eq!(reveal(0.7), 0.);
        assert!((reveal(1.) - 1.).abs() < 0.001);
        assert!(reveal(0.85) > 0. && reveal(0.85) < 1.);
    }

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
        let mut spring = Spring::settled(0., GALLERY_FLAP);
        spring.retarget(1.);
        assert!(spring.step(1. / 120.), "just retargeted, still moving");
        assert!(spring.p > 0., "moved toward the target");
    }

    #[test]
    fn spring_impulse_pushes_then_returns() {
        let mut spring = Spring::settled(0., GALLERY_DIP);
        spring.impulse(GALLERY_DIP_IMPULSE);
        let mut peak: f32 = 0.;
        for _ in 0..600 {
            spring.step(1. / 120.);
            peak = peak.max(spring.p);
        }
        assert!(peak > 0., "impulse moved the value");
        assert_eq!(spring.p, 0., "returned to rest at the target");
    }

    /// 手感特性守门(gallery-cards §5.1 阻尼校准):收回时反向过冲必须可见
    /// (所有者「纸张回落后回跳」的手感)。调高阻尼或在提取姿态处 clamp
    /// 都会让这个下探消失——那样就该连同规格一起复议,而不是悄悄退化。
    #[test]
    fn the_front_paper_spring_overshoots_on_release() {
        let mut spring = Spring::settled(1., GALLERY_PAPERS[0]);
        spring.retarget(0.);
        let mut below: f32 = 0.;
        for _ in 0..600 {
            spring.step(1. / 120.);
            below = below.min(spring.p);
        }
        assert!(
            below < -0.15,
            "the front paper should visibly bounce past rest on release, got {below}"
        );
    }
}
