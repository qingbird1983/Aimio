//! 宫格卡片动效的一维阻尼弹簧与节奏常量（参数照 quiet-md `folder_card.rs`）。
//!
//! 过渡是阻尼弹簧逐帧积分（每帧切 4 个子步），不是一个 notify 硬跳；
//! 刚度 / 阻尼按「后纸慢、前纸快」编排，欠阻尼带一点回弹。

use std::time::Duration;

/// 每帧推进的间隔。
pub(crate) const FRAME: Duration = Duration::from_millis(16);
/// 纸张弹簧（后 → 前）：刚度 / 阻尼；欠阻尼带一点回弹。
pub(crate) const PAPER_SPRING: [(f32, f32); 3] = [(170., 15.5), (230., 18.), (320., 21.)];
/// 玻璃前片的弹簧（quiet-md 的 open）。
pub(crate) const FRONT_SPRING: (f32, f32) = (260., 21.);
/// `…` 按钮淡入（quiet-md 的 QUICK）。
pub(crate) const BUTTON_SPRING: (f32, f32) = (520., 46.);

/// 一维阻尼弹簧：`k` 刚度、`c` 阻尼；每帧切 4 个子步积分。
#[derive(Clone, Copy)]
pub(crate) struct Spring {
    pub(crate) p: f32,
    pub(crate) to: f32,
    v: f32,
    k: f32,
    c: f32,
}

impl Spring {
    pub(crate) const fn new((k, c): (f32, f32)) -> Self {
        Self {
            p: 0.,
            v: 0.,
            to: 0.,
            k,
            c,
        }
    }

    /// 推进 `dt` 秒；仍在动返回 `true`（收敛后归位并返回 `false`）。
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
