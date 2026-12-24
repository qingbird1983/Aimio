//! 缩略图基座渲染（Phase-12 W3/M2c）：同一 `LayoutCache` + 核心 `Scene` + `PaintBackend`，
//! 首屏裁切 + 静态图片元素（`PaintConfig::still`）+ `Scene.a11y` 无障碍节点。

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

pub(crate) fn render_base(
    ui: &mut Ui<'_>,
    cache: &RefCell<LayoutCache>,
    rich: &RichDoc,
    scale: &ThumbScale,
    remote: Option<&mut RemoteImages>,
) {
    if rich.blocks.is_empty() {
        return;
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
            viewport,
            &ui_state,
        )
    };
    // 远程图片（徽标等）：缩略排版只登记缩略视口内块的需求；与阅读页共用远程会话/磁盘缓存，
    // 后台读缓存或下载后按缩略显示宽度解码，注入本缩略文档缓存并由下一帧重排显示。
    if let Some(remote_images) = remote {
        let wanted = cache.borrow().remote_wanted();
        for (url, px) in wanted {
            match crate::md_base::remote::poll(ui, &url, px, false, remote_images) {
                RemoteState::Ready(content) => {
                    if cache
                        .borrow_mut()
                        .set_remote_image(url, std::rc::Rc::new(content))
                    {
                        ui.request_repaint();
                    }
                }
                RemoteState::Failed | RemoteState::Pending => {}
            }
        }
    }
    let scene = md_base::scene(&laid, viewport, &ui_state);
    ui.column()
        .w_fill()
        .pt(scale.top)
        .px(scale.margin)
        .children(|ui| {
            paint_static(ui, &laid, &scene, &fonts, scale, viewport);
        });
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
    {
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
    for node in &scene.a11y {
        if !matches!(node.role, A11yRole::Label | A11yRole::Image) {
            continue;
        }
        if node.rect.y > viewport.1 || node.rect.y + node.rect.height < viewport.0 {
            continue;
        }
        declare_a11y(ui, node, scale.margin, scale.top);
    }
}

fn declare_a11y(ui: &mut Ui<'_>, node: &A11yNode, margin: f32, top: f32) {
    let rect = node.rect;
    let w = rect.width.max(1.0);
    let h = rect.height.max(1.0);
    let role = md_base::a11y_role(node.role);
    let label = node.name.as_str();
    ui.column()
        .absolute()
        .left(margin + rect.x)
        .top(top + rect.y)
        .children(|ui| {
            let canvas = ui.canvas(w, h).pointer_events_none().aria_role(role);
            match node.role {
                A11yRole::Label => {
                    canvas.aria_value(label).paint(|_| {});
                }
                _ => {
                    canvas.aria_label(label).paint(|_| {});
                }
            }
        });
}
