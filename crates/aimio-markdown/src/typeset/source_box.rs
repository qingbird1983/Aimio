//! 编辑显示态源码框与预览（Phase-12 M4a/M4d）：仅保留公式与 Mermaid 的「源码 + 渲染同显」
//! （编辑页暂定保留）；图片/HTML/frontmatter 与其余块族一律走阅读态唯一排版路径。

use crate::document::PlacePath;
use crate::scene::{Align, FontSpec as Font, Rect};
use crate::semantic::source::{LayoutBlock, LayoutFamily};
use crate::typeset::inline;
use crate::typeset::inline::Leaf;
use crate::typeset::inline_flat::synthetic_text;
use crate::typeset::inline_query;
use crate::typeset::layout::{BlockEnv, BuiltBlock, Ctx, append_inline_at};
use crate::typeset::quote::quoted_head;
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

/// 编辑态源码框（HTML/frontmatter 展开等）：可定位模型文本的源码卡片（`synthetic_text`
/// 自 offset 0 连续映射整段源文本）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_editable_source(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
) -> f32 {
    append_source_card(ctx, out, path, source, origin_x, origin_y, width.max(40.0))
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
    let Some(math) = ctx.media.layout_math(
        tex,
        true,
        math_spec.display_size,
        ctx.style.colors.text,
        ctx.engine,
    ) else {
        return card_h;
    };
    let preview_h = math.asc + math.desc + math_spec.pad_y * 2.0;
    let math_w = math.w.ceil().max(1.0);
    let x = origin_x + ((card_w - math_w) * 0.5).max(0.0);
    let baseline_y = origin_y + card_h + math_spec.pad_y + math.asc;
    let rect = Rect::new(x, origin_y + card_h, math_w, preview_h);
    let label = format!("formula: {}", quoted_head(tex));
    out.items.push(Item::Math {
        vector: std::rc::Rc::new(crate::media::math::to_vector_asset(&math)),
        x,
        baseline_y,
        rect,
        label,
        anchor: None,
    });
    card_h + preview_h
}

/// 编辑显示态块分派（`editing=true`）：公式与 Mermaid 保留「源码 + 渲染同显」，
/// `Definition`（Phase-20 M2）按原文位置显示可编辑源码框；其余块族（含图片/HTML/frontmatter/
/// 普通代码卡）返回 `None`，统一走阅读态唯一排版路径。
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
        LayoutFamily::Definition { raw } => {
            layout_editable_source(ctx, out, path, raw, origin_x, origin_y, width)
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
    let style = crate::render::diagram::DiagramStyle::new(ctx.style.colors, ctx.style.typo);
    match ctx.media.layout_mermaid(
        source,
        &style,
        card_w,
        background,
        ctx.engine,
        ctx.localizer,
    ) {
        Ok(layout) => {
            let (layout_w, layout_h) = layout.canvas_size();
            let pad = 18.0 * z;
            let x = origin_x + ((card_w - layout_w) * 0.5).max(0.0);
            let preview_h = layout_h + pad * 2.0;
            out.items.push(Item::Mermaid {
                vector: std::rc::Rc::new(crate::media::diagram::to_vector_asset(
                    &layout, ctx.engine,
                )),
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
                    mark_visibility: ctx.options.mark_visibility,
                    caret: None,
                    heading_level: None,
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
                ctx.options.editing,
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
