//! 统一图片管线（Phase-12 M3）：`ImageNode` → 单一加载/尺寸/占位/流式/块级策略。
//!
//! 覆盖本地/data/远程、链接包图、SVG/GIF、引用未解析、表格单元与徽标流；媒体需求统一登记到
//! `BuiltBlock::media_requests`（L4 转 `Scene.media_requests`），不按语法入口分叉。

use std::path::PathBuf;

use crate::document::{DocPos, PlacePath};
use crate::media::image::{ImageContent, is_data_url, is_remote_url};
use crate::ports::ImageRequest;
use crate::scene::{Align, FontSpec as Font, Rect};
use crate::semantic::image::{ImageNode, ImageOrigin, ImageSizing, MediaRequest, MediaState};

use super::image::{image_a11y_name, image_compact_label, image_corner_radius, resolve_image};
use super::inline;
use super::layout::{BuiltBlock, Ctx, append_inline_at};
use super::text::TextEngineExt;
use super::types::Item;

struct LoadedImage {
    content: ImageContent,
    display: (f32, f32),
    radius: f32,
    source: Option<PathBuf>,
}

struct ResolvedImage {
    loaded: Option<LoadedImage>,
    message: Option<String>,
    request: Option<MediaRequest>,
}

fn local_source(ctx: &Ctx<'_>, url: &str) -> Option<PathBuf> {
    let url = url.trim();
    if is_data_url(url) || is_remote_url(url) {
        return None;
    }
    ctx.base_path.and_then(|base| resolve_image(base, url))
}

fn unresolved_state(image: &ImageNode) -> bool {
    image.source.trim().is_empty()
        || matches!(image.origin, ImageOrigin::Unresolved)
        || matches!(image.state, MediaState::Missing | MediaState::UnresolvedRef)
}

/// 统一加载/缩放/占位判定；解码上限与显示尺寸只由 `ImageSizing` + 可用宽 + `still` 决定。
fn resolve_image_node(ctx: &Ctx<'_>, image: &ImageNode, available: f32) -> ResolvedImage {
    if unresolved_state(image) {
        return ResolvedImage {
            loaded: None,
            message: None,
            request: None,
        };
    }
    let typo = &ctx.style.typo;
    let z = typo.z();
    let display_z = if ctx.style.still { z } else { 1.0 };
    let available = available.max(1.0);
    let (limit, explicit) = match image.sizing {
        ImageSizing::Px(px) => (px * display_z, true),
        ImageSizing::Percent(fraction) => (available * fraction, true),
        ImageSizing::Natural => (typo.image_max_width, false),
    };
    let max = limit.min(available).max(1.0);
    let max_px = (max * ctx.scale_factor)
        .ceil()
        .clamp(1.0, f32::from(u16::MAX)) as u32;
    let url = image.source.trim();
    let request = ImageRequest {
        url,
        max_px,
        base_path: ctx.base_path,
    };
    if let Some(content) = ctx.media.load_image(&request) {
        let (content_w, content_h) = content.size();
        let natural = (content_w * display_z, content_h * display_z);
        let scale = if natural.0 > 0.0 {
            if explicit {
                max / natural.0
            } else {
                (max / natural.0).min(1.0)
            }
        } else {
            display_z
        };
        let display = (natural.0 * scale, natural.1 * scale);
        let radius = image_corner_radius(z, display.0, display.1);
        return ResolvedImage {
            loaded: Some(LoadedImage {
                content: (*content).clone(),
                display,
                radius,
                source: local_source(ctx, url),
            }),
            message: None,
            request: None,
        };
    }
    let message = ctx.media.image_error(&request, ctx.localizer);
    let request = media_request(image, max_px);
    ResolvedImage {
        loaded: None,
        message,
        request,
    }
}

fn media_request(image: &ImageNode, max_px: u32) -> Option<MediaRequest> {
    let source = image.source.trim();
    if source.is_empty() || matches!(image.origin, ImageOrigin::Unresolved) {
        return None;
    }
    Some(MediaRequest::new(
        source,
        image.origin,
        image.format,
        Some(max_px as f32),
    ))
}

fn push_request(out: &mut BuiltBlock, request: Option<MediaRequest>) {
    let Some(request) = request else {
        return;
    };
    extend_requests(out, std::iter::once(request));
}

/// 合并媒体请求（同源/来源轴取最大目标宽）。
pub(super) fn extend_requests(
    out: &mut BuiltBlock,
    requests: impl IntoIterator<Item = MediaRequest>,
) {
    for request in requests {
        if let Some(existing) = out
            .media_requests
            .iter_mut()
            .find(|pending| pending.source == request.source && pending.origin == request.origin)
        {
            let width = match (existing.target_px_width, request.target_px_width) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) => Some(a),
                (None, b) => b,
            };
            existing.target_px_width = width;
            continue;
        }
        out.media_requests.push(request);
    }
}

/// 块级图片（独占图）：居中/对齐显示 + alt 题注；失败/未就绪走统一 Block 占位卡片。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_image_block(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    image: &ImageNode,
    object_anchor: Option<usize>,
    align: Align,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    show_caption: bool,
) -> f32 {
    let anchor = object_anchor.map(|offset| DocPos {
        block: out.id,
        path: path.clone(),
        offset,
    });
    let typo = &ctx.style.typo;
    let colors = ctx.style.colors;
    let z = typo.z();
    let resolved = resolve_image_node(ctx, image, width);
    push_request(out, resolved.request);
    if let Some(loaded) = resolved.loaded {
        let free = (width - loaded.display.0).max(0.0);
        let x = match align {
            Align::Left => origin_x,
            Align::Right => origin_x + free,
            Align::Center => origin_x + free * 0.5,
        };
        let label = image_a11y_name(image);
        out.items.push(Item::Image {
            content: loaded.content,
            rect: Rect::new(x, origin_y, loaded.display.0, loaded.display.1),
            radius: loaded.radius,
            alt: label,
            source: loaded.source,
            anchor,
            url: image.source.trim().to_owned(),
            raw_alt: image.alt.clone(),
            title: image.title.clone(),
            link: super::media_card::linked_url(image).map(str::to_owned),
        });
        let mut y = origin_y + loaded.display.1;
        if show_caption && !image.alt.is_empty() {
            y += 8.0 * z;
            let atoms = super::media_card::plain_text(&image.alt);
            let laid = append_inline_at(
                ctx,
                out,
                path,
                &atoms,
                Font::ui(typo.body.size),
                typo.body.size,
                colors.caption,
                typo.body.line_height,
                origin_x,
                y,
                width,
                false,
                align,
            );
            y += laid.height;
        }
        return y - origin_y;
    }
    let height = 140.0 * z;
    let fill_h = height - 28.0 * z;
    out.items.push(Item::Fill {
        rect: Rect::new(origin_x, origin_y, width, fill_h),
        color: colors.inline_fill,
        radius: 8.0 * z,
    });
    let alt = if image.alt.trim().is_empty() {
        "图片".to_owned()
    } else {
        image.alt.trim().to_owned()
    };
    let label = format!("{alt}({})", image.source);
    let a11y = image_a11y_name(image);
    out.items.push(Item::A11yImage {
        rect: Rect::new(origin_x, origin_y, width, fill_h),
        label: a11y,
        anchor,
    });
    let line_h = typo.caption_size * 1.6;
    let lines = if resolved.message.is_some() { 2.0 } else { 1.0 };
    let mut y = origin_y + ((fill_h - line_h * lines) * 0.5).max(0.0);
    for text in std::iter::once(label).chain(resolved.message) {
        let atoms = super::media_card::plain_text(&text);
        append_inline_at(
            ctx,
            out,
            path,
            &atoms,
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

/// 图片链接目标：`DocPos`（Markdown run / HTML 块）+ 容器内零基图序。
type LinkAnchor = (DocPos, u32);

/// 图片槽源码：文本、整块 raw 内起始偏移与是否可编辑（HTML `<img>` 标签映射整块 raw；
/// 行内徽标/图片只读展示）。
#[derive(Clone)]
pub(super) struct RowSource {
    pub(super) text: String,
    pub(super) offset: usize,
    pub(super) editable: bool,
}

struct RowEntry {
    width: f32,
    height: f32,
    anchor: Option<LinkAnchor>,
    source: Option<RowSource>,
    kind: RowKind,
}

enum RowKind {
    Image {
        content: ImageContent,
        radius: f32,
        source: Option<PathBuf>,
        label: String,
        url: String,
        raw_alt: String,
        title: Option<String>,
        link: Option<String>,
    },
    Placeholder {
        text: String,
        a11y: String,
    },
}

/// 统一图片流（段落/徽标链/HTML 连续图/表格单元）：同一行横向排、行宽换行、行内垂直居中。
///
/// `wrap=true` 时按行宽折行（段落/徽标/HTML 图）；`wrap=false` 用于表格单元格单行槽（顶部对齐）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_image_row(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    images: &[&ImageNode],
    anchors: &[Option<LinkAnchor>],
    sources: &[Option<RowSource>],
    align: Align,
    available: f32,
    gap: f32,
    wrap: bool,
    origin_x: f32,
    origin_y: f32,
) -> f32 {
    if images.is_empty() {
        return 0.0;
    }
    let typo = &ctx.style.typo;
    let colors = ctx.style.colors;
    let available = available.max(1.0);
    let body_font = Font::ui(typo.body.size);
    let mut entries: Vec<RowEntry> = Vec::with_capacity(images.len());
    for (index, image) in images.iter().enumerate() {
        let anchor = anchors.get(index).cloned().flatten();
        let source = sources.get(index).cloned().flatten();
        let resolved = resolve_image_node(ctx, image, available);
        push_request(out, resolved.request);
        if let Some(loaded) = resolved.loaded {
            let source_image = images[index];
            entries.push(RowEntry {
                width: loaded.display.0,
                height: loaded.display.1,
                anchor,
                source,
                kind: RowKind::Image {
                    content: loaded.content,
                    radius: loaded.radius,
                    source: loaded.source,
                    label: image_a11y_name(image),
                    url: source_image.source.trim().to_owned(),
                    raw_alt: source_image.alt.clone(),
                    title: source_image.title.clone(),
                    link: super::media_card::linked_url(source_image).map(str::to_owned),
                },
            });
        } else {
            let text = image_compact_label(image);
            let width = ctx.engine.width(body_font, &text).min(available).max(1.0);
            entries.push(RowEntry {
                width,
                height: typo.body.line_height,
                anchor,
                source,
                kind: RowKind::Placeholder {
                    text,
                    a11y: image_a11y_name(image),
                },
            });
        }
    }
    let mut lines: Vec<(usize, usize)> = Vec::new();
    if wrap {
        let mut start = 0usize;
        let mut used = 0.0f32;
        for (index, entry) in entries.iter().enumerate() {
            if index > start && used + gap + entry.width > available + 0.5 {
                lines.push((start, index));
                start = index;
                used = 0.0;
            }
            used += if index == start {
                entry.width
            } else {
                gap + entry.width
            };
        }
        lines.push((start, entries.len()));
    } else {
        lines.push((0, entries.len()));
    }
    let mut y = origin_y;
    for (line_index, (from, to)) in lines.iter().enumerate() {
        if line_index > 0 {
            y += gap;
        }
        let mut row_w = 0.0f32;
        let mut row_h = 0.0f32;
        for (offset, entry) in entries[*from..*to].iter().enumerate() {
            if offset > 0 {
                row_w += gap;
            }
            row_w += entry.width;
            row_h = row_h.max(entry.height);
        }
        let free = (available - row_w).max(0.0);
        let x_start = match align {
            Align::Center => free * 0.5,
            Align::Right => free,
            Align::Left => 0.0,
        };
        let mut x = origin_x + x_start;
        for (entry_pos, entry) in entries[*from..*to].iter().enumerate() {
            let top = if wrap {
                y + (row_h - entry.height) * 0.5
            } else {
                y
            };
            let rect = Rect::new(x, top, entry.width, entry.height);
            let (radius, zoomable) = match &entry.kind {
                RowKind::Image {
                    content,
                    radius,
                    source,
                    label,
                    url,
                    raw_alt,
                    title,
                    link,
                } => {
                    out.items.push(Item::Image {
                        content: content.clone(),
                        rect,
                        radius: *radius,
                        alt: label.clone(),
                        source: source.clone(),
                        anchor: entry.anchor.as_ref().map(|(pos, _)| pos.clone()),
                        url: url.clone(),
                        raw_alt: raw_alt.clone(),
                        title: title.clone(),
                        link: link.clone(),
                    });
                    (*radius, true)
                }
                RowKind::Placeholder { text, a11y } => {
                    let font = body_font;
                    let baseline = top
                        + inline::baseline_in(
                            &ctx.engine.font_metrics(font),
                            typo.body.line_height,
                        );
                    out.items.push(Item::Text {
                        x,
                        baseline_y: baseline,
                        text: text.clone(),
                        font,
                        color: colors.caption,
                    });
                    out.items.push(Item::A11yImage {
                        rect,
                        label: a11y.clone(),
                        anchor: entry.anchor.as_ref().map(|(pos, _)| pos.clone()),
                    });
                    (8.0 * super::media_card::z(ctx), false)
                }
            };
            // 编辑页与阅读预览都登记媒体槽：预览也需右上角放大按钮（Q-245），
            // 仅缩略静态模式（still）不登记；预览下失败/未加载占位（zoomable=false）
            // 不登记，避免悬停只画 accent 空环（审计 45 附录）。
            if (ctx.options.editing || !ctx.style.still) && (ctx.options.editing || zoomable) {
                let original = images[*from + entry_pos];
                let mut spec = super::media_card::MediaSpec::new(
                    super::types::MediaKind::Image,
                    rect,
                    rect,
                    radius,
                );
                spec.zoomable = zoomable && !ctx.style.still;
                if ctx.options.editing {
                    let link = entry
                        .anchor
                        .clone()
                        .zip(super::media_card::linked_url(original))
                        .map(|((pos, index), url)| super::types::MediaLink {
                            pos,
                            index,
                            name: original.alt.clone(),
                            url: url.to_owned(),
                        });
                    spec.link = link;
                    if let Some(source) = &entry.source {
                        // HTML `<img>` 标签源码可编辑并映射回整块 raw；行内徽标/图片源码只读展示。
                        spec = spec.source(
                            source.text.clone(),
                            source.editable,
                            crate::document::PlacePath::Text,
                            source.offset,
                            origin_x,
                            available,
                        );
                    }
                }
                super::media_card::register_media(ctx, out, spec);
            }
            x += entry.width + gap;
        }
        y += row_h;
    }
    y - origin_y
}
