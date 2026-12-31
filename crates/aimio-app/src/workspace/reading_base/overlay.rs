//! 阅读页基座覆盖层（Phase-12 M2c）：消费核心 `Scene`（`hits`/`a11y`）与 `query`。
//!
//! 选区高亮 / 滚动代理 / 无障碍节点 / 链接·任务·胶囊·图片点击 / 选择交互 / 预览右键菜单；
//! 块外观绘制与图片/GIF/SVG 元素全部由 `md_base::CpuiPaint`（`PaintBackend`）完成。

use std::path::Path;

use aimio_markdown::document::{BlockId, RichDoc, SourceSelection};
use aimio_markdown::query;
use aimio_markdown::scene::{
    A11yNode, A11yRole, ActionKind, HitPayload, Point, Rect as CoreRect, Scene,
};
use aimio_markdown::semantic::ImageGalleryItem;
use cpui::accesskit::Role;
use cpui::{CursorIcon, Key, Rect, Ui};

use crate::md_base::{self, CpuiText, LaidDoc};
use crate::preview::lightbox::{Lightbox, open_scene_image};
use crate::ui::menu_system::MenuSystem;

use super::context_menu;
use super::{COPY_FEEDBACK, LinkClick, PreviewAction, ReadingBase, click_link};

/// 覆盖层本帧输出（链接动作与需 App 执行的预览动作）。
pub(super) struct LayersOutput {
    pub(super) link: Option<LinkClick>,
    pub(super) action: Option<PreviewAction>,
}

fn cpui_rect(rect: &CoreRect) -> Rect {
    Rect::new(rect.x, rect.y, rect.width, rect.height)
}

fn declare_a11y(ui: &mut Ui<'_>, node: &A11yNode, page_top: f32) {
    let rect = node.rect;
    let w = rect.width.max(1.0);
    let h = rect.height.max(1.0);
    let role = md_base::a11y_role(node.role);
    let label = node.name.as_str();
    ui.column()
        .absolute()
        .left(rect.x)
        .top(page_top + rect.y)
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

/// 叠加层与输入处理：返回本帧触发的链接/预览动作。
#[allow(clippy::too_many_arguments)]
pub(super) fn layers(
    ui: &mut Ui<'_>,
    scene: &Scene,
    rich: &RichDoc,
    laid: &LaidDoc,
    fonts: &cpui::FontSystem,
    state: &mut ReadingBase,
    viewport: (f32, f32),
    page_top: f32,
    width: f32,
    total_h: f32,
    canvas_rect: Rect,
    canvas_response: &cpui::Response,
    scroll_view: (f32, f32),
    lightbox: &mut Lightbox,
    menu: &mut MenuSystem,
    base: &Path,
    selection: &mut SourceSelection,
    display: &mut aimio_markdown::typeset::SourceDisplay,
) -> LayersOutput {
    let engine = CpuiText(fonts);

    // 选区高亮（内容坐标；半透明覆盖）：读取唯一规范选区（源字节），经 SourceMap 换回阅读坐标。
    if !selection.is_empty()
        && let (Some(anchor), Some(caret)) = (
            query::source_to_reading_pos(rich, laid, selection.anchor),
            query::source_to_reading_pos(rich, laid, selection.caret),
        )
    {
        // 视口过滤下推到查询层（审计 27·4）：视口外行不再逐行测量
        let rects = query::text_selection_rects(laid, &engine, anchor, caret, Some(viewport));
        let color = ui.theme().selection;
        let highlight: Vec<Rect> = rects
            .into_iter()
            .filter(|r| r.y + r.height >= viewport.0 && r.y <= viewport.1)
            .map(|r| cpui_rect(&r))
            .collect();
        if !highlight.is_empty() {
            ui.column()
                .absolute()
                .left(0.0)
                .top(page_top)
                .w(width)
                .h(total_h)
                .children(|ui| {
                    ui.canvas(width, total_h)
                        .pointer_events_none()
                        .paint(move |p| {
                            for rect in &highlight {
                                p.rect(*rect, color);
                            }
                        });
                });
        }
    }

    // 横向滚动代理（宽表 / 不折行代码）：手势与滚动条走 cpui scroll，偏移驱动基座重排裁剪。
    let reset_scroll = state.scroll_reset;
    for hit in &scene.hits {
        if let HitPayload::ScrollRegion {
            scope, content_w, ..
        } = &hit.payload
        {
            let r = hit.rect;
            let (_, response) = ui
                .scroll()
                .flex_row()
                .absolute()
                .left(r.x)
                .top(page_top + r.y)
                .w(r.width.max(1.0))
                .h(r.height.max(1.0))
                .children_with_response(|ui| {
                    ui.column()
                        .w(content_w.max(r.width + 1.0))
                        .h(r.height.max(1.0))
                        .children(|_| {});
                });
            if reset_scroll {
                ui.set_scroll_offset(&response, 0.0);
            }
            let offset = if reset_scroll {
                0.0
            } else {
                ui.scroll_metrics(&response).map_or(0.0, |m| m.offset)
            };
            let next = offset.round() as i32;
            if state.scroll_x.get(scope).copied().unwrap_or(0) != next {
                state.scroll_x.insert(*scope, next);
                ui.request_repaint();
            }
        }
    }
    if reset_scroll {
        state.scroll_reset = false;
    }

    // 非交互无障碍节点（叶文本 Label / 公式·图表·图片 Image 等）。
    for (index, node) in scene.a11y.iter().enumerate() {
        if scene.hits.iter().any(|hit| hit.a11y == Some(index)) {
            continue;
        }
        declare_a11y(ui, node, page_top);
    }

    // 交互命中区：链接 / 任务 / 块级操作胶囊 / 图片 lightbox。
    let mut link_action = handle_scene_hits(
        ui, scene, rich, base, laid, state, lightbox, page_top, display,
    );

    // 预览右键菜单（空白 / 选区 / 图片）：打开期间屏蔽正文选择输入。
    let (menu_link, action, menu_active) = context_menu::handle(
        ui,
        canvas_response,
        laid,
        scene,
        rich,
        base,
        state,
        lightbox,
        menu,
        &engine,
        viewport,
        selection,
    );
    if link_action.is_none() {
        link_action = menu_link;
    }

    // 选择/复制（只读选择；拖选可跨块，双击选词，三击/Ctrl+A 选全文，Ctrl+C 复制）。
    if !lightbox.is_open() && !menu_active {
        handle_selection_and_clipboard(
            ui,
            laid,
            rich,
            &engine,
            scene,
            state,
            canvas_rect,
            canvas_response,
            scroll_view,
            selection,
        );
    }

    LayersOutput {
        link: link_action,
        action,
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_scene_hits(
    ui: &mut Ui<'_>,
    scene: &Scene,
    rich: &RichDoc,
    base: &Path,
    laid: &LaidDoc,
    state: &mut ReadingBase,
    lightbox: &mut Lightbox,
    page_top: f32,
    display: &mut aimio_markdown::typeset::SourceDisplay,
) -> Option<LinkClick> {
    let mut link_action: Option<LinkClick> = None;
    let now = ui.elapsed();
    let previous_hover = std::mem::take(&mut state.action_hover);
    // 两轮声明：先链接/任务/图片本体，后覆盖层按钮（按钮压在图片/媒体上，须在同一层最后声明）。
    for phase in 0..=1u8 {
        for hit in &scene.hits {
            let is_action = matches!(hit.payload, HitPayload::Action { .. });
            if (phase == 1) != is_action {
                continue;
            }
            let rect = hit.rect;
            if matches!(hit.payload, HitPayload::ScrollRegion { .. }) {
                continue;
            }
            let a11y = hit.a11y.and_then(|index| scene.a11y.get(index));
            let name = a11y.map(|node| node.name.as_str()).unwrap_or_default();
            let role = a11y
                .map(|node| md_base::a11y_role(node.role))
                .unwrap_or(Role::Button);
            match &hit.payload {
                HitPayload::Link { url, underline, .. } => {
                    let underline = *underline;
                    let mut activated = false;
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(page_top + rect.y)
                        .children(|ui| {
                            let w = rect.width.max(1.0);
                            let hot = ui
                                .canvas(w, rect.height.max(1.0))
                                .keys(&[Key::Enter, Key::Space])
                                .aria_role(role)
                                .aria_label(name)
                                .paint(move |p| {
                                    let response = p.response();
                                    if (response.hovered() || response.focused())
                                        && let Some(line) = underline
                                    {
                                        p.rect(
                                            Rect::new(0.0, line.offset_y, w, line.thickness),
                                            crate::preview::document_theme::to_cpui(line.color),
                                        );
                                    }
                                });
                            if hot.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if hot.clicked()
                                || ui.key_pressed_on(&hot, Key::Enter)
                                || ui.key_pressed_on(&hot, Key::Space)
                            {
                                activated = true;
                            }
                        });
                    if activated {
                        click_link(url, &mut link_action);
                    }
                }
                HitPayload::Task {
                    start: Some(start), ..
                } => {
                    let mut toggled = false;
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(page_top + rect.y)
                        .children(|ui| {
                            let hit = ui
                                .canvas(rect.width.max(1.0), rect.height.max(1.0))
                                .keys(&[Key::Enter, Key::Space])
                                .aria_role(role)
                                .aria_label(name)
                                .paint(|_| {});
                            if hit.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if hit.clicked()
                                || ui.key_pressed_on(&hit, Key::Enter)
                                || ui.key_pressed_on(&hit, Key::Space)
                            {
                                toggled = true;
                            }
                        });
                    if toggled && link_action.is_none() {
                        link_action = Some(LinkClick::Task { start: *start });
                    }
                }
                HitPayload::Action {
                    kind,
                    scope,
                    payload,
                } => {
                    let mut clicked = false;
                    // 预览媒体按钮只在悬停时渲染命中（scene 侧已按 ui_state.media_hover 过滤）。
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(page_top + rect.y)
                        .children(|ui| {
                            let button = ui
                                .canvas(rect.width.max(1.0), rect.height.max(1.0))
                                .keys(&[Key::Enter, Key::Space])
                                .aria_role(role)
                                .aria_label(name)
                                .paint(|_| {});
                            if button.hovered() {
                                state.action_hover = Some((*scope, *kind));
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if button.clicked()
                                || ui.key_pressed_on(&button, Key::Enter)
                                || ui.key_pressed_on(&button, Key::Space)
                            {
                                clicked = true;
                            }
                        });
                    if clicked {
                        match kind {
                            ActionKind::CodeWrap => {
                                if !state.unwrapped.remove(scope) {
                                    state.unwrapped.insert(*scope);
                                }
                            }
                            ActionKind::CodeFold => {
                                if !state.code_collapsed.remove(scope) {
                                    state.code_collapsed.insert(*scope);
                                }
                            }
                            ActionKind::CodeCopy | ActionKind::TableCopy => {
                                ui.copy_text(payload.clone());
                                state.copied.insert(*scope, now + COPY_FEEDBACK);
                                ui.request_repaint_after(COPY_FEEDBACK);
                            }
                            ActionKind::CodeZoom => {
                                let index = payload.parse::<u32>().unwrap_or(0);
                                crate::preview::lightbox::open_media_zoom_gallery(
                                    laid,
                                    lightbox,
                                    scene,
                                    *scope,
                                    index,
                                    rich,
                                    base,
                                    ui.theme().is_dark(),
                                );
                            }
                            ActionKind::MediaZoom => {
                                let index = payload.parse::<u32>().unwrap_or(0);
                                crate::preview::lightbox::open_media_zoom_gallery(
                                    laid,
                                    lightbox,
                                    scene,
                                    *scope,
                                    index,
                                    rich,
                                    base,
                                    ui.theme().is_dark(),
                                );
                            }
                            ActionKind::CodeLanguage | ActionKind::CalloutEdit => {}
                            ActionKind::FrontmatterToggle => {
                                if display.expanded == Some(*scope) {
                                    display.collapse();
                                    state.frontmatter_open.remove(scope);
                                } else {
                                    display.expand(*scope);
                                    state.frontmatter_open.clear();
                                    state.frontmatter_open.insert(*scope);
                                }
                            }
                            ActionKind::CalloutFold => {
                                if !state.callout_toggled.remove(scope) {
                                    state.callout_toggled.insert(*scope);
                                }
                            }
                            ActionKind::MediaSourceToggle | ActionKind::MediaSourceClose => {
                                state.source_display_action(display, *scope, *kind, payload);
                            }
                            ActionKind::MediaSourceCopy => {
                                ui.copy_text(payload.clone());
                                state.copied.insert(*scope, now + COPY_FEEDBACK);
                                ui.request_repaint_after(COPY_FEEDBACK);
                            }
                        }
                        ui.request_repaint();
                    }
                }
                HitPayload::ImageLightbox {
                    asset,
                    url,
                    raw_alt,
                    title,
                    link,
                    source,
                    ..
                } => {
                    let mut clicked = false;
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(page_top + rect.y)
                        .children(|ui| {
                            let image = ui
                                .canvas(rect.width.max(1.0), rect.height.max(1.0))
                                .focusable()
                                .keys(&[Key::Enter, Key::Space])
                                .aria_role(role)
                                .aria_label(name)
                                .paint(|_| {});
                            if image.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            let keyboard = image.focused()
                                && (ui.key_pressed_on(&image, Key::Enter)
                                    || ui.key_pressed_on(&image, Key::Space));
                            let single = image.clicked();
                            let double = single && image.clicks() >= 2;
                            let has_link =
                                link.as_deref().is_some_and(|link| !link.trim().is_empty());
                            // 链接图单击/双击开链接；普通图仅双击放大（单击不动作，放大走悬停按钮/右键）。
                            if keyboard || if has_link { single } else { double } {
                                clicked = true;
                            }
                        });
                    if clicked {
                        // 链接图：单击/双击都开链接（放大走悬停按钮/右键菜单）；否则打开查看器。
                        if let Some(link) = link.as_deref().filter(|link| !link.trim().is_empty()) {
                            click_link(link, &mut link_action);
                        } else {
                            let meta = ImageGalleryItem {
                                url: url.clone(),
                                alt: raw_alt.clone(),
                                title: title.clone(),
                                link: link.clone(),
                                source: source.clone(),
                            };
                            open_scene_image(
                                lightbox,
                                scene,
                                *asset,
                                meta,
                                Some((rich, base, ui.theme().is_dark())),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
    }
    if state.action_hover != previous_hover {
        ui.request_repaint();
    }
    link_action
}

#[allow(clippy::too_many_arguments)]
fn handle_selection_and_clipboard(
    ui: &mut Ui<'_>,
    laid: &LaidDoc,
    rich: &RichDoc,
    engine: &CpuiText<'_>,
    scene: &Scene,
    state: &mut ReadingBase,
    canvas_rect: Rect,
    canvas_response: &cpui::Response,
    scroll_view: (f32, f32),
    selection: &mut SourceSelection,
) {
    let (pressed, down, released, copy_key, select_all) = {
        let input = ui.input();
        (
            input.pressed,
            input.down,
            input.released,
            input.keys.contains(&Key::Copy),
            input.keys.contains(&Key::SelectAll),
        )
    };
    let pointer = ui.pointer();
    let inside = pointer.is_some_and(|(px, py)| {
        px >= canvas_rect.x
            && px <= canvas_rect.x + canvas_rect.w
            && py >= scroll_view.0
            && py <= scroll_view.0 + scroll_view.1
    });
    let local = pointer.map(|(px, py)| (px - canvas_rect.x, py - canvas_rect.y));
    let reading_hit = |local: (f32, f32)| -> Option<(BlockId, usize)> {
        let hit = query::hit_test(laid, engine, Point::new(local.0, local.1))?;
        let id = laid.blocks.get(hit.block)?.id;
        let offset = hit.text_offset.unwrap_or(0);
        Some((id, offset))
    };
    let hit_source = |local: (f32, f32)| -> Option<usize> {
        let at = reading_hit(local)?;
        query::reading_pos_to_source(rich, laid, at)
    };
    let on_control = local.is_some_and(|(x, y)| {
        let point = Point::new(x, y);
        scene
            .hits
            .iter()
            .any(|hit| query::hit_is_control(hit) && hit.rect.contains(point))
    });

    if pressed
        && inside
        && !on_control
        && let Some(local) = local
        && let Some(byte) = hit_source(local)
    {
        *selection = SourceSelection::caret(byte);
        state.dragging = true;
        ui.clear_focus();
        ui.request_repaint();
    }
    if down
        && state.dragging
        && let Some(local) = local
        && let Some(byte) = hit_source(local)
        && selection.caret != byte
    {
        selection.caret = byte;
        ui.request_repaint();
    }
    if released {
        state.dragging = false;
    }
    if canvas_response.clicked()
        && inside
        && !on_control
        && let Some(local) = local
        && let Some(at) = reading_hit(local)
    {
        let count = canvas_response.clicks();
        let range = if count >= 3 {
            query::leaf_range_hit(laid, at)
        } else if count == 2 {
            query::word_range_hit(laid, at)
        } else {
            None
        };
        if let Some((id, start, end)) = range
            && let (Some(a), Some(b)) = (
                query::reading_pos_to_source(rich, laid, (id, start)),
                query::reading_pos_to_source(rich, laid, (id, end)),
            )
        {
            *selection = SourceSelection::new(a, b);
            state.dragging = false;
            ui.request_repaint();
        }
    }
    // Ctrl+A：全文全选（整篇模型范围，含离屏估算占位块，Q-245 / 审计 45·3）。
    if select_all
        && let Some((anchor, caret)) = query::document_range_hit(laid, rich)
        && let (Some(a), Some(b)) = (
            query::reading_pos_to_source(rich, laid, anchor),
            query::reading_pos_to_source(rich, laid, caret),
        )
    {
        *selection = SourceSelection::new(a, b);
        state.dragging = false;
        ui.request_repaint();
    }
    if copy_key
        && !selection.is_empty()
        && let (Some(anchor), Some(caret)) = (
            query::source_to_reading_pos(rich, laid, selection.anchor),
            query::source_to_reading_pos(rich, laid, selection.caret),
        )
    {
        let text = query::selection_text(laid, rich, anchor, caret);
        if !text.is_empty() {
            ui.copy_text(text);
        }
    }
}
