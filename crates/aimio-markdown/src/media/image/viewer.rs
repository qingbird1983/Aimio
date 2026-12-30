//! 图片只读查看器几何（Phase-28，零 UI）：适应窗口、缩放夹取、以指针为锚的缩放与平移收界。
//!
//! 视口/内容坐标单位一致（逻辑像素）；`pan` 为图像中心相对视口中心的偏移。

/// 用户缩放显示比例范围（相对 1:1 像素）：10%~800%。
pub const MIN_SCALE: f32 = 0.1;
pub const MAX_SCALE: f32 = 8.0;
/// 适应窗口四周留白（像素）。
pub const FIT_MARGIN: f32 = 48.0;
/// 初始适应窗口的最小比例（超大长图不缩成一条线）。
const MIN_FIT_SCALE: f32 = 0.02;

/// 适应窗口的显示比例（contain，只缩小不放大；超大图下限 `MIN_FIT_SCALE`）。
pub fn fit_scale(content: (f32, f32), viewport: (f32, f32)) -> f32 {
    let (cw, ch) = content;
    let (vw, vh) = viewport;
    if cw <= 0.0 || ch <= 0.0 {
        return 1.0;
    }
    let avail_w = (vw - FIT_MARGIN * 2.0).max(1.0);
    let avail_h = (vh - FIT_MARGIN * 2.0).max(1.0);
    (avail_w / cw).min(avail_h / ch).clamp(MIN_FIT_SCALE, 1.0)
}

/// 用户缩放夹取（滚轮/按钮）。
pub fn clamp_scale(scale: f32) -> f32 {
    scale.clamp(MIN_SCALE, MAX_SCALE)
}

/// 查看器旋转/翻转（90° 步进；先按 `quarter_turns` 顺时针旋转，再水平/垂直翻转）。
/// 只用于静态位图（GIF/矢量图表不提供）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Orientation {
    pub quarter_turns: u8,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Orientation {
    pub fn rotate_cw(self) -> Self {
        Self {
            quarter_turns: (self.quarter_turns + 1) % 4,
            ..self
        }
    }

    pub fn rotate_ccw(self) -> Self {
        Self {
            quarter_turns: (self.quarter_turns + 3) % 4,
            ..self
        }
    }

    pub fn rotate_180(self) -> Self {
        Self {
            quarter_turns: (self.quarter_turns + 2) % 4,
            ..self
        }
    }

    pub fn flipped_h(self) -> Self {
        Self {
            flip_h: !self.flip_h,
            ..self
        }
    }

    pub fn flipped_v(self) -> Self {
        Self {
            flip_v: !self.flip_v,
            ..self
        }
    }

    pub fn is_identity(self) -> bool {
        self.quarter_turns == 0 && !self.flip_h && !self.flip_v
    }

    /// 90°/270° 旋转后宽高交换。
    pub fn swaps_axes(self) -> bool {
        self.quarter_turns % 2 == 1
    }

    /// 变换后的内容尺寸。
    pub fn size(self, width: f32, height: f32) -> (f32, f32) {
        if self.swaps_axes() {
            (height, width)
        } else {
            (width, height)
        }
    }
}

/// 滚轮缩放：指数因子让每一格滚动的手感均匀。
pub fn wheel_scale(scale: f32, scroll: f32) -> f32 {
    clamp_scale(scale * (-scroll * 0.002).exp())
}

/// 以指针（相对视口中心的偏移）为锚缩放：返回新平移，使指针下的内容点保持不动。
pub fn zoom_around(
    scale: f32,
    pan: (f32, f32),
    pointer_rel: (f32, f32),
    next_scale: f32,
) -> (f32, f32) {
    let factor = next_scale / scale.max(1e-6);
    (
        pointer_rel.0 - (pointer_rel.0 - pan.0) * factor,
        pointer_rel.1 - (pointer_rel.1 - pan.1) * factor,
    )
}

/// 平移收界：图像比视口大时最多移到边角贴视口边；不大于视口时固定居中。
pub fn clamp_pan(
    pan: (f32, f32),
    content: (f32, f32),
    viewport: (f32, f32),
    scale: f32,
) -> (f32, f32) {
    let draw_w = (content.0 * scale).max(1.0);
    let draw_h = (content.1 * scale).max(1.0);
    let max_x = ((draw_w - viewport.0) / 2.0).max(0.0);
    let max_y = ((draw_h - viewport.1) / 2.0).max(0.0);
    (pan.0.clamp(-max_x, max_x), pan.1.clamp(-max_y, max_y))
}

/// 图像绘制矩形 `(x, y, w, h)`（视口坐标）：居中 + 平移。
pub fn image_rect(
    content: (f32, f32),
    viewport: (f32, f32),
    scale: f32,
    pan: (f32, f32),
) -> (f32, f32, f32, f32) {
    let w = (content.0 * scale).max(1.0);
    let h = (content.1 * scale).max(1.0);
    (
        (viewport.0 - w) / 2.0 + pan.0,
        (viewport.1 - h) / 2.0 + pan.1,
        w,
        h,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_scale_shrinks_large_images_and_never_upscales_small_ones() {
        // 小图不放大
        assert_eq!(fit_scale((100.0, 50.0), (800.0, 600.0)), 1.0);
        // 大图按较紧轴缩进留白 48 的窗口内
        let scale = fit_scale((1200.0, 600.0), (800.0, 600.0));
        assert!((scale - (800.0 - 96.0) / 1200.0).abs() < 1e-6, "{scale}");
        // 超大长图有下限，不缩成一条线
        assert_eq!(
            fit_scale((100_000.0, 100_000.0), (800.0, 600.0)),
            MIN_FIT_SCALE
        );
    }

    #[test]
    fn wheel_and_clamp_keep_scale_in_range() {
        assert_eq!(clamp_scale(0.01), MIN_SCALE);
        assert_eq!(clamp_scale(50.0), MAX_SCALE);
        assert!(wheel_scale(1.0, 100.0) < 1.0);
        assert!(wheel_scale(1.0, -100.0) > 1.0);
        assert_eq!(wheel_scale(1.0, 1_000_000.0), MIN_SCALE);
        assert_eq!(wheel_scale(1.0, -1_000_000.0), MAX_SCALE);
    }

    #[test]
    fn zoom_around_keeps_the_content_point_under_the_pointer() {
        // 指针在中心右侧 100px；缩放 1x→2x，指针下的内容点不变。
        let pan = zoom_around(1.0, (0.0, 0.0), (100.0, 0.0), 2.0);
        assert_eq!(pan, (-100.0, 0.0));
        let content_before = (100.0 - 0.0) / 1.0;
        let content_after = (100.0 - pan.0) / 2.0;
        assert!((content_before - content_after).abs() < 1e-3);
    }

    #[test]
    fn clamp_pan_centers_small_images_and_bounds_large_ones() {
        // 图像不大于视口：固定居中
        assert_eq!(
            clamp_pan((10.0, -10.0), (200.0, 200.0), (400.0, 300.0), 1.0),
            (0.0, 0.0)
        );
        // 放大到 600×600：水平可移 ±100、垂直可移 ±150
        assert_eq!(
            clamp_pan((1000.0, -1000.0), (200.0, 200.0), (400.0, 300.0), 3.0),
            (100.0, -150.0)
        );
        // 绘制矩形居中 + 平移
        assert_eq!(
            image_rect((100.0, 50.0), (400.0, 300.0), 1.0, (0.0, 0.0)),
            (150.0, 125.0, 100.0, 50.0)
        );
    }

    #[test]
    fn orientation_composes_and_swaps_axes_at_quarter_turns() {
        let mut o = Orientation::default();
        assert!(o.is_identity());
        assert_eq!(o.size(40.0, 20.0), (40.0, 20.0));
        o = o.rotate_cw();
        assert!(!o.is_identity());
        assert!(o.swaps_axes());
        assert_eq!(o.size(40.0, 20.0), (20.0, 40.0));
        assert_eq!(o.rotate_cw().rotate_cw().rotate_cw().quarter_turns, 0);
        assert_eq!(o.rotate_ccw().quarter_turns, 0);
        let flipped = o.flipped_h().flipped_v();
        assert!(flipped.flip_h && flipped.flip_v && flipped.quarter_turns == 1);
        assert!(!flipped.flipped_h().flip_h);
    }
}
