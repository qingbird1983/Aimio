//! 宫格目录切换的缩放过场（Q-078）。
//!
//! 导航前抓上一帧主区快照，按方向围绕锚点缩放淡出；新宫格是真实元素树，只淡入。
//! 快照是整屏位图，但只在前 36% 绘制，不是每帧重绘宫格。

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::gpui::{Bounds, Corners, Pixels, Point, RenderImage, Window, point, px, size};

/// 过渡时长：与目录面板 / 侧栏同一节奏（260ms）。
pub(crate) const MOTION: Duration = Duration::from_millis(260);
/// 旧画面只在前 36% 内淡出：再久会和新宫格双影。
const FADE_END: f32 = 0.36;

/// 目录切换方向：决定缩放幅度与圆角。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Dir {
    /// 深入子目录：围绕被点卡片放大。
    Enter,
    /// 返回上级：缩小、收圆角。
    Exit,
    /// 进入宫格 / 同级切换：轻微缩小。
    Switch,
}

impl Dir {
    /// 由前后目录关系判定（与 plinth 的 `NavDirection::between` 同一套）。
    pub(crate) fn between(old: Option<&Path>, new: &Path) -> Self {
        match old {
            Some(old) if new.starts_with(old) && new != old => Self::Enter,
            Some(old) if old.starts_with(new) && old != new => Self::Exit,
            _ => Self::Switch,
        }
    }
}

/// 进度 `t` 在 `[from, to]` 区间内的线性占比（区间外钳到 0 / 1）。
pub(crate) fn stage(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

/// 过渡中的旧画面快照与时钟。
#[derive(Clone)]
pub(crate) struct Snapshot {
    image: Arc<RenderImage>,
    /// 抓帧时的主区（快照对应的逻辑矩形）。
    area: Bounds<Pixels>,
    /// 缩放锚点（主区内逻辑坐标）：Enter 为被点卡片中心，其余为主区中心。
    anchor: Point<Pixels>,
    dir: Dir,
    started: Instant,
}

impl Snapshot {
    pub(crate) fn new(
        image: Arc<RenderImage>,
        area: Bounds<Pixels>,
        anchor: Point<Pixels>,
        dir: Dir,
    ) -> Self {
        Self {
            image,
            area,
            anchor,
            dir,
            started: Instant::now(),
        }
    }

    /// 0..=1 的线性进度。
    pub(crate) fn progress(&self) -> f32 {
        (self.started.elapsed().as_secs_f32() / MOTION.as_secs_f32()).clamp(0., 1.)
    }

    /// 旧画面当前帧的（缩放, 不透明度, 圆角）；前 36% 之外不再绘制。
    fn pose(&self) -> Option<(f32, f32, f32)> {
        let t = self.progress();
        if t >= FADE_END {
            return None;
        }
        let u = t / FADE_END;
        let ease = 1. - (1. - u).powi(3);
        let (scale, radius) = match self.dir {
            Dir::Enter => (1. + 0.12 * ease, 0.),
            Dir::Exit => (1. - 0.10 * ease, 18. * ease),
            Dir::Switch => (1. - 0.03 * ease, 0.),
        };
        Some((scale, 1. - u, radius))
    }

    /// 旧画面不透明度（新宫格淡入与它错开）。
    pub(crate) fn opacity(&self) -> f32 {
        self.pose().map_or(0., |(_, opacity, _)| opacity)
    }

    /// 在 `bounds`（主区）上绘制缩放后的上一帧。
    pub(crate) fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let Some((scale, _, radius)) = self.pose() else {
            return;
        };
        let origin = self.area.origin;
        let extent = self.area.size;
        // 围绕锚点缩放：p' = anchor + (p - anchor) * scale。
        let target = Bounds::new(
            point(
                origin.x + (self.anchor.x - origin.x) * (1. - scale),
                origin.y + (self.anchor.y - origin.y) * (1. - scale),
            ),
            size(extent.width * scale, extent.height * scale),
        );
        window
            .paint_image(
                bounds,
                target,
                Corners::all(px(radius)),
                self.image.clone(),
                0,
                false,
            )
            .ok();
    }
}

/// 抓当前帧主区并转成 GPUI 位图；失败返回 `None`（退化为纯淡入）。
pub(crate) fn capture(window: &Window, area: Bounds<Pixels>) -> Option<Arc<RenderImage>> {
    let frame = window.render_to_image().ok()?;
    let scale = window.scale_factor();
    let (fw, fh) = (frame.width(), frame.height());
    let x = ((f32::from(area.origin.x) * scale).round() as i64).clamp(0, fw as i64) as u32;
    let y = ((f32::from(area.origin.y) * scale).round() as i64).clamp(0, fh as i64) as u32;
    if x >= fw || y >= fh {
        return None;
    }
    let w = ((f32::from(area.size.width) * scale).round() as u32).clamp(1, fw - x);
    let h = ((f32::from(area.size.height) * scale).round() as u32).clamp(1, fh - y);
    let mut buffer = image::imageops::crop_imm(&frame, x, y, w, h).to_image();
    // GPUI 的 RenderImage 是 BGRA；render_to_image 回读是 RGBA。
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_follows_path_relationship() {
        let root = Path::new("C:/docs");
        let child = Path::new("C:/docs/sub");
        let sibling = Path::new("C:/other");
        assert_eq!(Dir::between(Some(root), child), Dir::Enter);
        assert_eq!(Dir::between(Some(child), root), Dir::Exit);
        assert_eq!(Dir::between(Some(root), root), Dir::Switch);
        assert_eq!(Dir::between(Some(root), sibling), Dir::Switch);
        assert_eq!(Dir::between(None, child), Dir::Switch);
    }

    #[test]
    fn stage_clamps_outside_its_window() {
        assert_eq!(stage(0., 0.06, 0.5), 0.);
        assert_eq!(stage(0.28, 0.06, 0.5), 0.5);
        assert_eq!(stage(0.5, 0.06, 0.5), 1.);
        assert_eq!(stage(0.9, 0.06, 0.5), 1.);
    }
}
