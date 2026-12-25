//! 位图层绘制：`custom_area` 的 tag 分发（转场画面），由 `App::paint` 委托。
//! 编辑页图片/GIF/SVG 已由基座媒体元素直接绘制，不再经 `custom_area` 位图直通。

use cpui::{Frame, Rect, Window};

use crate::app::App;
use crate::gallery::transition::{PAINT_TAG_PREFIX, PaintPlan};

/// 按最近渲染窗口取转场位图计划：子窗口读其独立会话的 plans（与根 `transition` 隔离）。
pub(crate) fn plans_for(app: &App, window: Option<Window>) -> &[PaintPlan] {
    match window {
        Some(window) if window != Window::MAIN => app
            .doc_windows
            .session_ref(window)
            .map_or(&[], |child| child.transition.paint_plans.as_slice()),
        _ => &app.transition.paint_plans,
    }
}

pub(crate) fn paint(app: &App, tag: u32, frame: &mut Frame<'_>, rect: Rect) {
    let index = (tag & 0xFFFF) as usize;
    if (tag & 0xFFFF_0000) == PAINT_TAG_PREFIX
        && let Some(plan) = plans_for(app, app.paint_window).get(index)
    {
        let bounds = frame.bounds();
        let (bw, bh) = plan.bitmap.size();
        frame.with_opacity(plan.opacity, |f| {
            f.pixels_scaled(rect, bw, bh, plan.bitmap.rgba(), bounds);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(opacity: f32) -> PaintPlan {
        PaintPlan {
            bitmap: cpui::Bitmap::from_rgba(1, 1, vec![0, 0, 0, 255]).expect("1x1 bitmap"),
            opacity,
        }
    }

    #[test]
    fn child_window_paint_reads_child_session_plans() {
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.transition.paint_plans.push(plan(0.2));
        let window = Window::named(("doc", 0));
        let mut child = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        child.transition.paint_plans.push(plan(0.8));
        app.doc_windows.sessions.insert(window, Box::new(child));

        let root = plans_for(&app, Some(Window::MAIN));
        assert_eq!(root.len(), 1);
        assert_eq!(root[0].opacity, 0.2);
        let child = plans_for(&app, Some(window));
        assert_eq!(child.len(), 1);
        assert_eq!(child[0].opacity, 0.8);
        assert!(plans_for(&app, Some(Window::named(("doc", 9)))).is_empty());
    }
}
