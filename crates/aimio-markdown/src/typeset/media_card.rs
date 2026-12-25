//! 编辑态媒体块悬停 chrome（图标按钮 / 焦点环）与统一源码卡（Phase-22）。

use crate::document::PlacePath;
use crate::scene::{Align, Color, FontSpec as Font, IconName, Rect};
use crate::semantic::LinkTarget;
use crate::semantic::image::ImageNode;

use super::inline_flat::synthetic_text;
use super::layout::{BuiltBlock, Ctx, append_inline_at};
use super::types::{ActionKind, BlockUiState, Item};

/// 图片外层网络链接（仅 `http://` / `https://`；D7）。
pub(super) fn network_url(image: &ImageNode) -> Option<&str> {
    match image.link.as_ref()? {
        LinkTarget::Url { url, .. } => {
            let lowered = url.trim().to_ascii_lowercase();
            (lowered.starts_with("http://") || lowered.starts_with("https://"))
                .then_some(url.trim())
        }
        LinkTarget::Unresolved { .. } => None,
    }
}

pub(super) const BTN: f32 = 24.0;
const BTN_RADIUS: f32 = 6.0;
const ICON: f32 = 16.0;
const BTN_GAP: f32 = 4.0;
const RING_PAD: f32 = 8.0;
const RING_RADIUS: f32 = 8.0;
const CARD_HEADER: f32 = 28.0;
const CARD_GAP: f32 = 8.0;

pub(super) fn z(ctx: &Ctx<'_>) -> f32 {
    ctx.style.typo.body.size / 16.0
}

/// 无模型映射的纯装饰文本（图片 alt 题注等；不参与可编辑光标映射）。
pub(super) fn plain_text(text: &str) -> Vec<super::inline_flat::FlatInline> {
    use crate::semantic::source::{InlineSource, SourcePiece};
    let mut atoms = synthetic_text(text);
    for atom in &mut atoms {
        atom.source = InlineSource::Text(vec![SourcePiece {
            len: text.len(),
            offset: None,
        }]);
    }
    atoms
}

/// 块内媒体项序号（`Item::Math/Mermaid/Image/A11yImage` 的发射顺序）。
pub(super) fn media_index(out: &BuiltBlock) -> u32 {
    out.items.iter().filter(|item| is_media(item)).count() as u32
}

pub(super) fn is_media(item: &Item) -> bool {
    matches!(
        item,
        Item::Math { .. } | Item::Mermaid { .. } | Item::Image { .. } | Item::A11yImage { .. }
    )
}

pub(super) fn button_bg_ink(
    ctx: &Ctx<'_>,
    ui: &BlockUiState,
    kind: ActionKind,
    copied: bool,
) -> (Color, Color) {
    let colors = ctx.style.colors;
    if copied && kind == ActionKind::MediaSourceCopy {
        (colors.code_copied_fill, colors.code_copied_ink)
    } else if ui.hover_action == Some(kind) {
        (colors.code_pill_hover, colors.code_header_ink)
    } else {
        (colors.code_pill_fill, colors.code_header_ink)
    }
}

/// 画图标按钮的底色与图标（不生成命中）。
pub(super) fn paint_icon_button(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    ui: &BlockUiState,
    rect: Rect,
    kind: ActionKind,
    icon: IconName,
    copied: bool,
) {
    let (bg, ink) = button_bg_ink(ctx, ui, kind, copied);
    out.items.push(Item::Fill {
        rect,
        color: bg,
        radius: BTN_RADIUS,
    });
    let inset = ((rect.width - ICON) * 0.5).max(0.0);
    let top = ((rect.height - ICON) * 0.5).max(0.0);
    out.items.push(Item::Icon {
        name: icon,
        rect: Rect::new(rect.x + inset, rect.y + top, ICON, ICON),
        color: ink,
    });
}

/// 画图标按钮并生成 `Item::Action` 命中。
#[allow(clippy::too_many_arguments)]
pub(super) fn push_icon_button(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    ui: &BlockUiState,
    rect: Rect,
    kind: ActionKind,
    icon: IconName,
    payload: String,
    interactive: bool,
) {
    paint_icon_button(ctx, out, ui, rect, kind, icon, false);
    if interactive {
        out.items.push(Item::Action {
            kind,
            rect,
            payload,
        });
    }
}

/// 1px accent 发丝焦点环（围绕媒体本体，圆角跟随媒体）。
pub(super) fn push_focus_ring(ctx: &Ctx<'_>, out: &mut BuiltBlock, media: Rect, radius: f32) {
    let pad = RING_PAD * z(ctx);
    out.items.push(Item::Border {
        rect: Rect::new(
            media.x - pad,
            media.y - pad,
            media.width + pad * 2.0,
            media.height + pad * 2.0,
        ),
        color: ctx.style.ui_accent,
        width: 1.0,
        radius: radius.max(RING_RADIUS * z(ctx)),
        inside: false,
    });
}

/// 媒体右上角按钮组（按传入顺序从左到右排；距右/顶各 `inset`）。
/// 返回各按钮 rect。
pub(super) fn right_button_rects(media: Rect, count: usize, inset: f32) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let total = count as f32 * BTN + (count - 1) as f32 * BTN_GAP;
    let start = media.right() - inset - total;
    (0..count)
        .map(|i| {
            Rect::new(
                start + i as f32 * (BTN + BTN_GAP),
                media.y + inset,
                BTN,
                BTN,
            )
        })
        .collect()
}

fn item_bottom(item: &Item) -> f32 {
    match item {
        Item::Text {
            baseline_y, font, ..
        } => *baseline_y + font.size * 0.32,
        Item::Fill { rect, .. }
        | Item::FillCorners { rect, .. }
        | Item::Border { rect, .. }
        | Item::Link { rect, .. }
        | Item::Task { rect, .. }
        | Item::Checkbox { rect, .. }
        | Item::Icon { rect, .. }
        | Item::NativeIcon { rect, .. }
        | Item::Label { rect, .. }
        | Item::A11yImage { rect, .. }
        | Item::Action { rect, .. }
        | Item::ImageLinkAction { rect, .. } => rect.y + rect.height,
        Item::Math {
            baseline_y, rect, ..
        } => (*baseline_y + font_est(rect.height)).max(rect.y + rect.height),
        Item::Mermaid { y, vector, .. } => *y + vector.height,
        Item::Image { rect, .. } => rect.y + rect.height,
        Item::Ring { center, radius, .. } => center.1 + radius,
    }
}

fn font_est(height: f32) -> f32 {
    height * 0.5
}

/// 统一源码卡（公式 / Mermaid / 图片共用）：卡头（复制 / 关闭）+ mono 源码正文。
///
/// `reveal` 为 0..=1000 展开进度；返回当前可见卡高（含进度裁剪）。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_source_card(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    source: &str,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    reveal: u16,
    editable: bool,
    ui: &BlockUiState,
) -> f32 {
    if reveal == 0 {
        return 0.0;
    }
    let spec = &ctx.style.typo.code;
    let colors = ctx.style.colors;
    let z = z(ctx);
    let card_w = width.max(40.0);
    let header_h = CARD_HEADER * z;
    let pad_x = spec.fallback_pad_x;
    let pad_y = spec.fallback_pad_y;
    let radius = spec.fallback_radius;
    // 先在临时块里排完整正文，得到完整内容高与文本项（避免污染 out 的 spans/lines）。
    let mut temp = BuiltBlock::new(out.id);
    let atoms = synthetic_text(source);
    let laid = append_inline_at(
        ctx,
        &mut temp,
        path,
        &atoms,
        Font::mono(spec.size),
        spec.size,
        colors.code_text,
        spec.line_height,
        origin_x + pad_x,
        origin_y + header_h + pad_y,
        (card_w - pad_x * 2.0).max(1.0),
        false,
        Align::Left,
    );
    let content_h = laid.height;
    let full_h = header_h + pad_y * 2.0 + content_h;
    let progress = (reveal.min(1000) as f32 / 1000.0).clamp(0.0, 1.0);
    let visible_h = if reveal >= 1000 {
        full_h
    } else {
        full_h * progress
    };
    let bottom = origin_y + visible_h;
    // 卡片底与描边（高度随进度裁剪）。
    out.items.push(Item::Fill {
        rect: Rect::new(origin_x, origin_y, card_w, visible_h),
        color: colors.code_fill,
        radius,
    });
    out.items.push(Item::Border {
        rect: Rect::new(origin_x, origin_y, card_w, visible_h),
        color: colors.code_border,
        width: spec.border,
        radius,
        inside: true,
    });
    if visible_h > header_h - 0.5 {
        out.items.push(Item::Fill {
            rect: Rect::new(
                origin_x + pad_x.min(12.0 * z),
                origin_y + header_h - 1.0,
                (card_w - pad_x.min(12.0 * z) * 2.0).max(0.0),
                1.0,
            ),
            color: colors.code_header_divider,
            radius: 0.0,
        });
    }
    // 卡头右侧：复制（左）+ 关闭（右），距右 4z。
    let (copy_rect, close_rect) =
        header_button_rects(Rect::new(origin_x, origin_y, card_w, full_h), z);
    if visible_h >= (close_rect.y - origin_y + BTN).max(copy_rect.y - origin_y + BTN) {
        let interactive = reveal >= 1000;
        let (copy_icon, copied) = if ui.copied {
            (IconName::Check, true)
        } else {
            (IconName::Copy, false)
        };
        paint_icon_button(
            ctx,
            out,
            ui,
            copy_rect,
            ActionKind::MediaSourceCopy,
            copy_icon,
            copied,
        );
        paint_icon_button(
            ctx,
            out,
            ui,
            close_rect,
            ActionKind::MediaSourceClose,
            IconName::Close,
            false,
        );
        if interactive {
            out.items.push(Item::Action {
                kind: ActionKind::MediaSourceCopy,
                rect: copy_rect,
                payload: source.to_owned(),
            });
            out.items.push(Item::Action {
                kind: ActionKind::MediaSourceClose,
                rect: close_rect,
                payload: String::new(),
            });
        }
    }
    // 正文逐行显现：仅保留底边不超过可见高度的文本项（进度到位后完整保留）。
    let full = reveal >= 1000;
    let body_items: Vec<Item> = temp
        .items
        .into_iter()
        .filter(|item| full || item_bottom(item) <= bottom + 0.5)
        .collect();
    out.items.extend(body_items);
    // 可编辑映射只在高进度完整态合并（动画期间只读）。
    if full && editable && !temp.text.is_empty() {
        if !out.text.is_empty() {
            out.text.push('\n');
        }
        let base = out.text.len();
        out.text.push_str(&temp.text);
        for mut span in temp.spans {
            span.range = span.range.start + base..span.range.end + base;
            out.spans.push(span);
        }
        for mut line in temp.lines {
            line.range = line.range.start + base..line.range.end + base;
            out.lines.push(line);
        }
        for mut leaf in temp.leaves {
            leaf.range = leaf.range.start + base..leaf.range.end + base;
            out.leaves.push(leaf);
        }
    }
    visible_h
}

pub(super) fn source_gap(ctx: &Ctx<'_>) -> f32 {
    CARD_GAP * z(ctx)
}

/// 源码卡头图标按钮几何（供测试/布局断言复用）。
pub(super) fn header_button_rects(card: Rect, z: f32) -> (Rect, Rect) {
    let header_h = CARD_HEADER * z;
    let btn_y = card.y + (header_h - BTN) * 0.5;
    let close = Rect::new(card.x + card.width - 4.0 * z - BTN, btn_y, BTN, BTN);
    let copy = Rect::new(close.x - BTN_GAP - BTN, btn_y, BTN, BTN);
    (copy, close)
}
