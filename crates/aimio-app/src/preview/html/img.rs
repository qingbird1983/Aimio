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
    let available = md_image::stable_available_width(ui, colors);
    render_image_in(ui, base, image, available, colors, code);
}

/// 已知容器内宽的图片渲染（HTML 表格单元格等）：宽度按给定 `available` 求值并封顶，
/// 不依赖 `ui.available_width()` 在布局粗测/最终两遍之间的波动。
pub(super) fn render_image_in(
    ui: &mut Ui<'_>,
    base: &Path,
    image: &ImageSpec,
    available: f32,
    colors: &ReadingStyle,
    code: &mut CodeCtx<'_>,
) {
    // 缩略下 `Px` 随布局比 z 缩；`Pct` 基于容器内宽，不能再乘 z。
    let z = if colors.still {
        colors.typo.body.size / 16.
    } else {
        1.
    };
    let available = available.max(1.0);
    let width = image
        .width
        .map(|spec| image_width(spec, available, z).min(available));
    md_image::render_html_image(
        ui,
        base,
        &image.src,
        &image.alt,
        width,
        Some(available),
        colors,
        code.images,
        &mut *code.remote,
        &mut *code.lightbox,
        &mut code.session.gifs,
    );
}
