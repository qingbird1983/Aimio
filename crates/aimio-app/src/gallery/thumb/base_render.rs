//! 文档缩略绘制核心（Q-244 缩略图部门）：在离屏 UI 上走正文同管线
//! （`LayoutCache` + 核心 `Scene` + `PaintBackend`）把文档画进固定 256×288 位图。
//!
//! 只在离屏栅格化时调用一次（`raster.rs`）；卡片渲染只贴产出的位图。

use std::cell::RefCell;

use aimio_markdown::document::RichDoc;
use aimio_markdown::ports::PaintBackend;
use aimio_markdown::scene::{A11yNode, A11yRole, Rect as CoreRect};
use cpui::Ui;

use super::scale::ThumbScale;
use crate::md_base::remote::{RemoteImages, RemoteState};
use crate::md_base::{self, LayoutCache, UiState};

/// 与旧缩略渲染同口径的首屏行数预算（审计 16·8）。
pub(super) const MAX_CODE_LINES: usize = 24;
pub(super) const MAX_TABLE_ROWS: usize = 12;

/// 把 `rich` 按缩略排版画进 `ui`（离屏 target）；返回
/// `(远程图片仍未决, 退避等待剩余时长, 缩略内无障碍节点)`
/// （a11y 节点 rect 已换算到离屏位图坐标，供卡片贴图时保留读屏语义）。
pub(super) fn render_document(
    ui: &mut Ui<'_>,
    cache: &RefCell<LayoutCache>,
    rich: &RichDoc,
    scale: &ThumbScale,
    remote: Option<&mut RemoteImages>,
) -> (bool, Option<std::time::Duration>, Vec<A11yNode>) {
    if rich.blocks.is_empty() {
        return (false, None, Vec::new());
    }
    let fonts = ui.font_system().clone();
    let ui_state = UiState::default();
    let options = md_base::DisplayOptions {
        max_code_lines: Some(MAX_CODE_LINES),
        max_table_rows: Some(MAX_TABLE_ROWS),
        ..Default::default()
    };
    let limit = scale.view_h * 1.35 + 8.0;
    let viewport = (0.0, limit);
    let laid = {
        let mut cache = cache.borrow_mut();
        cache.set_scale_factor(ui.scale_factor());
        cache.layout_windowed_with_ui(
            rich,
            &scale.style,
            &fonts,
            scale.content_w,
            options,
            aimio_markdown::typeset::SourceDisplay::empty(),
            aimio_markdown::typeset::MarkerTransient::empty(),
            viewport,
            &ui_state,
        )
    };
    // 远程图片（徽标等）：缩略排版只登记缩略视口内块的需求；与阅读页共用远程会话/磁盘缓存。
    let mut remote_pending = false;
    let mut backoff: Option<std::time::Duration> = None;
    if let Some(remote_images) = remote {
        let wanted = cache.borrow().remote_wanted();
        for (url, px) in wanted {
            match crate::md_base::remote::poll(ui, &url, px, false, remote_images) {
                RemoteState::Ready(content) => {
                    if cache
                        .borrow_mut()
                        .set_remote_image(url.clone(), std::rc::Rc::new(content))
                    {
                        // 就绪内容注入缓存但当前布局已定：保留 pending 让下一轮重栅格化，
                        // 否则会在两帧窗口内以 retry=None 烘焙占位（审计 45·12）。
                        remote_pending = true;
                    }
                }
                RemoteState::Failed => {}
                RemoteState::Pending => {
                    remote_pending = true;
                    if let Some(remaining) = remote_images.retry_wait_remaining(&url) {
                        backoff =
                            Some(backoff.map_or(remaining, |current: std::time::Duration| {
                                current.max(remaining)
                            }));
                    }
                }
            }
        }
    }
    let scene = md_base::scene(&laid, viewport, &ui_state);
    let nodes = &scene.a11y;
    let a11y: Vec<A11yNode> = nodes
        .iter()
        .filter(|node| matches!(node.role, A11yRole::Label | A11yRole::Image))
        .filter(|node| node.rect.y <= viewport.1 && node.rect.y + node.rect.height >= viewport.0)
        .map(|node| {
            let mut node = node.clone();
            node.rect.x += scale.margin;
            node.rect.y += scale.top;
            node
        })
        .collect();
    ui.column()
        .w_fill()
        .pt(scale.top)
        .px(scale.margin)
        .children(|ui| {
            paint_static(ui, &laid, &scene, &fonts, scale, viewport);
        });
    (remote_pending, backoff, a11y)
}

fn paint_static(
    ui: &mut Ui<'_>,
    laid: &md_base::LaidDoc,
    scene: &aimio_markdown::scene::Scene,
    fonts: &cpui::FontSystem,
    scale: &ThumbScale,
    viewport: (f32, f32),
) {
    let height = (laid.total_height.min(viewport.1 + 400.0)).max(1.0);
    let mut painter = md_base::CpuiPaint::new(
        ui,
        fonts,
        md_base::PaintConfig {
            width: scale.content_w,
            height,
            offset: (scale.margin, scale.top),
            still: true,
            passive: true,
            gifs: None,
            media_chrome: None,
        },
    );
    PaintBackend::paint(
        &mut painter,
        scene,
        CoreRect::new(
            0.0,
            viewport.0,
            scale.content_w,
            (viewport.1 - viewport.0).max(1.0),
        ),
    );
}
