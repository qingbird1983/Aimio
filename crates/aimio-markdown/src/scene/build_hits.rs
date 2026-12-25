//! 块内命中区与无障碍类 Item 的发射(Link/Task/Label/A11yImage/Action;
//! 自 build_items.rs 拆出守 600 行门禁;审计 33.8)。

use super::build_items::{abs_rect, action_label_key};
use crate::ports::Localizer;
use crate::scene::{A11yNode, A11yRole, HitPayload, HitRegion, LinkUnderline, Scene};
use crate::typeset::types::{Item, UiState};

pub(super) fn emit_hit_items(scene: &mut Scene, item: &Item, top: f32, hit_visible: bool) {
    let Item::Link {
        rect,
        url,
        label,
        underline_y,
        thickness,
        color,
        edit,
    } = item
    else {
        return;
    };
    if !hit_visible {
        return;
    }
    let abs = abs_rect(*rect, top);
    let a11y = scene.a11y.len();
    scene.a11y.push(A11yNode {
        role: A11yRole::Link,
        name: label.clone(),
        rect: abs,
        children: Vec::new(),
    });
    scene.hits.push(HitRegion {
        rect: abs,
        payload: HitPayload::Link {
            url: url.clone(),
            title: None,
            underline: Some(LinkUnderline {
                offset_y: *underline_y,
                thickness: *thickness,
                color: *color,
            }),
            edit: edit.clone(),
        },
        a11y: Some(a11y),
    });
}

pub(super) fn emit_hit_a11y_items(
    scene: &mut Scene,
    item: &Item,
    block_id: crate::document::BlockId,
    top: f32,
    hit_visible: bool,
    ui: &UiState,
    localizer: &dyn Localizer,
) {
    match item {
        Item::Task {
            rect,
            checked,
            block,
            start,
            label,
        } => {
            if !hit_visible {
                return;
            }
            let Some(start) = *start else {
                return;
            };
            let abs = abs_rect(*rect, top);
            let a11y = scene.a11y.len();
            scene.a11y.push(A11yNode {
                role: A11yRole::Checkbox,
                name: localizer.text_with("preview-task-toggle", label),
                rect: abs,
                children: Vec::new(),
            });
            scene.hits.push(HitRegion {
                rect: abs,
                payload: HitPayload::Task {
                    scope: *block,
                    checked: *checked,
                    start: Some(start),
                },
                a11y: Some(a11y),
            });
        }
        Item::Label { rect, text } => {
            if !hit_visible {
                return;
            }
            scene.a11y.push(A11yNode {
                role: A11yRole::Label,
                name: text.clone(),
                rect: abs_rect(*rect, top),
                children: Vec::new(),
            });
        }
        Item::A11yImage {
            rect,
            label,
            anchor,
        } => {
            if !hit_visible {
                return;
            }
            let abs = abs_rect(*rect, top);
            scene.a11y.push(A11yNode {
                role: A11yRole::Image,
                name: label.clone(),
                rect: abs,
                children: Vec::new(),
            });
            if let Some(pos) = anchor {
                scene.hits.push(HitRegion {
                    rect: abs,
                    payload: HitPayload::InlineObject { pos: pos.clone() },
                    a11y: None,
                });
            }
        }
        Item::Action {
            kind,
            rect,
            payload,
        } => {
            if !hit_visible {
                return;
            }
            let state = ui.of(block_id);
            let name = localizer.text(action_label_key(*kind, &state));
            let abs = abs_rect(*rect, top);
            let a11y = scene.a11y.len();
            scene.a11y.push(A11yNode {
                role: A11yRole::Button,
                name,
                rect: abs,
                children: Vec::new(),
            });
            scene.hits.push(HitRegion {
                rect: abs,
                payload: HitPayload::Action {
                    kind: *kind,
                    scope: block_id,
                    payload: payload.clone(),
                },
                a11y: Some(a11y),
            });
        }
        Item::ImageLinkAction {
            rect,
            pos,
            name,
            url,
        } => {
            if !hit_visible {
                return;
            }
            let abs = abs_rect(*rect, top);
            let a11y = scene.a11y.len();
            scene.a11y.push(A11yNode {
                role: A11yRole::Button,
                name: localizer.text("richtext-media-link-edit"),
                rect: abs,
                children: Vec::new(),
            });
            scene.hits.push(HitRegion {
                rect: abs,
                payload: HitPayload::ImageLinkEdit {
                    pos: pos.clone(),
                    index: 0,
                    name: name.clone(),
                    url: url.clone(),
                },
                a11y: Some(a11y),
            });
        }
        _ => {}
    }
}
