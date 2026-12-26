//! 动效标准库:时长规格表(唯一真源)、预设与子模块出口。
//!
//! 规范文档:[motion-standards](../../../../docs/design/ui/motion-standards.md)。
//! 时长口径与 cpui 内建动画对齐:cpui 的对话框、`accordion` / `collapsible` 展开收起用
//! `theme.motion × REVEAL`(REVEAL = 5/3 ≈ 0.2s),缓动是它的默认 `EaseOut`;浮层弹层
//! (`float_shown`)用 `theme.motion`(0.12s)。这里复用同一条口径,不再引入第二套时长或曲线。
//!
//! 规格表:
//! - quick = `theme.motion`(悬停反馈 / 光标平滑)
//! - fold / panel = `theme.motion × 5/3`(展开收起 / 下拉·弹窗·侧滑面板,cpui 内建同款)
//! - scroll jump = 0.32s / follow = 0.20s(平滑滚动;easeOutCubic)
//! - enter 0.36s / exit 0.34s / switch 0.28s(页面转场)
//!
//! 规范:凡「展开 / 收起」都走 [`fold`] / [`fold_vertical`]；下拉/弹窗/侧滑面板进入退出走
//! [`panel`]（返回 0..1 进度，调用方乘到透明度/位移）；高亮游动与光标平滑游动走 [`glide`]
//! （`ui.spring`，位置像素值，可连续改目标）；平滑滚动走 [`scroll_jump`] / [`scroll_follow`]。
//! 打断或对齐动画进度走 [`snap`]。不要把像素值
//! 直接喂给 `ui.animate` / `ui.animate_with`——它们的时长按数值跨度缩放(0→240 会慢 240 倍)，
//! 位移类用 `glide` / `slot(progress, distance)`（归一化进度再映射）。
//!
//! 驱动分工:时长类走 cpui `animate_with`(`theme.motion == 0` 即到终态);物理类 [`Spring`]、
//! 转场时钟(`ui.elapsed`)按配置 `reduce_motion` 显式跳到目标(由场景传入;`ui/` 不读 `App`)。

mod spring;

pub(crate) use spring::{Spring, spring_curve};

use std::hash::Hash;

use cpui::{Motion, Ui};

/// 展开 / 收起相对主题 motion 的倍数,与 cpui 内建折叠和对话框一致(≈0.2s)。
const REVEAL: f32 = 5. / 3.;
/// 展开到该比例后内容才显形(参照 Winc 的 `REVEAL_FROM`)。
pub(crate) const REVEAL_FROM: f32 = 0.7;

/// 页面转场时长档(秒;以 plinth 实测为准)。
pub(crate) const ENTER_SECONDS: f32 = 0.36;
pub(crate) const EXIT_SECONDS: f32 = 0.34;
pub(crate) const SWITCH_SECONDS: f32 = 0.28;

/// 平滑滚动时长档(秒):目录/脚注跳转等程序滚动,easeOutCubic。
pub(crate) const SCROLL_SECONDS: f32 = 0.32;
/// 大纲跟随滚动时长档(秒):比正文跳转短,跟手为主;同一 easeOutCubic。
pub(crate) const SCROLL_FOLLOW_SECONDS: f32 = 0.20;

/// 时长档位:quick(悬停 / 光标平滑反馈,取主题 motion)。
pub(crate) fn quick_seconds(motion: f32) -> f32 {
    motion
}

/// 时长档位:fold(展开 / 收起,主题 motion × 5/3)。
pub(crate) fn fold_seconds(motion: f32) -> f32 {
    motion * REVEAL
}

/// 时长档位:panel(下拉 / 弹窗 / 侧滑面板进入退出,与折叠同档 ≈0.2s)。
pub(crate) fn panel_seconds(motion: f32) -> f32 {
    fold_seconds(motion)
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

/// 悬浮反馈的进度(0..1):侧栏分隔条高亮等小反馈,时长取主题 motion(0.12s)。
pub(crate) fn hover(ui: &mut Ui<'_>, key: impl Hash, hovered: bool) -> f32 {
    ui.animate_with(
        key,
        if hovered { 1. } else { 0. },
        Motion::new(quick_seconds(ui.theme().motion)),
    )
}

/// 下拉 / 弹窗 / 侧滑面板的进入退出进度(0 关、1 开)。
///
/// 调用方把进度乘到透明度/归一化位移（用 [`slot`]）/可选缩放上；时长取
/// [`panel_seconds`]（≈0.2s，`theme.motion == 0` 即到终态）。所有浮动面板统一走本函数，
/// 不要再散写 `ui.animate_with` 或按面板各自定时长。
pub(crate) fn panel(ui: &mut Ui<'_>, key: impl Hash, open: bool) -> f32 {
    ui.animate_with(
        key,
        if open { 1. } else { 0. },
        Motion::new(panel_seconds(ui.theme().motion)),
    )
}

/// 归一化位移：progress 0→1 映射为 distance→0（进入时从偏移处滑到落位）。
pub(crate) fn slot(progress: f32, distance: f32) -> f32 {
    (1.0 - progress.clamp(0., 1.)) * distance
}

/// 高亮游动 / 光标平滑游动：目标为像素坐标，走 cpui 临界阻尼弹簧（保留速度、可连续改目标，
/// `theme.motion == 0` 时直达目标）。禁止用 `ui.animate_with` 直接喂像素值。
// Q-204 统一动效迁移：高亮/光标接入时使用（motion-standards §3）。
pub(crate) fn glide(ui: &mut Ui<'_>, key: impl Hash, target: f32) -> f32 {
    ui.spring(key, target)
}

/// 立即把弹簧值放到 `value` 并清零速度：目标消失或接管直接操作时用。
pub(crate) fn snap_glide(ui: &mut Ui<'_>, key: impl Hash, value: f32) -> f32 {
    ui.snap_spring(key, value)
}

/// 平滑滚动共用的 easeOutCubic(参数三次贝塞尔,与旧实现精确等价)。
fn scroll_ease(seconds: f32) -> Motion {
    Motion::new(seconds).cubic_bezier(1.0 / 3.0, 1.0, 2.0 / 3.0, 1.0)
}

/// 目录/脚注/查找跳转的平滑滚动进度(0→1,时长 [`SCROLL_SECONDS`])。
/// 调用方按 `from + (target - from) * t` 映射到偏移;用户滚动让位由调用方判定。
pub(crate) fn scroll_jump(ui: &mut Ui<'_>, key: impl Hash) -> f32 {
    ui.animate_with(key, 1.0, scroll_ease(SCROLL_SECONDS))
}

/// 大纲跟随的平滑滚动进度(0→1,时长 [`SCROLL_FOLLOW_SECONDS`])。
pub(crate) fn scroll_follow(ui: &mut Ui<'_>, key: impl Hash) -> f32 {
    ui.animate_with(key, 1.0, scroll_ease(SCROLL_FOLLOW_SECONDS))
}

/// 立即把进度键对齐到 `value`(不动画):打断或重置一段滚动动画时用。
pub(crate) fn snap(ui: &mut Ui<'_>, key: impl Hash, value: f32) {
    ui.animate_with(key, value, Motion::new(0.0));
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
        assert_eq!(panel_seconds(0.12), fold_seconds(0.12));
        assert_eq!(quick_seconds(0.0), 0.0);
        assert_eq!(fold_seconds(0.0), 0.0);
        assert_eq!(panel_seconds(0.0), 0.0);
        assert_eq!(SCROLL_SECONDS, 0.32);
        assert_eq!(SCROLL_FOLLOW_SECONDS, 0.20);
    }

    #[test]
    fn scroll_presets_use_the_shared_tiers_and_snap_restarts_from_zero() {
        use std::time::Duration;

        struct Probe {
            follow: bool,
            restart: bool,
            seen: Vec<f32>,
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                if self.restart {
                    snap(ui, "probe-scroll", 0.0);
                    self.restart = false;
                }
                let t = if self.follow {
                    scroll_follow(ui, "probe-scroll")
                } else {
                    scroll_jump(ui, "probe-scroll")
                };
                self.seen.push(t);
            }
        }
        let run = |follow: bool, motion: bool| {
            let mut on = cpui_test::Harness::with(
                cpui_test::Setup::new().motion(motion),
                Probe {
                    follow,
                    restart: true,
                    seen: Vec::new(),
                },
            );
            on.frame();
            on
        };
        // 有动效：snap 后同帧从 0 起推进，两档时长不同。
        let mut follow = run(true, true);
        assert_eq!(*follow.app.seen.last().unwrap(), 0.0);
        follow.advance(Duration::from_millis(240));
        assert!((*follow.app.seen.last().unwrap() - 1.0).abs() < 0.01);
        let mut jump = run(false, true);
        jump.advance(Duration::from_millis(240));
        let mid = *jump.app.seen.last().unwrap();
        assert!(mid > 0.0 && mid < 1.0, "jump not done at 240ms: {mid}");
        jump.advance(Duration::from_millis(120));
        assert!((*jump.app.seen.last().unwrap() - 1.0).abs() < 0.01);
        // reduce_motion：snap 后同帧直达终态。
        let off = run(false, false);
        assert_eq!(*off.app.seen.last().unwrap(), 1.0);
    }

    #[test]
    fn slot_maps_progress_to_enter_offset() {
        assert_eq!(slot(0., 4.), 4.);
        assert_eq!(slot(1., 4.), 0.);
        assert_eq!(slot(0.5, 4.), 2.);
        assert_eq!(slot(2., 4.), 0.);
        assert_eq!(slot(-1., 4.), 4.);
    }

    #[test]
    fn glide_tracks_the_target_and_snaps_without_motion() {
        use std::time::Duration;

        struct Probe {
            target: f32,
            seen: Vec<f32>,
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                self.seen.push(glide(ui, "probe-caret", self.target));
            }
        }
        let mut on = cpui_test::Harness::with(
            cpui_test::Setup::new().motion(true),
            Probe {
                target: 10.0,
                seen: Vec::new(),
            },
        );
        // 新键直接从目标起步，不做进场滑动。
        assert_eq!(*on.app.seen.last().unwrap(), 10.0);
        on.app.target = 60.0;
        on.frame();
        let first = *on.app.seen.last().unwrap();
        assert!(
            first < 60.0,
            "glide must not jump to the new target: {first}"
        );
        on.advance(Duration::from_millis(16));
        let mid = *on.app.seen.last().unwrap();
        assert!(
            mid > first && mid < 60.0,
            "glide progresses: {first} -> {mid}"
        );
        on.settle();
        assert!((*on.app.seen.last().unwrap() - 60.0).abs() < 0.01);

        // reduce_motion（默认 Setup：theme.motion == 0）：直达目标。
        let mut off = cpui_test::Harness::with(
            cpui_test::Setup::new(),
            Probe {
                target: 10.0,
                seen: Vec::new(),
            },
        );
        off.app.target = 60.0;
        off.frame();
        assert_eq!(*off.app.seen.last().unwrap(), 60.0);
    }

    #[test]
    fn panel_progress_animates_and_is_immediate_without_motion() {
        use std::time::Duration;

        struct Probe {
            open: bool,
            seen: Vec<f32>,
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                let progress = panel(ui, "probe-panel", self.open);
                self.seen.push(progress);
            }
        }

        let mut on = cpui_test::Harness::with(
            cpui_test::Setup::new().motion(true),
            Probe {
                open: false,
                seen: Vec::new(),
            },
        );
        // cpui 首次见键即落在 target：关闭态先喂一帧把键放到 0，再打开才有进场。
        assert_eq!(*on.app.seen.last().unwrap(), 0.0);
        on.app.open = true;
        on.frame();
        let first = *on.app.seen.last().unwrap();
        assert!(first < 1.0, "open must start below 1: {first}");
        on.advance(Duration::from_millis(16));
        let mid = *on.app.seen.last().unwrap();
        assert!(
            mid > first && mid < 1.0,
            "open progresses: {first} -> {mid}"
        );
        on.settle();
        assert!((*on.app.seen.last().unwrap() - 1.0).abs() < 0.01);
        // 关闭反向回放，不瞬跳。
        on.app.open = false;
        on.frame();
        let first_close = *on.app.seen.last().unwrap();
        assert!(first_close > 0.0, "close must start above 0: {first_close}");
        on.advance(Duration::from_millis(48));
        let mid_close = *on.app.seen.last().unwrap();
        assert!(mid_close < first_close && mid_close > 0.0);
        on.settle();
        assert!(*on.app.seen.last().unwrap() < 0.001);

        // reduce_motion（默认 Setup：theme.motion == 0）：首帧直达终态。
        let mut off = cpui_test::Harness::with(
            cpui_test::Setup::new(),
            Probe {
                open: false,
                seen: Vec::new(),
            },
        );
        off.app.open = true;
        off.frame();
        assert_eq!(*off.app.seen.last().unwrap(), 1.0);
        off.app.open = false;
        off.frame();
        assert_eq!(*off.app.seen.last().unwrap(), 0.0);
    }
}
