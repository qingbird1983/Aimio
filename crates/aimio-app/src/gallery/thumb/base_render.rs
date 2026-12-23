//! 缩略图基座渲染（Phase-12 W3/M2c）：同一 `LayoutCache` + 核心 `Scene` + `PaintBackend`，
//! 首屏裁切 + 静态图片元素（`PaintConfig::still`）+ `Scene.a11y` 无障碍节点。

use std::cell::RefCell;

use aimio_markdown::document::RichDoc;
use aimio_markdown::ports::PaintBackend;
use aimio_markdown::scene::{A11yNode, A11yRole, Rect as CoreRect};
use cpui::Ui;

use super::scale::ThumbScale;
use crate::md_base::{self, LayoutCache, UiState};

/// 与旧缩略渲染同口径的首屏行数预算（审计 16·8）。
pub(super) const MAX_CODE_LINES: usize = 24;
pub(super) const MAX_TABLE_ROWS: usize = 12;

pub(crate) fn render_base(
    ui: &mut Ui<'_>,
    cache: &RefCell<LayoutCache>,
    rich: &RichDoc,
    scale: &ThumbScale,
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
    let shadow = crate::preview::document_theme::to_cpui(
        aimio_markdown::render::colors::colors(scale.style.colors.is_dark).image_shadow,
    );
    {
        let mut painter = md_base::CpuiPaint::new(
            ui,
            fonts,
            md_base::PaintConfig {
                width: scale.content_w,
                height,
                offset: (scale.margin, scale.top),
                z: scale.style.typo.body.size / 16.0,
                shadow,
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
