//! 块级操作胶囊场景发射（Phase-22 悬停瞬时化）：几何/文案来自排版期静态槽
//! `LaidBlock.chrome`，场景按瞬时 `UiState`（块悬停 / 按钮悬停 / 复制反馈）即时显隐与换色，
//! 不依赖重新排版。

use crate::ports::Localizer;
use crate::scene::{
    A11yNode, A11yRole, ActionKind, Align, Corners, DrawOp, HitPayload, HitRegion, IconOp, Rect,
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
) {
    if block.chrome.is_empty() {
        return;
    }
    let state = ui.of(block.id);
    let hovered = ui.block_hover == Some(block.id);
    let action_hover = ui
        .block_hover_action
        .filter(|(id, _)| *id == block.id)
        .map(|(_, kind)| kind);
    for chrome in &block.chrome {
        if !chrome.visible && !hovered {
            continue;
        }
        let rect = abs_rect(chrome.rect, top);
        if paint_visible {
            emit_chrome_paint(scene, chrome, top, action_hover);
        }
        let a11y = scene.a11y.len();
        let name = match chrome.kind {
            ActionKind::MediaSourceToggle => localizer.text(if state.source_open_block() {
                "richtext-media-source-close"
            } else {
                "richtext-media-source-open"
            }),
            _ => localizer.text(action_label_key(chrome.kind, &state)),
        };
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

fn emit_chrome_paint(scene: &mut Scene, chrome: &BlockChrome, top: f32, hover: Option<ActionKind>) {
    let fill = if hover == Some(chrome.kind) {
        chrome.hover_fill.unwrap_or(chrome.fill)
    } else {
        chrome.fill
    };
    scene.ops.push(DrawOp::Rect(RectOp {
        rect: abs_rect(chrome.rect, top),
        fill: Some(fill),
        border: None,
        corners: Corners::all(chrome.radius),
    }));
    scene.ops.push(DrawOp::Icon(IconOp {
        rect: abs_rect(chrome.icon_rect, top),
        name: chrome.icon,
        color: chrome.ink,
        native: false,
    }));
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
