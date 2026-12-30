//! 缩略图部门 · 卡片缩略区绘制（Q-244）：贴统一低清位图（含缩略内读屏语义映射）与占位图标。

use aimio_markdown::scene::{A11yNode, A11yRole};
use cpui::{Rect, Sizing, Ui};

use super::scale::{THUMB_H, THUMB_W};

/// 统一缩略位图（文档/图片共用同一产物形状）。
pub(super) struct ThumbBitmap {
    pub(super) bitmap: cpui::Bitmap,
    /// 实际存储位图字节（RGBA，统一预算记账口径）。
    pub(super) bytes: usize,
    /// 缩略内无障碍节点（文档文本/图片；rect 已按离屏位图坐标记录，贴图时等比映射）。
    pub(super) a11y: Vec<A11yNode>,
}

/// 缩略位图按 contain 居中绘制（不裁切）；`opacity` 用于淡入。
pub(super) fn draw_contained(ui: &mut Ui<'_>, area: Rect, image: &ThumbBitmap, opacity: f32) {
    let (bw, bh) = image.bitmap.size();
    if bw == 0 || bh == 0 {
        return;
    }
    let ratio = bw as f32 / bh as f32;
    let (w, h) = if area.w / area.h > ratio {
        (area.h * ratio, area.h)
    } else {
        (area.w, area.w / ratio)
    };
    let w = w.max(1.);
    let h = h.max(1.);
    let x = area.x + (area.w - w) * 0.5;
    let y = area.y + (area.h - h) * 0.5;
    ui.column()
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .h(h)
        .opacity(opacity.clamp(0., 1.))
        .children(|ui| {
            let _ = ui.image(&image.bitmap).size(w, h);
            // 保留缩略内容的读屏语义（被动画布不抢命中；命中层压在缩略层之上）。
            if image.a11y.is_empty() {
                return;
            }
            let sx = w / THUMB_W as f32;
            let sy = h / THUMB_H as f32;
            for node in &image.a11y {
                let rect = Rect::new(
                    node.rect.x * sx,
                    node.rect.y * sy,
                    node.rect.width * sx,
                    node.rect.height * sy,
                );
                ui.column()
                    .absolute()
                    .left(rect.x)
                    .top(rect.y)
                    .w(rect.w.max(1.))
                    .h(rect.h.max(1.))
                    .children(|ui| {
                        let canvas = ui
                            .canvas(Sizing::FILL, Sizing::FILL)
                            .pointer_events_none()
                            .aria_role(crate::md_base::a11y_role(node.role));
                        match node.role {
                            A11yRole::Label => {
                                let _ = canvas.aria_value(node.name.as_str()).paint(|_| {});
                            }
                            _ => {
                                let _ = canvas.aria_label(node.name.as_str()).paint(|_| {});
                            }
                        }
                    });
            }
        });
}

/// 异常 / 不可预览文档的固定样式占位：白纸卡（卡名标题仍由卡片绘制）+ 居中通用
/// 文档图标，无常驻正文。
pub(crate) fn render_placeholder(ui: &mut Ui<'_>, area: Rect) {
    render_placeholder_kind(ui, area, aimio_workspace::FileKind::Text);
}

/// 类型占位卡：文本/代码卡沿用占位结构，图标按文件属性类别（`file_kind`）取。
pub(crate) fn render_placeholder_kind(
    ui: &mut Ui<'_>,
    area: Rect,
    kind: aimio_workspace::FileKind,
) {
    if area.w < 8. || area.h < 8. {
        return;
    }
    let muted = ui.theme().muted_foreground;
    let icon = (area.w.min(area.h) * 0.24).clamp(12., 40.);
    ui.column()
        .absolute()
        .left(area.x)
        .top(area.y)
        .w(area.w)
        .h(area.h)
        .disabled(true)
        .items_center()
        .justify_center()
        .children(|ui| {
            crate::ui::icons::icon(
                ui,
                crate::ui::icons::file_kind_icon(kind),
                icon,
                muted.alpha(0.55),
            );
        });
}
