//! 缩略图基座渲染（Phase-12 W3）：同一 `LayoutCache` + `paint_doc`，首屏裁切 + 静态图片层 + 无障碍叶。

use std::cell::RefCell;

use aimio_richtext::RichDoc;
use cpui::Ui;
use cpui::accesskit::Role;

use super::scale::ThumbScale;
use crate::md_base::{self, Item, LaidDoc, LayoutCache};
use crate::preview::md_image::item_static;

/// 与旧缩略渲染同口径的首屏行数预算（审计 16·8）。
pub(super) const MAX_CODE_LINES: usize = 24;
pub(super) const MAX_TABLE_ROWS: usize = 12;

pub(crate) fn render_base(
    ui: &mut Ui<'_>,
    cache: &RefCell<LayoutCache>,
    rich: &RichDoc,
    scale: &ThumbScale,
) {
    if rich.blocks.is_empty() {
        return;
    }
    let fonts = ui.font_system().clone();
    let mut cache = cache.borrow_mut();
    cache.set_scale_factor(ui.scale_factor());
    let options = md_base::DisplayOptions {
        max_code_lines: Some(MAX_CODE_LINES),
        max_table_rows: Some(MAX_TABLE_ROWS),
        ..Default::default()
    };
    let limit = scale.view_h * 1.35 + 8.0;
    let viewport = (0.0, limit);
    let laid = cache.layout_windowed_with_ui(
        rich,
        &scale.style,
        &fonts,
        scale.content_w,
        options,
        viewport,
        &md_base::UiState::default(),
    );
    ui.column()
        .w_fill()
        .pt(scale.top)
        .px(scale.margin)
        .children(|ui| {
            paint_static(ui, &laid, &fonts, scale, viewport);
        });
}

fn paint_static(
    ui: &mut Ui<'_>,
    laid: &LaidDoc,
    fonts: &cpui::FontSystem,
    scale: &ThumbScale,
    viewport: (f32, f32),
) {
    let z = scale.style.typo.body.size / 16.0;
    let height = (laid.total_height.min(viewport.1 + 400.0)).max(1.0);
    ui.canvas(scale.content_w, height)
        .pointer_events_none()
        .paint(|p| md_base::paint_doc(p, fonts, laid, (0.0, 0.0), viewport));
    let offset = (scale.margin, scale.top);
    for (index, block) in laid.blocks.iter().enumerate() {
        let Some(&top) = laid.tops.get(index) else {
            continue;
        };
        if top > viewport.1 || top + block.height < viewport.0 {
            continue;
        }
        let abs_top = offset.1 + top;
        for item in &block.items {
            match item {
                Item::Image {
                    content,
                    rect,
                    radius,
                    alt,
                    ..
                } => item_static::draw_static(
                    ui,
                    content,
                    alt,
                    offset.0 + rect.x,
                    abs_top + rect.y,
                    rect.w,
                    rect.h,
                    *radius,
                    scale.style.colors.image_shadow,
                    z,
                ),
                Item::Label { rect, text } => {
                    a11y_label(
                        ui,
                        offset.0 + rect.x,
                        abs_top + rect.y,
                        rect.w,
                        rect.h,
                        text,
                    );
                }
                Item::A11yImage { rect, label } | Item::Math { rect, label, .. } => {
                    a11y_image(
                        ui,
                        offset.0 + rect.x,
                        abs_top + rect.y,
                        rect.w,
                        rect.h,
                        label,
                    );
                }
                Item::Mermaid {
                    x,
                    y,
                    layout,
                    label,
                } => {
                    let (w, h) = layout.canvas_size();
                    a11y_image(ui, offset.0 + *x, abs_top + *y, w, h, label);
                }
                _ => {}
            }
        }
        for leaf in &block.leaves {
            let rect = leaf.rect;
            if rect.w <= 0.5 || rect.h <= 0.5 {
                continue;
            }
            a11y_label(
                ui,
                offset.0 + rect.x,
                abs_top + rect.y,
                rect.w,
                rect.h,
                &leaf.text,
            );
        }
    }
}

fn a11y_label(ui: &mut Ui<'_>, x: f32, y: f32, w: f32, h: f32, text: &str) {
    ui.column().absolute().left(x).top(y).children(|ui| {
        ui.canvas(w.max(1.0), h.max(1.0))
            .pointer_events_none()
            .aria_role(Role::Label)
            .aria_value(text)
            .paint(|_| {});
    });
}

fn a11y_image(ui: &mut Ui<'_>, x: f32, y: f32, w: f32, h: f32, label: &str) {
    ui.column().absolute().left(x).top(y).children(|ui| {
        ui.canvas(w.max(1.0), h.max(1.0))
            .pointer_events_none()
            .aria_role(Role::Image)
            .aria_label(label)
            .paint(|_| {});
    });
}
