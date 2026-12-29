//! 代码家族卡片（代码块 / Mermaid）公共骨架与顶栏 chrome：
//! 卡片底/边框、折叠按钮、语言名胶囊、右侧操作按钮（横滚/复制/放大/源码）。
//! 几何/文案在排版期算好，悬停显隐与悬停底色由场景按瞬时 `UiState` 消费（不重排）。

use crate::document::PlacePath;
use crate::scene::{Color, Corners, FontSpec as Font, IconName, Rect};

use super::inline;
use super::layout::{BuiltBlock, Ctx};
use super::text::TextEngineExt;
use super::types::{ActionKind, BlockChrome, HoverRing, Item};

#[derive(Clone, Copy, Default)]
pub(super) struct HeaderExtras {
    /// Mermaid：右上角「放大显示」按钮。
    pub zoom: bool,
    /// Mermaid（仅编辑页）：源码按钮；`Some(open)` 给图标状态。
    pub source: Option<bool>,
}

/// 卡片底 + 卡头底（顶部两角圆角；完全折叠时四角圆角）。不画卡头分隔线。
#[allow(clippy::too_many_arguments)]
pub(super) fn push_background(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    items_before: usize,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
    header_h: f32,
    spec: &crate::render::typography::CodeSpec,
    collapsed: bool,
) {
    let colors = ctx.style.colors;
    out.items.insert(
        items_before.min(out.items.len()),
        Item::Fill {
            rect: Rect::new(origin_x, origin_y, width, height),
            color: colors.code_fill,
            radius: spec.radius,
        },
    );
    let corners = if collapsed {
        Corners::all(spec.radius)
    } else {
        Corners {
            top_left: spec.radius,
            top_right: spec.radius,
            bottom_right: 0.0,
            bottom_left: 0.0,
        }
    };
    out.items.insert(
        (items_before + 1).min(out.items.len()),
        Item::FillCorners {
            rect: Rect::new(origin_x, origin_y, width, header_h),
            color: colors.code_header_fill,
            corners,
        },
    );
}

/// 卡片外框描边（颜色由调用方给：常规 `code_border`，源码激活态可传强调色）。
pub(super) fn push_border(
    out: &mut BuiltBlock,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
    spec: &crate::render::typography::CodeSpec,
    color: Color,
) {
    out.items.push(Item::Border {
        rect: Rect::new(origin_x, origin_y, width, height),
        color,
        width: spec.border,
        radius: spec.radius,
        inside: true,
    });
}

/// 记录悬停蓝色发丝焦点环（场景按 `block_hover` 瞬时发射）。
#[allow(clippy::too_many_arguments)]
pub(super) fn set_hover_ring(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    height: f32,
    spec: &crate::render::typography::CodeSpec,
) {
    out.hover_ring = Some(HoverRing {
        rect: Rect::new(origin_x, origin_y, width, height),
        radius: spec.radius,
        color: ctx.style.ui_accent,
    });
}

/// 顶栏：折叠三角 + 语言名（编辑态可点改语言）+ 右侧操作按钮组。
#[allow(clippy::too_many_arguments)]
pub(super) fn push_header(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    header_h: f32,
    label: &str,
    lang: Option<&str>,
    editing: bool,
    wrap: bool,
    copied: bool,
    value: &str,
    extras: HeaderExtras,
) {
    let spec = &ctx.style.typo.code;
    let colors = ctx.style.colors;
    let ui = ctx.ui.of(out.id);
    let pill_top = origin_y + (header_h - spec.pill_height) * 0.5;
    // 折叠按钮：常显、常态无底色、悬停显悬停底色。
    let fold_rect = Rect::new(
        origin_x + spec.pill_edge,
        pill_top,
        spec.pill_height,
        spec.pill_height,
    );
    let icon_size = spec.pill_font + 2.0;
    let fold_inset = (spec.pill_height - icon_size) * 0.5;
    out.chrome.push(BlockChrome {
        kind: ActionKind::CodeFold,
        rect: fold_rect,
        radius: spec.pill_radius,
        icon: if ui.code_collapsed {
            IconName::ChevronRight
        } else {
            IconName::ChevronDown
        },
        icon_rect: Rect::new(
            fold_rect.x + fold_inset,
            fold_rect.y + fold_inset,
            icon_size,
            icon_size,
        ),
        text: String::new(),
        text_x: 0.0,
        baseline_y: 0.0,
        font: Font::chrome(spec.pill_font),
        fill: None,
        hover_fill: Some(colors.code_pill_hover),
        ink: colors.code_header_ink,
        visible: true,
        hover_only: false,
        payload: String::new(),
    });
    push_language_chip(
        ctx, out, path, origin_x, origin_y, header_h, label, lang, editing, spec,
    );
    push_header_buttons(
        ctx, out, origin_x, origin_y, width, header_h, wrap, copied, value, extras,
    );
}

#[allow(clippy::too_many_arguments)]
fn push_language_chip(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    path: &PlacePath,
    origin_x: f32,
    origin_y: f32,
    header_h: f32,
    label: &str,
    lang: Option<&str>,
    editing: bool,
    spec: &crate::render::typography::CodeSpec,
) {
    let colors = ctx.style.colors;
    let ui = ctx.ui.of(out.id);
    let fence_shown = ctx.options.mark_visibility == crate::typeset::types::MarkVisibility::Smart
        && ui
            .caret
            .as_ref()
            .is_some_and(|caret| caret.path == *path && caret.offset == 0);
    let pill_label = if fence_shown {
        format!("```{}", lang.unwrap_or(""))
    } else {
        label.to_owned()
    };
    // 代码默认 13 为 1.0（审计 40·2：随 Phase-27 新代码规格重定标，恢复旧基准 14/14 的现状值）。
    let z = spec.size / 13.0;
    let pill_font = Font::chrome(spec.header_size).weight(500);
    let text_w = ctx.engine.width(pill_font, &pill_label).ceil();
    let pill_w = (text_w + spec.pill_pad_x * 2.0).max(56.0 * z);
    let pill_x = origin_x + spec.pill_edge + spec.pill_height + spec.pill_gap;
    let pill_y = origin_y + (header_h - spec.pill_height) * 0.5;
    let baseline =
        pill_y + inline::baseline_in(&ctx.engine.font_metrics(pill_font), spec.pill_height);
    let rect = Rect::new(pill_x, pill_y, pill_w, spec.pill_height);
    out.chrome.push(BlockChrome {
        kind: ActionKind::CodeLanguage,
        rect,
        radius: spec.pill_radius,
        icon: IconName::Text,
        icon_rect: Rect::new(0.0, 0.0, 0.0, 0.0),
        text: pill_label.clone(),
        text_x: pill_x + (pill_w - text_w) * 0.5,
        baseline_y: baseline,
        font: pill_font,
        fill: None,
        hover_fill: Some(colors.code_pill_hover),
        ink: colors.code_header_ink,
        visible: true,
        hover_only: true,
        payload: String::new(),
    });
    out.items.push(Item::Label {
        rect,
        text: pill_label,
    });
    if editing {
        // 编辑页语言名可点击改语言（阅读态不生成，保持只读语义）。
        out.items.push(Item::Action {
            kind: ActionKind::CodeLanguage,
            rect,
            payload: String::new(),
        });
    }
}

struct Button {
    kind: ActionKind,
    icon: IconName,
    text: String,
    payload: String,
    hover_fill: Option<crate::scene::Color>,
    ink: crate::scene::Color,
    visible: bool,
    icon_only: bool,
}

#[allow(clippy::too_many_arguments)]
fn push_header_buttons(
    ctx: &Ctx<'_>,
    out: &mut BuiltBlock,
    origin_x: f32,
    origin_y: f32,
    width: f32,
    header_h: f32,
    wrap: bool,
    copied: bool,
    value: &str,
    extras: HeaderExtras,
) {
    let spec = &ctx.style.typo.code;
    let colors = ctx.style.colors;
    let gap = 6.0;
    let button_font = Font::chrome(spec.pill_font);
    let metrics = ctx.engine.font_metrics(button_font);
    let icon_size = spec.pill_font + 2.0;
    let hover_fill = Some(colors.code_pill_hover);
    let mut buttons = Vec::new();
    {
        // 自动换行态：Text 图标 +「自动换行」悬停显示；横向滚动激活态：ArrowLeftRight +「横向滚动」常显蓝色。
        let (icon, text, ink, visible) = if wrap {
            (
                IconName::Text,
                ctx.localizer.text("preview-code-wrap"),
                colors.code_header_ink,
                false,
            )
        } else {
            (
                IconName::ArrowLeftRight,
                ctx.localizer.text("preview-code-scroll"),
                colors.code_active_pill_ink,
                true,
            )
        };
        buttons.push(Button {
            kind: ActionKind::CodeWrap,
            icon,
            text,
            payload: String::new(),
            hover_fill,
            ink,
            visible,
            icon_only: false,
        });
    }
    if !ctx.ui.hide_copy {
        let (icon, text, ink, visible) = if copied {
            (
                IconName::Check,
                ctx.localizer.text("preview-code-copied"),
                colors.code_copied_ink,
                true,
            )
        } else {
            (
                IconName::Copy,
                ctx.localizer.text("preview-code-copy"),
                colors.code_header_ink,
                false,
            )
        };
        buttons.push(Button {
            kind: ActionKind::CodeCopy,
            icon,
            text,
            payload: value.to_owned(),
            hover_fill,
            ink,
            visible,
            icon_only: false,
        });
    }
    if extras.zoom {
        buttons.push(Button {
            kind: ActionKind::CodeZoom,
            icon: IconName::Expand,
            text: ctx.localizer.text("preview-code-zoom"),
            payload: "0".to_owned(),
            hover_fill,
            ink: colors.code_header_ink,
            visible: false,
            icon_only: false,
        });
    }
    if let Some(open) = extras.source {
        buttons.push(Button {
            kind: ActionKind::MediaSourceToggle,
            icon: if open {
                IconName::Close
            } else {
                IconName::AngleBrackets
            },
            text: String::new(),
            payload: "0".to_owned(),
            hover_fill,
            ink: colors.code_header_ink,
            visible: false,
            icon_only: true,
        });
    }
    let widths: Vec<f32> = buttons
        .iter()
        .map(|button| {
            if button.icon_only {
                spec.pill_height
            } else {
                spec.pill_pad_x * 2.0
                    + icon_size
                    + gap
                    + ctx.engine.width(button_font, &button.text)
            }
        })
        .collect();
    let total_w: f32 =
        widths.iter().sum::<f32>() + spec.pill_gap * buttons.len().saturating_sub(1) as f32;
    let mut x = origin_x + width - spec.pill_edge - total_w;
    let button_y = origin_y + (header_h - spec.pill_height) * 0.5;
    let baseline = button_y + inline::baseline_in(&metrics, spec.pill_height);
    for (button, w) in buttons.into_iter().zip(widths) {
        let rect = Rect::new(x, button_y, w, spec.pill_height);
        let icon_x = if button.icon_only {
            x + (w - icon_size) * 0.5
        } else {
            x + spec.pill_pad_x
        };
        let text_x = if button.icon_only {
            x
        } else {
            x + spec.pill_pad_x + icon_size + gap
        };
        out.chrome.push(BlockChrome {
            kind: button.kind,
            rect,
            radius: spec.pill_radius,
            icon: button.icon,
            icon_rect: Rect::new(
                icon_x,
                button_y + (spec.pill_height - icon_size) * 0.5,
                icon_size,
                icon_size,
            ),
            text: button.text,
            text_x,
            baseline_y: baseline,
            font: button_font,
            fill: None,
            hover_fill: button.hover_fill,
            ink: button.ink,
            visible: button.visible,
            hover_only: false,
            payload: button.payload,
        });
        x += w + spec.pill_gap;
    }
}
