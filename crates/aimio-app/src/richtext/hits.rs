//! 编辑页命中消费（自 `blocks.rs` 拆出守单文件上限）：块级操作按钮、媒体胶囊与横向
//! 滚动代理；链接文字 / 带链接图片本体的点击命中由 `input.rs` 的主画布消费（保证右键
//! 菜单与文本选区不受遮挡），本模块提供统一命中查询。

use aimio_markdown::document::{BlockId, DocPos};
use aimio_markdown::scene::{ActionKind, HitPayload, Point, Scene};
use aimio_markdown::typeset::LinkEditTarget;
use cpui::accesskit::Role;
use cpui::{CursorIcon, Key, Place, Style, Ui};

use crate::app::App;

use super::blocks::apply_action;
use super::media_link;

/// 编辑页链接命中：带链接图片/徽标本体或文字链接。
pub(crate) enum HitLink {
    Image {
        pos: DocPos,
        index: u32,
        name: String,
        url: String,
        rect: cpui::Rect,
    },
    Text {
        target: LinkEditTarget,
        rect: cpui::Rect,
    },
}

fn window_rect(origin: (f32, f32), rect: aimio_markdown::scene::Rect) -> cpui::Rect {
    cpui::Rect::new(
        origin.0 + rect.x,
        origin.1 + rect.y,
        rect.width.max(1.0),
        rect.height.max(1.0),
    )
}

/// 主画布点击/悬停查询：块级操作钮 / 媒体放大·源码钮优先（由 overlay 处理）；
/// 带链接图片本体与文字链接（含胶囊 Link 钮覆盖区，结果同为打开同一链接浮层）。
pub(crate) fn hit_link_target(scene: &Scene, origin: (f32, f32), local: Point) -> Option<HitLink> {
    if scene
        .hits
        .iter()
        .any(|hit| matches!(&hit.payload, HitPayload::Action { .. }) && hit.rect.contains(local))
    {
        return None;
    }
    scene.hits.iter().find_map(|hit| {
        if !hit.rect.contains(local) {
            return None;
        }
        match &hit.payload {
            HitPayload::ImageLinkOpen {
                pos,
                index,
                name,
                url,
            } => Some(HitLink::Image {
                pos: pos.clone(),
                index: *index,
                name: name.clone(),
                url: url.clone(),
                rect: window_rect(origin, hit.rect),
            }),
            HitPayload::Link {
                edit: Some(target), ..
            } => Some(HitLink::Text {
                target: target.clone(),
                rect: window_rect(origin, hit.rect),
            }),
            _ => None,
        }
    })
}

/// 指针悬停是否在可弹链接浮层的目标上（文字链接或带链接图片本体）。
pub(crate) fn link_cursor(scene: &Scene, origin: (f32, f32), local: Point) -> bool {
    hit_link_target(scene, origin, local).is_some()
}

/// 编辑页统一链接标准：点击文字链接 / 带链接图片本体弹浮层面板；返回是否消费点击。
pub(crate) fn handle_link_click(
    app: &mut App,
    scene: &Scene,
    origin: (f32, f32),
    local: Point,
) -> bool {
    let Some(link) = hit_link_target(scene, origin, local) else {
        return false;
    };
    match link {
        HitLink::Image {
            pos,
            index,
            name,
            url,
            rect,
        } => media_link::open(app, pos, index, name, url, rect),
        HitLink::Text { target, rect } => match target {
            LinkEditTarget::Text(pos) => {
                if let Some(editor) = app.rich_editor.editor.as_mut() {
                    editor.select_caret(pos.clone());
                }
                media_link::open_text(app, pos, rect);
            }
            LinkEditTarget::InlineHtml(pos) => media_link::open_inline_html(app, pos, rect),
            LinkEditTarget::HtmlText { block, ordinal } => {
                media_link::open_html_text(app, block, ordinal, rect);
            }
        },
    }
    true
}

pub(crate) fn render_hits(
    app: &mut App,
    ui: &mut Ui<'_>,
    canvas: &cpui::Response,
    scene: &Scene,
    scroll_rect: cpui::Rect,
) {
    let now = ui.elapsed();
    let canvas_rect = canvas.rect();
    let previous_hover = app.rich_editor.action_hover;
    let mut next_hover: Option<(BlockId, ActionKind)> = None;
    let mut pending: Option<(ActionKind, BlockId, String)> = None;
    let mut pending_link: Option<(DocPos, u32, String, String, cpui::Rect)> = None;
    let mut scroll_updates: Vec<(BlockId, i32)> = Vec::new();

    for hit in &scene.hits {
        let rect = hit.rect;
        match &hit.payload {
            HitPayload::Action {
                kind,
                scope,
                payload,
            } => {
                let x = canvas_rect.x + rect.x;
                let y = canvas_rect.y + rect.y;
                let w = rect.width.max(1.0);
                let h = rect.height.max(1.0);
                // 只渲染完全落在编辑滚动视口内的操作按钮（避免浮在顶栏/侧栏上）。
                if x < scroll_rect.x
                    || y < scroll_rect.y
                    || x + w > scroll_rect.right() + 0.5
                    || y + h > scroll_rect.bottom() + 0.5
                {
                    continue;
                }
                let name = hit
                    .a11y
                    .and_then(|index| scene.a11y.get(index))
                    .map(|node| node.name.clone())
                    .unwrap_or_default();
                let mut clicked = false;
                let mut hovered = false;
                ui.overlay(Place::At(x, y))
                    .style(Style::row().w(w).h(h))
                    .children(|ui| {
                        let aria = name.clone();
                        let resp = ui
                            .canvas(w, h)
                            .focusable()
                            .keys(&[Key::Enter, Key::Space])
                            .aria_role(Role::Button)
                            .aria_label(aria)
                            .paint(|_| {});
                        if resp.hovered() {
                            hovered = true;
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if crate::ui::components::activated(ui, &resp) {
                            clicked = true;
                        }
                        ui.tooltip(&resp, name.as_str());
                    });
                if hovered {
                    next_hover = Some((*scope, *kind));
                }
                if clicked {
                    pending = Some((*kind, *scope, payload.clone()));
                }
            }
            HitPayload::ImageLinkEdit {
                pos,
                index,
                name,
                url,
            } => {
                let x = canvas_rect.x + rect.x;
                let y = canvas_rect.y + rect.y;
                let w = rect.width.max(1.0);
                let h = rect.height.max(1.0);
                if x < scroll_rect.x
                    || y < scroll_rect.y
                    || x + w > scroll_rect.right() + 0.5
                    || y + h > scroll_rect.bottom() + 0.5
                {
                    continue;
                }
                let label = hit
                    .a11y
                    .and_then(|index| scene.a11y.get(index))
                    .map(|node| node.name.clone())
                    .unwrap_or_default();
                let mut clicked = false;
                let mut hovered = false;
                ui.overlay(Place::At(x, y))
                    .style(Style::row().w(w).h(h))
                    .children(|ui| {
                        let aria = label.clone();
                        let resp = ui
                            .canvas(w, h)
                            .focusable()
                            .keys(&[Key::Enter, Key::Space])
                            .aria_role(Role::Button)
                            .aria_label(aria)
                            .paint(|_| {});
                        if resp.hovered() {
                            hovered = true;
                            ui.set_cursor(CursorIcon::Pointer);
                        }
                        if crate::ui::components::activated(ui, &resp) {
                            clicked = true;
                        }
                        ui.tooltip(&resp, label.as_str());
                    });
                if hovered {
                    next_hover = Some((pos.block, ActionKind::MediaLinkEdit));
                }
                if clicked {
                    pending_link = Some((
                        pos.clone(),
                        *index,
                        name.clone(),
                        url.clone(),
                        cpui::Rect::new(x, y, w, h),
                    ));
                }
            }
            HitPayload::ScrollRegion {
                scope, content_w, ..
            } => {
                // 宽表/不折行代码横滚：横向滚轮或 Shift+纵向滚轮。
                let x = canvas_rect.x + rect.x;
                let y = canvas_rect.y + rect.y;
                let inside = ui.pointer().is_some_and(|(px, py)| {
                    px >= x
                        && px <= x + rect.width
                        && py >= y
                        && py <= y + rect.height
                        && py >= scroll_rect.y
                        && py <= scroll_rect.bottom()
                });
                if !inside {
                    continue;
                }
                let delta = {
                    let input = ui.input();
                    if input.scroll_x != 0.0 {
                        input.scroll_x
                    } else if input.shift {
                        input.scroll
                    } else {
                        0.0
                    }
                };
                if delta == 0.0 {
                    continue;
                }
                let current = app.rich_editor.scroll_x.get(scope).copied().unwrap_or(0);
                let max = (content_w - rect.width).max(0.0);
                let next = (current as f32 + delta).clamp(0.0, max).round() as i32;
                if next != current {
                    scroll_updates.push((*scope, next));
                }
            }
            _ => {}
        }
    }
    for (scope, next) in scroll_updates {
        app.rich_editor.scroll_x.insert(scope, next);
        ui.request_repaint();
    }
    if app.rich_editor.action_hover != next_hover {
        app.rich_editor.action_hover = next_hover;
    }
    if app.rich_editor.action_hover != previous_hover {
        ui.request_repaint();
    }
    let opens_panel = matches!(
        pending.as_ref().map(|(kind, _, _)| *kind),
        Some(
            ActionKind::CodeLanguage
                | ActionKind::CalloutEdit
                | ActionKind::MediaZoom
                | ActionKind::MediaLinkEdit
        )
    );
    if let Some((pos, index, name, url, rect)) = pending_link {
        media_link::open(app, pos, index, name, url, rect);
    }
    if let Some((kind, scope, payload)) = pending {
        apply_action(app, ui, scene, kind, scope, payload, now);
        if !opens_panel {
            // 点击生效后才回焦（按下时不切焦点，避免滚动视口被回焦拉到顶部）。
            app.rich_editor.refocus = true;
        }
    }
}
