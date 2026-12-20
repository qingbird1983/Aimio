//! HTML 图片排布与渲染（自 `mod.rs` 拆出，源文件 600 行上限，standards/08 §4）：
//! `<img>`/`<picture>` 按对齐分组流式排布，`Px` 宽随缩略布局比缩放。

use std::path::Path;

use cpui::Ui;

use super::build::{Align, ImageSpec, WidthSpec};
use crate::preview::code::CodeCtx;
use crate::preview::document_theme::ReadingStyle;
use crate::preview::md_image;

pub(super) fn render_images(
    ui: &mut Ui<'_>,
    base: &Path,
    images: &[ImageSpec],
    colors: &ReadingStyle,
    code: &mut CodeCtx<'_>,
) {
    let mut index = 0;
    while index < images.len() {
        let align = images[index].align;
        let mut end = index + 1;
        while end < images.len() && images[end].align == align {
            end += 1;
        }
        let flow = match align {
            Align::Center => ui.flow().w_fill().justify_center(),
            Align::Right => ui.flow().w_fill().justify_end(),
            Align::Left => ui.flow().w_fill().justify_start(),
        };
        flow.items_center()
            .gap(8.0 * colors.typo.body.size / 16.)
            .children(|ui| {
                for image in &images[index..end] {
                    render_image(ui, base, image, colors, code);
                }
            });
        index = end;
    }
}

/// HTML 图片宽度：`Px` 是正文 CSS px，随缩略布局比 `still_z` 缩；`Pct` 已基于当前可用列宽。
pub(super) fn image_width(spec: WidthSpec, available: f32, still_z: f32) -> f32 {
    match spec {
        WidthSpec::Px(px) => px * still_z,
        WidthSpec::Pct(fraction) => available * fraction,
    }
}

pub(super) fn render_image(
    ui: &mut Ui<'_>,
    base: &Path,
    image: &ImageSpec,
    colors: &ReadingStyle,
    code: &mut CodeCtx<'_>,
) {
    // 缩略下 `Px` 随布局比 z 缩；`Pct` 已按当前可用列宽求值，不能再乘 z。
    let z = if colors.still {
        colors.typo.body.size / 16.
    } else {
        1.
    };
    let width = image
        .width
        .map(|spec| image_width(spec, ui.available_width(), z));
    md_image::render_html_image(
        ui,
        base,
        &image.src,
        &image.alt,
        width,
        colors,
        code.images,
        &mut *code.remote,
        &mut *code.lightbox,
        &mut code.session.gifs,
    );
}
