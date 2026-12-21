//! 位图层绘制：`custom_area` 的 tag 分发（转场画面），由 `App::paint` 委托。
//! 编辑页图片/GIF/SVG 已由基座媒体元素直接绘制，不再经 `custom_area` 位图直通。

use cpui::{Frame, Rect};

use crate::app::App;
use crate::gallery::transition::PAINT_TAG_PREFIX;

pub(crate) fn paint(app: &App, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
    let index = (tag & 0xFFFF) as usize;
    if (tag & 0xFFFF_0000) == PAINT_TAG_PREFIX
        && let Some(plan) = app.transition.paint_plans.get(index)
    {
        let bounds = frame.bounds();
        let (bw, bh) = plan.bitmap.size();
        frame.with_opacity(plan.opacity, |f| {
            f.pixels_scaled(rect, bw, bh, plan.bitmap.rgba(), bounds);
        });
    }
}
