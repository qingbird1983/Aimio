//! 脚注定义块排版：左侧编号/回链标记列 + 右侧正文与子块。

use crate::render::reading::READING_FONT_SIZE_DEFAULT;
use crate::scene::{FontSpec as Font, Rect};
use crate::semantic::source::LayoutBlock;

use super::inline;
use super::layout::{BlockEnv, BuiltBlock, Ctx, layout_block_into};
use super::text::TextEngineExt;
use super::types::Item;

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_footnote(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    block: &LayoutBlock,
    identifier: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    env: BlockEnv,
) -> f32 {
    let typo = &ctx.style.typo;
    let colors = ctx.style.colors;
    let z = typo.z();
    let info = ctx
        .meta
        .footnote_numbers
        .get(identifier)
        .copied()
        .map(|number| {
            let backlinks = ctx
                .meta
                .footnote_backlinks
                .get(&number)
                .copied()
                .unwrap_or(0);
            (number, backlinks)
        });
    let marker_w = 36.0 * z;
    let marker_h = if let Some((number, backlinks)) = info {
        let font = Font::ui(12.0 * z);
        let baseline =
            origin_y + inline::baseline_in(&ctx.engine.font_metrics(font), typo.body.line_height);
        let mut x = origin_x;
        let mut marker_text = String::new();
        let mut push = |text: String, link: Option<String>| {
            let w = ctx.engine.width(font, &text);
            if let Some(url) = link {
                out.items.push(Item::Link {
                    rect: Rect::new(x, origin_y, w, typo.body.line_height),
                    url,
                    label: text.clone(),
                    underline_y: baseline - origin_y
                        + (ctx.engine.font_metrics(font).descent * 0.4).max(1.0),
                    thickness: (font.size / f32::from(READING_FONT_SIZE_DEFAULT)).max(1.0),
                    color: colors.link,
                });
            }
            marker_text.push_str(&text);
            out.items.push(Item::Text {
                x,
                baseline_y: baseline,
                text,
                font,
                color: colors.link,
            });
            x += w;
        };
        push(number.to_string(), None);
        for index in 0..backlinks {
            push(" ".to_owned(), None);
            push(
                "↩".to_owned(),
                Some(format!(
                    "{}{number}/{index}",
                    crate::typeset::footnote::FOOTNOTE_REF_PREFIX
                )),
            );
        }
        out.items.push(Item::Label {
            rect: Rect::new(origin_x, origin_y, marker_w, typo.body.line_height),
            text: marker_text,
        });
        typo.body.line_height
    } else {
        0.0
    };
    let indent = if info.is_some() { marker_w } else { 0.0 };
    let mut y = origin_y;
    for (index, child) in block.children.iter().enumerate() {
        if index > 0 {
            y += typo.block_gap;
        }
        let h = layout_block_into(
            ctx,
            out,
            child,
            origin_x + indent,
            y,
            (width - indent).max(1.0),
            env,
        );
        y += h;
    }
    (y - origin_y).max(marker_h)
}
