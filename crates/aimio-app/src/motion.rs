//! 展开 / 收起与悬停动效的唯一入口。
//!
//! 口径与 cpui 内建动画对齐:cpui 的对话框、`accordion` / `collapsible` 展开收起用
//! `theme.motion × REVEAL`(REVEAL = 5/3 ≈ 0.2s),缓动是它的默认 `EaseOut`;浮层弹层
//! (`float_shown`)用 `theme.motion`(0.12s)。这里复用同一条口径,不再引入第二套时长或曲线。
//!
//! 规范:凡「展开 / 收起」都走 [`fold`];悬停抬升等小反馈走 [`hover`];不要把像素值直接
//! 喂给 `ui.animate`——它的时长按数值跨度缩放(0→240 会慢 240 倍)。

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
}
