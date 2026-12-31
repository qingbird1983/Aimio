//! 块级操作胶囊场景发射（Phase-22 悬停瞬时化）：几何/文案来自排版期静态槽
//! `LaidBlock.chrome`，场景按瞬时 `UiState`（块悬停 / 按钮悬停 / 复制反馈）即时显隐与换色，
//! 不依赖重新排版。

use crate::ports::Localizer;
use crate::scene::{
    A11yNode, A11yRole, Align, BorderSpec, Corners, DrawOp, HitPayload, HitRegion, IconOp, Rect,
    RectOp, Scene, TextOp,
};
use crate::typeset::types::{BlockChrome, LaidBlock, UiState};

use super::build_items::{abs_rect, action_label_key};

pub(super) fn emit_block_chrome(
    scene: &mut Scene,
    block: &LaidBlock,
    top: f32,
    ui: &UiState,
    localizer: &dyn Localizer,
    paint_visible: bool,
    display_expanded: bool,
) {
    let state = ui.of(block.id);
    let hovered = ui.block_hover == Some(block.id);
    if paint_visible
        && hovered
        && let Some(ring) = block.hover_ring
    {
        emit_hover_ring(scene, ring, top);
    }
    if block.chrome.is_empty() {
        return;
    }
    let action_hover = ui
        .block_hover_action
        .filter(|(id, _)| *id == block.id)
        .map(|(_, kind)| kind);
    for chrome in &block.chrome {
        if !chrome.visible && !hovered {
            continue;
        }
        let rect = abs_rect(chrome.rect, top);
        let self_hover = action_hover == Some(chrome.kind)
            || (chrome.hover_only && ui.lang_hover == Some(block.id));
        if paint_visible {
            emit_chrome_paint(scene, chrome, top, self_hover);
        }
        if chrome.hover_only {
            continue;
        }
        let a11y = scene.a11y.len();
        let name = localizer.text(action_label_key(chrome.kind, &state, display_expanded));
        scene.a11y.push(A11yNode {
            role: A11yRole::Button,
            name,
            rect,
            children: Vec::new(),
        });
        scene.hits.push(HitRegion {
            rect,
            payload: HitPayload::Action {
                kind: chrome.kind,
                scope: block.id,
                payload: chrome.payload.clone(),
            },
            a11y: Some(a11y),
        });
    }
}

/// 1px accent 像素对齐圆角发丝焦点环（与媒体悬停环同口径）。
fn emit_hover_ring(scene: &mut Scene, ring: crate::typeset::types::HoverRing, top: f32) {
    let x0 = ring.rect.x.round();
    let y0 = (top + ring.rect.y).round();
    let x1 = (ring.rect.x + ring.rect.width).round();
    let y1 = (top + ring.rect.y + ring.rect.height).round();
    let w = (x1 - x0 - 1.0).max(0.0);
    let h = (y1 - y0 - 1.0).max(0.0);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    scene.ops.push(DrawOp::Rect(RectOp {
        rect: Rect::new(x0 + 0.5, y0 + 0.5, w, h),
        fill: None,
        border: Some(BorderSpec {
            color: ring.color,
            width: 1.0,
            round: false,
        }),
        corners: Corners::all((ring.radius - 0.5).max(0.0)),
    }));
}

fn emit_chrome_paint(scene: &mut Scene, chrome: &BlockChrome, top: f32, hovered: bool) {
    let fill = if hovered {
        chrome.hover_fill.or(chrome.fill)
    } else {
        chrome.fill
    };
    if let Some(fill) = fill {
        scene.ops.push(DrawOp::Rect(RectOp {
            rect: abs_rect(chrome.rect, top),
            fill: Some(fill),
            border: None,
            corners: Corners::all(chrome.radius),
        }));
    }
    if chrome.icon_rect.width > 0.5 && chrome.icon_rect.height > 0.5 {
        scene.ops.push(DrawOp::Icon(IconOp {
            rect: abs_rect(chrome.icon_rect, top),
            name: chrome.icon,
            color: chrome.ink,
            native: false,
        }));
    }
    if !chrome.text.is_empty() {
        let baseline = top + chrome.baseline_y;
        scene.ops.push(DrawOp::Text(TextOp {
            rect: Rect::new(chrome.text_x, baseline, 0.0, 0.0),
            baseline,
            text: chrome.text.clone(),
            font: chrome.font,
            color: chrome.ink,
            align: Align::Left,
        }));
    }
}
