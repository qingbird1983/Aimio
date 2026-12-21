//! 编辑显示态源码框与预览（Phase-12 M4a）：Math / HTML / Image / Frontmatter 源码框 + 预览、
//! Mermaid 代码卡 + 预览（与编辑页现行显示态同规格；仅 `DisplayOptions.editing = true` 走此路径）。

use std::rc::Rc;

use crate::document::PlacePath;
use crate::ports::ImageRequest;
use crate::scene::{Align, FontSpec as Font, IconName, Rect};
use crate::semantic::image::{ImageNode, ImageOrigin, MediaState};
use crate::semantic::source::{LayoutBlock, LayoutFamily};
use crate::typeset::inline::{self, Leaf};
use crate::typeset::inline_flat::synthetic_text;
use crate::typeset::inline_query;
use crate::typeset::layout::{BlockEnv, BuiltBlock, Ctx, append_inline_at};
use crate::typeset::quote::quoted_head;
use crate::typeset::text::TextEngineExt;
use crate::typeset::types::Item;

/// 追加源码框卡片（mono 源码文本 + 卡片底/描边）；返回卡片高（不含下方预览）。
#[allow(clippy::too_many_arguments)]
fn append_source_card(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    card_w: f32,
) -> f32 {
    let spec = &ctx.style.typo.code;
    let colors = ctx.style.colors;
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let items_before = out.items.len();
    let atoms = synthetic_text(source);
    let laid = append_inline_at(
        ctx,
        out,
        path,
        &atoms,
        Font::mono(spec.size),
        spec.size,
        colors.code_text,
        spec.line_height,
        origin_x + pad_x,
        origin_y + pad_y,
        (card_w - pad_x * 2.0).max(1.0),
        false,
        Align::Left,
    );
    let card_h = pad_y * 2.0 + laid.height;
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, card_w, card_h),
            color: colors.code_fill,
            radius: spec.fallback_radius,
        },
    );
    out.items.insert(
        (items_before + 1).min(out.items.len()),
        Item::Border {
            rect: Rect::new(origin_x, origin_y, card_w, card_h),
            color: colors.code_border,
            width: spec.border,
            radius: spec.fallback_radius,
            inside: true,
        },
    );
    card_h
}

/// 编辑态公式块：源码框 + 下方公式预览（无公式结果时只有源码框）。
pub(super) fn layout_math_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    tex: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let card_w = width.max(40.0);
    let card_h = append_source_card(ctx, out, path, tex, origin_x, origin_y, card_w);
    let math_spec = ctx.style.typo.math;
    let Some(math) =
        ctx.media
            .layout_math(tex, true, math_spec.display_size, ctx.style.colors.text)
    else {
        return card_h;
    };
    let preview_h = math.ascent + math.descent + math_spec.pad_y * 2.0;
    let math_w = math.width.ceil().max(1.0);
    let x = origin_x + ((card_w - math_w) * 0.5).max(0.0);
    let baseline_y = origin_y + card_h + math_spec.pad_y + math.ascent;
    let rect = Rect::new(x, origin_y + card_h, math_w, preview_h);
    let label = format!("formula: {}", quoted_head(tex));
    out.items.push(Item::Math {
        math: Rc::new(math),
        x,
        baseline_y,
        rect,
        label,
    });
    card_h + preview_h
}

/// 编辑态 HTML 块：源码框 + 下方纯文本预览（与 `semantic::html::preview_text` 同口径）。
pub(super) fn layout_html_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let card_w = width.max(40.0);
    let card_h = append_source_card(ctx, out, path, raw, origin_x, origin_y, card_w);
    let preview = crate::semantic::html::preview_text(raw, ctx.style.colors.is_dark);
    if preview.is_empty() {
        return card_h;
    }
    let typo = &ctx.style.typo;
    let body = typo.body;
    let gap = 8.0 * (body.size / 16.0);
    let atoms = synthetic_text(&preview);
    let laid = inline::layout(
        &Leaf {
            block: out.id,
            path,
            atoms: &atoms,
            media: ctx.media,
            cell: false,
        },
        ctx.style,
        ctx.engine,
        Font::ui(body.size),
        body.size,
        ctx.style.colors.text,
        body.line_height,
        card_w,
        false,
        Align::Left,
    );
    out.items.extend(inline_query::items(
        &laid,
        ctx.engine,
        origin_x,
        origin_y + card_h + gap,
    ));
    card_h + gap + laid.height
}

fn fit_text(ctx: &Ctx<'_>, font: Font, text: &str, max_w: f32) -> String {
    if ctx.engine.width(font, text) <= max_w {
        return text.to_owned();
    }
    let mut out = String::new();
    let ellipsis = "…";
    for ch in text.chars() {
        let mut probe = out.clone();
        probe.push(ch);
        probe.push_str(ellipsis);
        if ctx.engine.width(font, &probe) > max_w {
            break;
        }
        out.push(ch);
    }
    out.push_str(ellipsis);
    out
}

/// 编辑态独占图片预览（不套 `image_max_width`：只按 card_w 缩小不放；远程不加载显示远程占位）。
/// 与编辑页 `richtext/image.rs::image_geometry` + `layout_source(Image)` 同口径；返回预览总高
/// （图片/占位 + alt 题注，起点 `origin_y` 为预览区顶）。
fn append_image_preview(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    image: &ImageNode,
    origin_x: f32,
    origin_y: f32,
    max_w: f32,
) -> f32 {
    let typo = &ctx.style.typo;
    let body = typo.body;
    let z = body.size / 16.0;
    let colors = ctx.style.colors;
    let url = image.source.trim();
    let remote = url.starts_with("http://") || url.starts_with("https://") || url.starts_with("//");
    let unresolved = url.is_empty()
        || matches!(image.origin, ImageOrigin::Unresolved)
        || matches!(image.state, MediaState::Missing | MediaState::UnresolvedRef);
    let mut loaded = None;
    let mut failed = false;
    let mut pending = false;
    if !remote && !unresolved {
        let max_px = (max_w * ctx.scale_factor)
            .ceil()
            .clamp(1.0, f32::from(u16::MAX)) as u32;
        let request = ImageRequest {
            url,
            max_px,
            base_path: ctx.base_path,
        };
        if let Some(asset) = ctx.media.load_image(&request) {
            loaded = Some(asset);
        } else if ctx.media.image_error(&request).is_some() {
            failed = true;
        } else {
            pending = true;
        }
    }
    let (w, h, x_off) = if let Some(asset) = &loaded {
        let scale = if asset.width > 0.0 {
            (max_w / asset.width).min(1.0)
        } else {
            1.0
        };
        let w = (asset.width * scale).max(1.0);
        let h = (asset.height * scale).max(1.0);
        (w, h, ((max_w - w) * 0.5).max(0.0))
    } else {
        let w = max_w.min(240.0);
        (w, 120.0, ((max_w - w) * 0.5).max(0.0))
    };
    let x = origin_x + x_off;
    let radius = 8.0 * z;
    if let Some(asset) = loaded {
        let source = (!remote && !unresolved)
            .then(|| {
                ctx.base_path
                    .and_then(|base| super::image::resolve_image(base, url))
            })
            .flatten();
        out.items.push(Item::Image {
            content: asset.handle,
            rect: Rect::new(x, origin_y, w, h),
            radius: super::image::image_corner_radius(z, w, h),
            alt: super::image::image_a11y_name(image),
            source,
        });
    } else {
        out.items.push(Item::Fill {
            rect: Rect::new(x, origin_y, w, h),
            color: colors.border,
            radius,
        });
        out.items.push(Item::Fill {
            rect: Rect::new(
                x + 1.0,
                origin_y + 1.0,
                (w - 2.0).max(0.0),
                (h - 2.0).max(0.0),
            ),
            color: colors.code_fill,
            radius: (radius - 1.0).max(0.0),
        });
        let message = if remote {
            ctx.localizer.text("richtext-image-remote")
        } else if failed {
            ctx.localizer.text("richtext-image-failed")
        } else if pending {
            ctx.localizer.text("preview-image-loading")
        } else {
            ctx.localizer.text("richtext-image-failed")
        };
        let font = Font::ui(body.size);
        let fitted = fit_text(ctx, font, &message, w - 24.0);
        let (own, _) = inline::font_box(ctx.engine, font);
        let text_w = ctx.engine.width(font, &fitted);
        let top = origin_y + (h - body.line_height) * 0.5;
        out.items.push(Item::Text {
            x: x + (w - text_w) * 0.5,
            baseline_y: top + own,
            text: fitted,
            font,
            color: colors.caption,
        });
        out.items.push(Item::A11yImage {
            rect: Rect::new(x, origin_y, w, h),
            label: super::image::image_a11y_name(image),
        });
    }
    let alt = image.alt.as_str();
    let caption_h = if alt.is_empty() {
        0.0
    } else {
        let font = Font::ui(body.size);
        let atoms = synthetic_text(alt);
        let laid = inline::layout(
            &Leaf {
                block: out.id,
                path: &PlacePath::Text,
                atoms: &atoms,
                media: ctx.media,
                cell: false,
            },
            ctx.style,
            ctx.engine,
            font,
            body.size,
            colors.caption,
            body.line_height,
            max_w,
            false,
            Align::Left,
        );
        let (own, _) = inline::font_box(ctx.engine, font);
        let caption_top = origin_y + h + 8.0 * z;
        for (index, line) in laid.lines.iter().enumerate() {
            let Some(slice) = alt.get(line.range.clone()) else {
                continue;
            };
            if slice.is_empty() {
                continue;
            }
            let text_w = ctx.engine.width(font, slice);
            out.items.push(Item::Text {
                x: origin_x + ((max_w - text_w) * 0.5).max(0.0),
                baseline_y: caption_top + index as f32 * body.line_height + own,
                text: slice.to_owned(),
                font,
                color: colors.caption,
            });
        }
        8.0 * z + laid.lines.len().max(1) as f32 * body.line_height
    };
    h + caption_h
}

/// 编辑态独占图片块：源码框 + 下方图片预览（自然尺寸缩小 / 占位 + alt 题注）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_image_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    image: &ImageNode,
    source_text: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let card_w = width.max(40.0);
    let card_h = append_source_card(ctx, out, path, source_text, origin_x, origin_y, card_w);
    let gap = 8.0 * (ctx.style.typo.body.size / 16.0);
    let preview_h =
        append_image_preview(ctx, out, image, origin_x, origin_y + card_h + gap, card_w);
    card_h + gap + preview_h
}

/// 编辑态 frontmatter 展开：源码框 + 右上折叠按钮（ChevronUp）。
pub(super) fn layout_frontmatter_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let spec = &ctx.style.typo.code;
    let z = ctx.style.typo.body.size / 16.0;
    let card_w = width.max(40.0);
    let card_h = append_source_card(ctx, out, path, raw, origin_x, origin_y, card_w);
    let size = 24.0 * z;
    let fold_x = (card_w - spec.pill_edge - size).max(0.0);
    let fold_y = spec.fallback_pad_y * 0.4;
    let inset = (size * 0.2).max(2.0);
    out.items.push(Item::Icon {
        name: IconName::ChevronUp,
        rect: Rect::new(
            origin_x + fold_x + inset,
            origin_y + fold_y + inset,
            (size - inset * 2.0).max(1.0),
            (size - inset * 2.0).max(1.0),
        ),
        color: ctx.style.colors.caption,
    });
    card_h
}

/// 编辑态 frontmatter 折叠摘要行（与编辑页口径一致：caption 色、40z 左缩进）。
pub(super) fn layout_frontmatter_summary_edit(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    raw: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    let typo = &ctx.style.typo;
    let body = typo.body;
    let z = body.size / 16.0;
    let summary = crate::document::meta::frontmatter_summary(raw);
    let atoms = synthetic_text(&summary);
    let laid = append_inline_at(
        ctx,
        out,
        path,
        &atoms,
        Font::ui(body.size),
        body.size,
        ctx.style.colors.caption,
        body.line_height,
        origin_x + 40.0 * z,
        origin_y,
        (width - 40.0 * z).max(1.0),
        false,
        Align::Left,
    );
    laid.height
}

/// 编辑显示态块分派（`editing=true`）：返回 `Some(高度)` 走源码框/编辑显示态；
/// 其余块族返回 `None` 交回阅读态唯一排版路径（Callout/Table/Code 等共用同一实现）。
pub(super) fn layout_editing_block(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    env: BlockEnv,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> Option<f32> {
    let path = &block.path;
    Some(match &block.family {
        LayoutFamily::CodeBlock { lang, source }
            if lang
                .as_deref()
                .is_some_and(|language| language.eq_ignore_ascii_case("mermaid")) =>
        {
            layout_mermaid_code(ctx, out, path, source, origin_x, origin_y, width, env)
        }
        LayoutFamily::CodeBlock { .. } => return None,
        LayoutFamily::MathBlock { tex } => {
            layout_math_source(ctx, out, path, tex, origin_x, origin_y, width)
        }
        LayoutFamily::Diagram {
            kind: crate::semantic::DiagramKind::Mermaid,
            source,
        } => layout_mermaid_code(ctx, out, path, source, origin_x, origin_y, width, env),
        LayoutFamily::ImageBlock(image) => layout_image_source(
            ctx,
            out,
            path,
            image,
            block.edit_source.as_deref().unwrap_or_default(),
            origin_x,
            origin_y,
            width,
        ),
        LayoutFamily::Frontmatter { raw } => {
            if ctx.ui.of(out.id).frontmatter_open {
                layout_frontmatter_source(ctx, out, path, raw, origin_x, origin_y, width)
            } else {
                layout_frontmatter_summary_edit(ctx, out, path, raw, origin_x, origin_y, width)
            }
        }
        _ => return None,
    })
}

/// 编辑态 Mermaid 代码块：代码卡（语言 pill "Mermaid"）+ 下方图表预览 / 错误行。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_mermaid_code(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let card_h = super::code::layout_code(
        ctx,
        out,
        path,
        source,
        origin_x,
        origin_y,
        width,
        env,
        Some("mermaid"),
    );
    let typo = &ctx.style.typo;
    let z = typo.body.size / 16.0;
    let card_w = width.max(40.0);
    let background = if ctx.style.colors.is_dark {
        crate::scene::Color::hex(0x181818)
    } else {
        crate::scene::Color::hex(0xffffff)
    };
    match ctx
        .media
        .layout_mermaid(source, card_w, background, ctx.style.colors.is_dark)
    {
        Ok(layout) => {
            let pad = 18.0 * z;
            let x = origin_x + ((card_w - layout.width) * 0.5).max(0.0);
            let preview_h = layout.height + pad * 2.0;
            out.items.push(Item::Mermaid {
                layout: Rc::new(layout),
                x,
                y: origin_y + card_h + pad,
                label: format!("mermaid: {}", quoted_head(source)),
            });
            card_h + preview_h
        }
        Err(message) => {
            let gap = 8.0 * z;
            let text = format!("⚠ {message}");
            let atoms = synthetic_text(&text);
            let laid = inline::layout(
                &Leaf {
                    block: out.id,
                    path,
                    atoms: &atoms,
                    media: ctx.media,
                    cell: false,
                },
                ctx.style,
                ctx.engine,
                Font::ui(typo.body.size),
                typo.body.size,
                ctx.style.colors.caption,
                typo.body.line_height,
                card_w,
                false,
                Align::Left,
            );
            out.items.extend(inline_query::items(
                &laid,
                ctx.engine,
                origin_x,
                origin_y + card_h + gap,
            ));
            card_h + gap + laid.height
        }
    }
}
