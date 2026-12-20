//! 基座图片块与段落内联图片排版（Phase-12 W1）。

use aimio_richtext::{Align, Block, InlineObject, RichText};
use cpui::{Font, Rect};

use super::inline::{self, Leaf};
use super::layout::{BlockEnv, BuiltBlock, Ctx, append_inline};
use super::types::Item;
/// 加载块级图片内容（同步解码；按 url+像素上限缓存；远程图片 W2 再接入覆盖层加载态）。
pub(super) fn load_image_content(
    ctx: &Ctx<'_>,
    url: &str,
    max_px: u32,
) -> Option<std::rc::Rc<crate::preview::md_image::ImageContent>> {
    use crate::preview::md_image::decode::{self, ScaleTo};
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        if let Some(cached) = ctx.remote.borrow().get(url) {
            return Some(cached.clone());
        }
        let mut wanted = ctx.remote_wanted.borrow_mut();
        if !wanted
            .iter()
            .any(|(pending, px)| pending == url && *px >= max_px)
        {
            wanted.push((url.to_owned(), max_px));
        }
        return None;
    }
    let key = (url.to_owned(), max_px);
    if let Some(cached) = ctx.images.borrow().get(&key) {
        return cached.clone();
    }
    let result = if url.starts_with("data:") {
        decode::decode_data_url_scaled(url, Some(ScaleTo::Width(max_px)))
            .ok()
            .map(std::rc::Rc::new)
    } else {
        ctx.base_path
            .and_then(|base| crate::preview::md_inline::resolve_image(base, url))
            .and_then(|path| {
                let svg = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
                let limit = if svg {
                    None
                } else {
                    Some(ScaleTo::Width(max_px))
                };
                decode::load_file_scaled_raw(&path, limit)
                    .ok()
                    .map(|image| std::rc::Rc::new(image.into_content()))
            })
    };
    ctx.images.borrow_mut().insert(key, result.clone());
    result
}

type LoadedImage = (
    std::rc::Rc<crate::preview::md_image::ImageContent>,
    (f32, f32),
    f32,
    Option<std::path::PathBuf>,
);

/// 解码并计算图片显示尺寸（最大宽 = min(image_max_width, 列宽)，不放大）。
fn local_source(ctx: &Ctx<'_>, url: &str) -> Option<std::path::PathBuf> {
    let url = url.trim();
    if url.starts_with("data:") || url.starts_with("http://") || url.starts_with("https://") {
        return None;
    }
    ctx.base_path
        .and_then(|base| crate::preview::md_inline::resolve_image(base, url))
}

fn load_display_image(ctx: &Ctx<'_>, url: &str, width: f32) -> Option<LoadedImage> {
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let display_z = if ctx.style.still { z } else { 1.0 };
    let max = typo.image_max_width.min(width.max(1.0)).max(1.0);
    let max_px = (max * ctx.scale_factor)
        .ceil()
        .clamp(1.0, f32::from(u16::MAX)) as u32;
    let content = load_image_content(ctx, url, max_px)?;
    let (w, h) = content.size();
    let natural = (w * display_z, h * display_z);
    let scale = if natural.0 > 0.0 {
        (max / natural.0).min(1.0)
    } else {
        display_z
    };
    let display = (natural.0 * scale, natural.1 * scale);
    let radius = crate::preview::md_image::image_corner_radius(z, display.0, display.1);
    Some((content, display, radius, local_source(ctx, url)))
}

/// HTML 图片显示尺寸：`max_width` 给出时按该宽度缩放（可放大/缩小），否则不超过限制宽且不放大。
pub(super) fn load_html_image(
    ctx: &Ctx<'_>,
    url: &str,
    available: f32,
    max_width: Option<f32>,
) -> Option<LoadedImage> {
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let display_z = if ctx.style.still { z } else { 1.0 };
    let max = max_width
        .unwrap_or(typo.image_max_width)
        .min(available.max(1.0))
        .max(1.0);
    let max_px = (max * ctx.scale_factor)
        .ceil()
        .clamp(1.0, f32::from(u16::MAX)) as u32;
    let content = load_image_content(ctx, url, max_px)?;
    let (w, h) = content.size();
    let natural = (w * display_z, h * display_z);
    let scale = if natural.0 > 0.0 {
        if max_width.is_some() {
            max / natural.0
        } else {
            (max / natural.0).min(1.0)
        }
    } else {
        display_z
    };
    let display = (natural.0 * scale, natural.1 * scale);
    let radius = crate::preview::md_image::image_corner_radius(z, display.0, display.1);
    Some((content, display, radius, local_source(ctx, url)))
}

/// 块级图片：居中显示（最大宽 = min(image_max_width, 列宽)），alt 题注在下（gap 8z）。
pub(super) fn layout_image(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    meta: &aimio_richtext::meta::ImageMeta,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let typo = &ctx.style.typo;
    let colors = ctx.style.colors;
    let z = typo.body.size / 16.0;
    if let Some((content, display, radius, source)) = load_display_image(ctx, &meta.url, width) {
        let x = origin_x + ((width - display.0) * 0.5).max(0.0);
        out.items.push(Item::Image {
            content,
            rect: Rect::new(x, origin_y, display.0, display.1),
            radius,
            alt: meta.alt.clone(),
            source,
        });
        let mut y = origin_y + display.1;
        if !meta.alt.is_empty() {
            y += 8.0 * z;
            let rich = RichText::plain(meta.alt.clone());
            let laid = append_inline(
                ctx,
                out,
                chain,
                &rich,
                Font::ui(typo.body.size),
                typo.body.size,
                colors.caption,
                typo.body.line_height,
                origin_x,
                y,
                width,
                false,
                Align::Center,
            );
            y += laid.height;
        }
        y - origin_y
    } else {
        let height = 140.0 * z;
        let fill_h = height - 28.0 * z;
        out.items.push(Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, fill_h),
            color: colors.inline_fill,
            radius: 8.0 * z,
        });
        let alt = if meta.alt.trim().is_empty() {
            "图片"
        } else {
            meta.alt.trim()
        };
        let label = format!("{alt}({})", meta.url);
        let max_px = (typo.image_max_width.min(width.max(1.0)) * ctx.scale_factor)
            .ceil()
            .clamp(1.0, f32::from(u16::MAX)) as u32;
        let message = placeholder_message(ctx, &meta.url, max_px);
        let line_h = typo.caption_size * 1.6;
        let lines = if message.is_some() { 2.0 } else { 1.0 };
        let mut y = origin_y + ((fill_h - line_h * lines) * 0.5).max(0.0);
        for text in std::iter::once(label).chain(message) {
            let rich = RichText::plain(text);
            append_inline(
                ctx,
                out,
                chain,
                &rich,
                Font::ui(typo.caption_size),
                typo.caption_size,
                colors.caption,
                line_h,
                origin_x + 12.0 * z,
                y,
                (width - 24.0 * z).max(1.0),
                false,
                Align::Left,
            );
            y += line_h;
        }
        height
    }
}

/// 本地图片/坏 SVG 占位文案：失败时重取 decode 错误说明（仅失败路径执行）。
fn placeholder_message(ctx: &Ctx<'_>, url: &str, max_px: u32) -> Option<String> {
    use crate::preview::md_image::decode::{self, ScaleTo};
    let url = url.trim();
    if url.starts_with("http://") || url.starts_with("https://") {
        return None;
    }
    if url.starts_with("data:") {
        return decode::decode_data_url_scaled(url, Some(ScaleTo::Width(max_px)))
            .err()
            .map(|error| error.message());
    }
    let path = ctx
        .base_path
        .and_then(|base| crate::preview::md_inline::resolve_image(base, url))?;
    let svg = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"));
    let limit = if svg {
        None
    } else {
        Some(ScaleTo::Width(max_px))
    };
    decode::load_file_scaled_raw(&path, limit)
        .err()
        .map(|error| error.message())
}

/// 段落内联图片（预览 HTML 段落口径）：文本段与图片段按顺序竖排，段间间距 6z；
/// 图片不显题注、居中。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_paragraph_with_images(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    rich: &RichText,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    use crate::preview::html::{HtmlAlign, HtmlBlock, HtmlImageSpec};
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let gap = 6.0 * z;
    let mut ordered: Vec<Result<(usize, usize), aimio_richtext::meta::ImageMeta>> = Vec::new();
    let mut at = 0usize;
    for run in &rich.runs {
        let Some(object) = &run.marks.inline else {
            continue;
        };
        let Some(meta) = aimio_richtext::meta::image_object_meta(object, &ctx.meta.definitions)
        else {
            continue;
        };
        let start = run.range.start.min(rich.text.len());
        let end = run.range.end.min(rich.text.len());
        if start > at {
            ordered.push(Ok((at, start)));
        }
        ordered.push(Err(meta));
        at = end;
    }
    if at < rich.text.len() {
        ordered.push(Ok((at, rich.text.len())));
    }
    let mut y = origin_y;
    let mut first = true;
    let mut pending: Vec<HtmlBlock> = Vec::new();
    let flush =
        |out: &mut BuiltBlock, pending: &mut Vec<HtmlBlock>, first: &mut bool, y: &mut f32| {
            if pending.is_empty() {
                return;
            }
            if !*first {
                *y += gap;
            }
            *first = false;
            // 连续图片（空白/软换行分隔）沿用预览 `render_images` 的横向可换行流。
            *y += super::html::layout_image_flow(
                ctx,
                out,
                pending,
                HtmlAlign::Center,
                origin_x,
                *y,
                width,
            );
            pending.clear();
        };
    for part in ordered {
        match part {
            Ok((start, end)) => {
                if !has_visible_text(rich, start..end) {
                    continue;
                }
                let piece = slice_rich(rich, start..end);
                flush(out, &mut pending, &mut first, &mut y);
                if !first {
                    y += gap;
                }
                first = false;
                let laid = append_inline(
                    ctx,
                    out,
                    chain,
                    &piece,
                    Font::ui(typo.body.size),
                    typo.body.size,
                    super::layout::linear_color(ctx, env),
                    typo.body.line_height,
                    origin_x,
                    y,
                    width,
                    env.task_done,
                    super::layout::align_from_cpui(env.align),
                );
                y += laid.height;
            }
            Err(meta) => pending.push(HtmlBlock::Image(HtmlImageSpec {
                src: meta.url,
                alt: meta.alt,
                width: None,
                align: HtmlAlign::Center,
            })),
        }
    }
    flush(out, &mut pending, &mut first, &mut y);
    (y - origin_y).max(0.0)
}

/// 整段仅一个行内图片对象（含链接包裹/引用图）。
pub(super) fn is_single_image_text(rich: &RichText) -> bool {
    rich.text.chars().count() == 1
        && rich.text.starts_with(aimio_richtext::OBJECT_CHAR)
        && rich.runs.iter().any(|run| {
            matches!(
                run.marks.inline,
                Some(InlineObject::Image { .. } | InlineObject::ImageRef { .. })
            )
        })
}

/// 段落内含可解析的行内图片对象（直接图或引用图）。
pub(super) fn has_inline_image(
    rich: &RichText,
    defs: &std::collections::HashMap<String, String>,
) -> bool {
    rich.runs.iter().any(|run| {
        run.marks
            .inline
            .as_ref()
            .is_some_and(|o| aimio_richtext::meta::image_object_meta(o, defs).is_some())
    })
}

/// 富文本范围内是否含要作为文本段的内容：可见文字、公式、脚注上标等；
/// 仅空白、硬换行与纯 HTML 标签占位不算（旧预览 `render_paragraph` 不打断图片流）。
pub(super) fn has_visible_text(rich: &RichText, range: std::ops::Range<usize>) -> bool {
    let start = range.start.min(rich.text.len());
    let end = range.end.min(rich.text.len()).max(start);
    if start >= end {
        return false;
    }
    rich.runs.iter().any(|run| {
        let s = run.range.start.max(start);
        let e = run.range.end.min(end);
        if s >= e {
            return false;
        }
        match &run.marks.inline {
            None => rich.text[s..e].chars().any(|c| !c.is_whitespace()),
            Some(InlineObject::Break { .. } | InlineObject::RawHtml { .. }) => false,
            Some(_) => true,
        }
    })
}

pub(super) fn slice_rich(rich: &RichText, range: std::ops::Range<usize>) -> RichText {
    let start = range.start.min(rich.text.len());
    let end = range.end.min(rich.text.len()).max(start);
    let text = rich.text[start..end].to_owned();
    let runs = rich
        .runs
        .iter()
        .filter_map(|run| {
            let s = run.range.start.max(start);
            let e = run.range.end.min(end);
            if s >= e {
                return None;
            }
            Some(aimio_richtext::Run {
                range: s - start..e - start,
                marks: run.marks.clone(),
            })
        })
        .collect();
    RichText { text, runs }
}

pub(super) fn layout_image_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    chain: &[u32],
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let rich = RichText::plain(source);
    let laid = append_inline(
        ctx,
        out,
        chain,
        &rich,
        Font::ui(ctx.style.typo.body.size),
        ctx.style.typo.body.size,
        ctx.style.colors.caption,
        22.0,
        origin_x,
        origin_y,
        width,
        false,
        Align::Left,
    );
    laid.height
}

pub(super) fn layout_image_placeholder(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &Block,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    // W0 探针：不解码真实图片；以占位方框验证块级图片的间距/下移与几何槽位。
    let height = 140.0 * (ctx.style.typo.body.size / 16.0);
    out.items.push(Item::Fill {
        rect: Rect::new(origin_x, origin_y, width, height - 28.0),
        color: ctx.style.colors.inline_fill,
        radius: 8.0,
    });
    let alt = block
        .text
        .runs
        .iter()
        .find_map(|run| match &run.marks.inline {
            Some(InlineObject::Image { alt, .. }) | Some(InlineObject::ImageRef { alt, .. }) => {
                Some(alt.clone())
            }
            _ => None,
        })
        .unwrap_or_default();
    let label = format!("[图片] {alt}");
    let font = Font::ui(ctx.style.typo.caption_size);
    out.items.push(Item::Text {
        x: origin_x,
        baseline_y: origin_y + height - 10.0,
        text: label,
        font,
        color: ctx.style.colors.caption,
    });
    height
}
