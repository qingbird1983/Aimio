//! 固定假缩略图骨架（Q-158）：未就绪卡片显示固定样式占位，不读文档。
//!
//! 样式固定、主题自适应（muted/border token），与真实缩略区同尺寸同裁剪；
//! 与真实缩略层叠放，由外层用子树透明度做交叉淡化。

use cpui::{Color, Painter, Rect, Sizing, Ui};

/// 在 `area`（卡界坐标）画固定骨架；`alpha` 为外层淡入淡出的剩余透明度。
pub(crate) fn render(ui: &mut Ui<'_>, area: Rect, alpha: f32) {
    if area.w < 8. || area.h < 8. || alpha <= 0.001 {
        return;
    }
    let muted = ui.theme().muted_foreground;
    let border = ui.theme().border;
    ui.column()
        .absolute()
        .left(area.x)
        .top(area.y)
        .w(area.w)
        .h(area.h)
        .overflow_hidden()
        .disabled(true)
        .opacity(alpha.clamp(0., 1.))
        .children(|ui| {
            ui.canvas(Sizing::FILL, Sizing::FILL)
                .pointer_events_none()
                .paint(move |p| paint(p, muted, border));
        });
}

fn paint(p: &mut Painter<'_>, muted: Color, border: Color) {
    let (w, h) = p.size();
    let pad_x = (w * 0.10).max(6.);
    let line_h = (h * 0.045).clamp(3., 7.);
    let row_gap = (line_h * 0.9).max(4.);
    let heading_h = line_h * 1.5;
    let mut y = (h * 0.06).max(4.);

    // 标题条（固定长度比例），下面固定节奏的正文条。
    let heading_w = (w - pad_x * 2.) * 0.62;
    p.rounded(
        Rect::new(pad_x, y, heading_w, heading_h),
        heading_h * 0.5,
        muted.alpha(0.24),
    );
    y += heading_h + line_h * 1.4;

    let widths = [0.92, 0.78, 0.86, 0.64, 0.90, 0.72, 0.84, 0.58];
    let mut index = 0;
    while y + line_h <= h - (h * 0.06).max(4.) {
        let bar_w = (w - pad_x * 2.) * widths[index % widths.len()];
        p.rounded(
            Rect::new(pad_x, y, bar_w, line_h),
            line_h * 0.5,
            border.alpha(0.90),
        );
        y += line_h + row_gap;
        index += 1;
    }
}
