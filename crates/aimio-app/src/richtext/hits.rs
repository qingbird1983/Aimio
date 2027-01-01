//! 编辑页命中消费（自 `blocks.rs` 拆出守单文件上限）：块级操作按钮、媒体胶囊与横向
//! 滚动代理；带链接文字 / 图片 / 徽标的悬停气泡与 Ctrl+点击打开由主画布消费
//! （普通点击照常落光标 / 选字；链接编辑浮层已移除，文字链接用 Ctrl+K / 右键编辑）。

use aimio_i18n::t;
use aimio_markdown::document::BlockId;
use aimio_markdown::scene::{ActionKind, HitPayload, Point, Scene};
use cpui::accesskit::Role;
use cpui::{CursorIcon, Key, Place, Style, Ui};

use crate::app::App;
use crate::workspace::reading_base::LinkClick;

use super::blocks::apply_action;

/// 可打开的链接目标（文字链接、带链接图片/徽标整块）。
pub(crate) struct HitLink {
    pub(crate) url: String,
    /// 命中区窗口坐标（气泡锚定）。
    pub(crate) rect: cpui::Rect,
}

fn window_rect(origin: (f32, f32), rect: aimio_markdown::scene::Rect) -> cpui::Rect {
    cpui::Rect::new(
        origin.0 + rect.x,
        origin.1 + rect.y,
        rect.width.max(1.0),
        rect.height.max(1.0),
    )
}

fn hit_url(hit: &aimio_markdown::scene::HitRegion) -> Option<String> {
    match &hit.payload {
        HitPayload::ImageLinkOpen { url, .. } => Some(url.clone()),
        HitPayload::Link { url, .. } => Some(url.clone()),
        _ => None,
    }
}

/// 主画布悬停 / Ctrl+点击查询：块级操作钮（放大 / 源码等）优先，其次图片整块与文字链接。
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
        let url = hit_url(hit)?;
        Some(HitLink {
            url,
            rect: window_rect(origin, hit.rect),
        })
    })
}

/// 指针是否在可打开链接的目标上（文字链接或带链接图片/徽标）。
pub(crate) fn link_cursor(scene: &Scene, origin: (f32, f32), local: Point) -> bool {
    hit_link_target(scene, origin, local).is_some()
}

/// 悬停光标：仅按住 Ctrl/Command 且指向链接时变手型，普通点击仍落光标编辑。
pub(crate) fn hover_cursor(
    ui: &Ui<'_>,
    scene: &Scene,
    origin: (f32, f32),
    pointer: Option<(f32, f32)>,
) -> CursorIcon {
    let over_link = pointer
        .is_some_and(|pt| link_cursor(scene, origin, Point::new(pt.0 - origin.0, pt.1 - origin.1)));
    if ui.input().command && over_link {
        CursorIcon::Pointer
    } else {
        CursorIcon::Text
    }
}

use aimio_workspace::OpenTarget;

/// Ctrl/Command + 点击链接：按 `aimio-workspace::open_target` 分类执行——
/// 网络走默认浏览器；同文档锚点跳转；本地 Markdown 在 cpui 新窗口独立会话打开
/// （不改当前窗口编辑状态）；其它本地文件交系统默认关联程序；未识别协议/不存在静默忽略。
/// 命中链接即消费点击（不落光标）。
pub(crate) fn open_link_at(app: &mut App, scene: &Scene, origin: (f32, f32), local: Point) -> bool {
    let Some(link) = hit_link_target(scene, origin, local) else {
        return false;
    };
    if aimio_workspace::is_wiki_href(&link.url) {
        app.open_wiki_link(&link.url, true);
        return true;
    }
    let target = aimio_workspace::open_target(&link.url, app.document_path.as_deref());
    match target {
        OpenTarget::Url(url) => crate::workspace::reading_base::open_in_browser(&url),
        OpenTarget::Anchor(anchor) => {
            app.handle_link_click(LinkClick::Link(format!("#{anchor}")));
        }
        OpenTarget::Document { path, anchor } => app.doc_windows.queue(path, anchor),
        OpenTarget::LocalFile(path) => {
            crate::workspace::reading_base::open_in_default_app(&path);
        }
        OpenTarget::Ignored => {}
    }
    true
}

/// 悬停链接气泡：链接地址 + 小字「按住 Ctrl 键可点击进入链接的地址」，锚定链接下方。
pub(crate) fn render_link_hint(app: &App, ui: &mut Ui<'_>, scene: &Scene, canvas: &cpui::Response) {
    // 锚定输入浮层打开时不画链接悬停气泡：气泡位置正压在浮层首行上，会抢走首次点击焦点
    // （Q-201-A：链接面板“文字”字段点不进去的根因）。
    if app.rich_editor.dragging.is_some()
        || app.rich_editor.link_edit.is_some()
        || app.rich_editor.lang_edit.is_some()
        || app.rich_editor.callout_edit.is_some()
    {
        return;
    }
    let origin = canvas.rect();
    let Some((px, py)) = ui.pointer() else {
        return;
    };
    if px < origin.x || px > origin.right() || py < origin.y || py > origin.bottom() {
        return;
    }
    let local = Point::new(px - origin.x, py - origin.y);
    let Some(link) = hit_link_target(scene, (origin.x, origin.y), local) else {
        return;
    };
    let (win_w, win_h) = ui.window_size();
    let theme = ui.theme();
    let (surface, border, radius, shadow, muted, font_size) = (
        theme.surface,
        theme.border,
        theme.radius_lg,
        theme.shadow,
        theme.muted_foreground,
        theme.font_size,
    );
    let hint = t!("richtext-link-ctrl-hint").to_string();
    let url_w: f32 = link
        .url
        .chars()
        .map(|ch| if ch.is_ascii() { 7.2 } else { 12.0 })
        .sum();
    let width = (url_w + 32.0)
        .clamp(280.0, 420.0)
        .min((win_w - 16.0).max(200.0));
    let x = link.rect.x.clamp(8.0, (win_w - width - 8.0).max(8.0));
    let est_h = 54.0f32;
    let below = link.rect.y + link.rect.h + 8.0;
    let y = if below + est_h <= win_h - 8.0 {
        below
    } else {
        (link.rect.y - 8.0 - est_h).max(8.0)
    };
    ui.overlay(Place::At(x, y))
        .style(
            Style::column()
                .w(width)
                .p(8)
                .gap(2)
                .bg(surface)
                .border(1, border)
                .rounded(radius)
                .shadow(16, 4, shadow),
        )
        .children(|ui| {
            ui.text(link.url.as_str()).text_size(font_size).truncate();
            ui.text(hint.as_str())
                .text_size((font_size - 2.0).max(11.0))
                .text_color(muted);
        });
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
                | ActionKind::CodeZoom,
        )
    );
    if let Some((kind, scope, payload)) = pending {
        apply_action(app, ui, scene, kind, scope, payload, now);
        if !opens_panel {
            // 点击生效后才回焦（按下时不切焦点，避免滚动视口被回焦拉到顶部）。
            app.rich_editor.refocus = true;
        }
    }
}
