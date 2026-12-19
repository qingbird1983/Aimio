//! 位图层绘制：`custom_area` 的 tag 分发（转场画面 / 编辑页图片），由 `App::paint` 委托。

use cpui::{Frame, Rect};

use crate::app::App;
use crate::gallery::transition::PAINT_TAG_PREFIX;
use crate::richtext::IMAGE_PAINT_TAG_PREFIX;

pub(crate) fn paint(app: &App, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
    let index = (tag & 0xFFFF) as usize;
    if (tag & 0xFFFF_0000) == IMAGE_PAINT_TAG_PREFIX {
        if let Some(Some(bitmap)) = app.rich_editor.image_paints.get(index) {
            let bounds = frame.bounds();
            let (bw, bh) = bitmap.size();
            frame.pixels_scaled(rect, bw, bh, bitmap.rgba(), bounds);
        }
        return;
    }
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
