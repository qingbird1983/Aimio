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
use super::build_items::abs_rect;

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
