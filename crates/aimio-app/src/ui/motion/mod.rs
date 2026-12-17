//! 动效标准库:时长规格表(唯一真源)、预设(`fold` / `hover` / `reveal` / `fold_vertical`)与子模块出口。
//!
//! 时长口径与 cpui 内建动画对齐:cpui 的对话框、`accordion` / `collapsible` 展开收起用
//! `theme.motion × REVEAL`(REVEAL = 5/3 ≈ 0.2s),缓动是它的默认 `EaseOut`;浮层弹层
//! (`float_shown`)用 `theme.motion`(0.12s)。这里复用同一条口径,不再引入第二套时长或曲线。
//!
//! 规格表([architecture/03-motion-library](../../../../docs/architecture/03-motion-library.md)):
//! - quick = `theme.motion`(悬停反馈 / 弹层反馈)
//! - fold  = `theme.motion × 5/3`(展开 / 收起,cpui 内建同款)
//! - enter 0.36s / exit 0.34s / switch 0.28s(页面转场)
//!
//! 规范:凡「展开 / 收起」都走 [`fold`](出现/消失状态机见 [`Presence`]);悬停抬升等小反馈走
//! [`hover`];宫格卡片的姿态动效走 [`Spring`](物理积分,§gallery-cards);不要把像素值直接喂给
//! `ui.animate`——它的时长按数值跨度缩放(0→240 会慢 240 倍)。
//!
//! 驱动分工:时长类走 cpui `animate_with`(`theme.motion == 0` 即到终态);物理类 [`Spring`]、
//! 出现/消失状态机 [`Presence`] 与转场时钟(`ui.elapsed`)按配置 `reduce_motion` 显式跳到目标
//! (由场景传入;`ui/` 不读 `App`)。

pub(crate) mod layout;
mod presence;
mod spring;

pub(crate) use presence::{Presence, presence};
pub(crate) use spring::{Spring, spring_curve};

use std::hash::Hash;

use cpui::{Motion, Ui};

/// 展开 / 收起相对主题 motion 的倍数,与 cpui 内建折叠和对话框一致(≈0.2s)。
const REVEAL: f32 = 5. / 3.;
/// 展开到该比例后内容才显形(参照 Winc 的 `REVEAL_FROM`)。
pub(crate) const REVEAL_FROM: f32 = 0.7;

/// 页面转场时长档(秒;gallery-cards §7.2,以 plinth 实测为准)。
pub(crate) const ENTER_SECONDS: f32 = 0.36;
pub(crate) const EXIT_SECONDS: f32 = 0.34;
pub(crate) const SWITCH_SECONDS: f32 = 0.28;

/// 时长档位:quick(悬停 / 弹层反馈,取主题 motion)。
pub(crate) fn quick_seconds(motion: f32) -> f32 {
    motion
}

/// 时长档位:fold(展开 / 收起,主题 motion × 5/3)。
pub(crate) fn fold_seconds(motion: f32) -> f32 {
    motion * REVEAL
}

/// 展开 / 收起的进度(0 关、1 开):文件树子树、设置页折叠区共用。
///
/// 调用方把进度乘到目标高度 / 宽度 / 位移上,不要在内部换算像素。
pub(crate) fn fold(ui: &mut Ui<'_>, key: impl Hash, open: bool) -> f32 {
    ui.animate_with(
        key,
        if open { 1. } else { 0. },
        Motion::new(fold_seconds(ui.theme().motion)),
    )
}

/// 悬停反馈的进度(0..1):侧栏分隔条高亮等小反馈,时长取主题 motion(0.12s)。
pub(crate) fn hover(ui: &mut Ui<'_>, key: impl Hash, hovered: bool) -> f32 {
    ui.animate_with(
        key,
        if hovered { 1. } else { 0. },
        Motion::new(quick_seconds(ui.theme().motion)),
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
    fn duration_tiers_follow_the_theme_motion() {
        assert_eq!(quick_seconds(0.12), 0.12);
        assert!((fold_seconds(0.12) - 0.2).abs() < 0.001);
        assert_eq!(quick_seconds(0.0), 0.0);
        assert_eq!(fold_seconds(0.0), 0.0);
    }
}
