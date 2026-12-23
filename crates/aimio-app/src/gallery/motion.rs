//! 宫格卡片弹簧参数（gallery-cards §5.1 / §5.2；手感唯一真源）。
//!
//! 弹簧驱动走 cpui 官方 `ui.spring_with` / `ui.snap_spring`（状态存框架，主题 motion=0 自动直达）；
//! 这里只保留业务参数与物理常数到官方 `Spring` 的换算。

use cpui::Spring;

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

/// 物理常数 (k, c) → 官方 `Spring`：ω = √k，阻尼比 ζ = c / (2√k)。
pub(crate) fn spring_of((k, c): (f32, f32)) -> Spring {
    let omega = k.sqrt();
    Spring::critically_damped()
        .frequency(omega)
        .damping(c / (2. * omega))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibrated_springs_stay_underdamped_for_overshoot() {
        // 阻尼校准过的弹簧必须欠阻尼（过冲手感）；文档卡高阻尼但仍有轻微过冲。
        for constants in [GALLERY_FLAP, GALLERY_DOCUMENT_FLAP, GALLERY_DIP]
            .into_iter()
            .chain(GALLERY_PAPERS)
        {
            let spring = spring_of(constants);
            assert!(
                spring.damping < 1.0,
                "spring {constants:?} should overshoot, damping={}",
                spring.damping
            );
        }
    }
}
