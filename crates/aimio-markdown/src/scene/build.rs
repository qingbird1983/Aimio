//! L4 场景生成：`LaidDoc + 视口 + UiState + Localizer → Scene`（零 UI/零 cpui）。
//!
//! 块外观统一映射为 `DrawOp`、交互区映射为 `HitRegion`、无障碍映射为 `A11yNode`；
//! 媒体项只以 `AssetId` 引用 `Scene.assets` 中的类型化核心资产，由适配器绘制。
use crate::ports::Localizer;
use crate::scene::{A11yNode, A11yRole, HitPayload, HitRegion, Scene, ScrollAxis};
use crate::semantic::image::MediaRequest;
use crate::typeset::types::{LaidDoc, UiState};
fn merge_media_requests(requests: &mut Vec<MediaRequest>, incoming: &[MediaRequest]) {
    for request in incoming {
        if let Some(existing) = requests
            .iter_mut()
            .find(|pending| pending.source == request.source && pending.origin == request.origin)
        {
            existing.target_px_width = match (existing.target_px_width, request.target_px_width) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (Some(a), None) => Some(a),
                (None, b) => b,
            };
            continue;
        }
        requests.push(request.clone());
    }
}
use super::build_items::{abs_rect, action_label_key};

/// 覆盖层交互区/无障碍节点的视口外余量（与旧阅读覆盖层 240px 预声明口径一致）。
pub const VIEWPORT_OVERSCAN: f32 = 240.0;

/// 生成唯一面向 UI 的场景。
///
/// `viewport` 为内容坐标纵向可视范围 `(top, bottom)`；`ops` 按旧绘制口径裁剪，
/// `hits`/`a11y` 按交互余量（`VIEWPORT_OVERSCAN`）覆盖视口附近块。
pub fn build(
    laid: &LaidDoc,
    viewport: (f32, f32),
    ui: &UiState,
    localizer: &dyn Localizer,
) -> Scene {
    let mut scene = Scene {
        ops: Vec::new(),
        hits: Vec::new(),
        a11y: Vec::new(),
        media_requests: Vec::new(),
        assets: Vec::new(),
    };
    let hit_vp = (
        viewport.0 - VIEWPORT_OVERSCAN,
        viewport.1 + VIEWPORT_OVERSCAN,
    );
    for (index, block) in laid.blocks.iter().enumerate() {
        let Some(&top) = laid.tops.get(index) else {
            continue;
        };
        let block_bottom = top + block.height;
        let hit_visible = block_bottom >= hit_vp.0 && top <= hit_vp.1;
        let paint_visible = block_bottom >= viewport.0 && top <= viewport.1;

        // 本块未就绪/失败媒体需求（可见块转发到场景，由适配器决定加载/下载）。
        if hit_visible {
            merge_media_requests(&mut scene.media_requests, &block.media_requests);
            emit_media_chrome(&mut scene, block, top, ui, localizer);
        }

        // 行内文本叶无障碍节点（旧覆盖层按可见块声明 Label/aria_value）。
        if hit_visible {
            for leaf in &block.leaves {
                if leaf.rect.width <= 0.5 || leaf.rect.height <= 0.5 {
                    continue;
                }
                scene.a11y.push(A11yNode {
                    role: A11yRole::Label,
                    name: leaf.text.clone(),
                    rect: abs_rect(leaf.rect, top),
                    children: Vec::new(),
                });
            }
        }

        super::build_items::emit_items(
            &mut scene,
            &block.items,
            block.id,
            top,
            viewport,
            paint_visible,
            hit_visible,
            ui,
            localizer,
        );
        // 块级悬停胶囊绘制在块背景/文本之上（本轮 ops 末尾），命中在视口附近即登记。
        if hit_visible {
            super::build_chrome::emit_block_chrome(
                &mut scene,
                block,
                top,
                ui,
                localizer,
                paint_visible,
            );
        }

        if hit_visible {
            for region in &block.scrolls {
                scene.hits.push(HitRegion {
                    rect: abs_rect(region.rect, top),
                    payload: HitPayload::ScrollRegion {
                        axis: ScrollAxis::Horizontal,
                        scope: block.id,
                        content_w: region.content_w,
                    },
                    a11y: None,
                });
            }
        }
    }
    scene
}

/// 媒体槽 chrome 命中（瞬时状态）：按钮几何来自排版槽，悬停显隐在此按 `UiState` 决定，
/// 不依赖重新排版；app 覆盖层按同一槽数据绘制。
fn emit_media_chrome(
    scene: &mut Scene,
    block: &crate::typeset::LaidBlock,
    top: f32,
    ui: &UiState,
    localizer: &dyn Localizer,
) {
    if block.media.is_empty() {
        return;
    }
    // 带链接图片/徽标：图片本体整块可命中（编辑页 Ctrl+点击打开、悬停气泡显示地址）。
    for slot in &block.media {
        let Some(link) = &slot.link else {
            continue;
        };
        if slot.rect.width <= 0.5 || slot.rect.height <= 0.5 {
            continue;
        }
        let abs = abs_rect(slot.rect, top);
        let name = if link.name.trim().is_empty() {
            link.url.clone()
        } else {
            link.name.clone()
        };
        let a11y = scene.a11y.len();
        scene.a11y.push(A11yNode {
            role: A11yRole::Link,
            name,
            rect: abs,
            children: Vec::new(),
        });
        scene.hits.push(HitRegion {
            rect: abs,
            payload: HitPayload::ImageLinkOpen {
                pos: link.pos.clone(),
                index: link.index,
                name: link.name.clone(),
                url: link.url.clone(),
            },
            a11y: Some(a11y),
        });
    }
    let state = ui.of(block.id);
    for (index, slot) in block.media.iter().enumerate() {
        let hovered = ui.media_hover == Some((block.id, index as u32));
        let open = slot.source.is_some() && state.source_open_media(index, block.block_source);
        let reveal = if open { state.source_reveal } else { 0 };
        if !hovered && reveal == 0 {
            continue;
        }
        // 源码卡动画中间进度只画不生成按钮命中。
        if reveal > 0 && reveal < 1000 {
            continue;
        }
        for button in &slot.buttons {
            let abs = abs_rect(button.rect, top);
            let a11y = scene.a11y.len();
            match button.kind {
                crate::scene::ActionKind::MediaLinkEdit => {
                    let Some(link) = &slot.link else {
                        continue;
                    };
                    scene.a11y.push(A11yNode {
                        role: A11yRole::Button,
                        name: localizer.text("richtext-media-link-edit"),
                        rect: abs,
                        children: Vec::new(),
                    });
                    scene.hits.push(HitRegion {
                        rect: abs,
                        payload: HitPayload::ImageLinkEdit {
                            pos: link.pos.clone(),
                            index: link.index,
                            name: link.name.clone(),
                            url: link.url.clone(),
                        },
                        a11y: Some(a11y),
                    });
                }
                kind => {
                    let name = match kind {
                        crate::scene::ActionKind::MediaSourceToggle => localizer.text(if open {
                            "richtext-media-source-close"
                        } else {
                            "richtext-media-source-open"
                        }),
                        _ => localizer.text(action_label_key(kind, &state)),
                    };
                    scene.a11y.push(A11yNode {
                        role: A11yRole::Button,
                        name,
                        rect: abs,
                        children: Vec::new(),
                    });
                    let payload = matches!(
                        kind,
                        crate::scene::ActionKind::MediaZoom
                            | crate::scene::ActionKind::MediaSourceToggle
                    )
                    .then(|| index.to_string())
                    .unwrap_or_default();
                    scene.hits.push(HitRegion {
                        rect: abs,
                        payload: HitPayload::Action {
                            kind,
                            scope: block.id,
                            payload,
                        },
                        a11y: Some(a11y),
                    });
                }
            }
        }
    }
}
