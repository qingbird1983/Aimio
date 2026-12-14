//! 宫格卡片弹簧组与常数(gallery-cards §5.1 / §5.2;手感唯一真源)。
//!
//! 从原 `ui/motion.rs` + `card.rs` 归一到这里(architecture/03-motion-library 迁移顺序 2):
//! 通用原语在 `ui::motion`;业务参数与姿态状态归宫格组件层,第二场景(项目仓库管理)复用
//! 同一组弹簧与常数。

use std::time::Duration;

use crate::ui::motion::Spring;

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

/// 一张卡的弹簧组(§5.1;存 `ui.local`,每帧 advance)。
#[derive(Clone)]
pub(crate) struct CardSpring {
    pub(crate) flap: Spring,
    /// 文件夹卡的三张纸(层 0 = 前);文档卡 None。
    pub(crate) papers: Option<[Spring; 3]>,
    /// 文件夹卡的按压回弹;文档卡 None。
    pub(crate) dip: Option<Spring>,
    /// 按下边沿检测(上一帧是否按下)。
    pub(crate) pressed_prev: bool,
    /// 上一帧时钟([`cpui::Ui::elapsed`];首帧兜底 1/120)。
    pub(crate) last: Option<Duration>,
}

impl CardSpring {
    pub(crate) fn new(dir: bool, hovered: bool) -> Self {
        let to = if hovered { 1. } else { 0. };
        // 文档卡用高阻尼常数(过冲 ≈4.6%),上浮与阴影回落不夸张(§5.1)。
        let flap = if dir {
            GALLERY_FLAP
        } else {
            GALLERY_DOCUMENT_FLAP
        };
        Self {
            flap: Spring::settled(to, flap),
            papers: dir.then(|| GALLERY_PAPERS.map(|constants| Spring::settled(to, constants))),
            dip: dir.then(|| Spring::settled(0., GALLERY_DIP)),
            pressed_prev: false,
            last: None,
        }
    }

    /// `reduce_motion` / 关闭动效:所有弹簧直接到目标姿态(按下回弹不播)。
    pub(crate) fn snap(&mut self, hovered: bool, pressed: bool) {
        let to = if hovered { 1. } else { 0. };
        self.flap.snap(to);
        if let Some(papers) = &mut self.papers {
            for paper in papers {
                paper.snap(to);
            }
        }
        if let Some(dip) = &mut self.dip {
            dip.snap(0.);
        }
        self.pressed_prev = pressed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn reduced_motion_snaps_the_card_pose() {
        let mut card = CardSpring::new(true, false);
        card.snap(true, false);
        assert_eq!(card.flap.p, 1.);
        assert!(
            card.papers
                .as_ref()
                .unwrap()
                .iter()
                .all(|spring| spring.p == 1.)
        );
        assert_eq!(card.dip.as_ref().unwrap().p, 0.);

        card.snap(false, true);
        assert_eq!(card.flap.p, 0.);
        assert!(
            card.papers
                .as_ref()
                .unwrap()
                .iter()
                .all(|spring| spring.p == 0.)
        );
        assert_eq!(card.dip.as_ref().unwrap().p, 0.);
    }
}
