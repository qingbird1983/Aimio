//! 快速打开弹层（Phase-17）：主页入口与 `Ctrl+P` 呼出，搜索已添加工作区的文档与工作区。
//!
//! 视觉/交互规格见 `docs/design/specs/phase-17/01-quick-open.md`；匹配排序纯逻辑在
//! `aimio_workspace::quick_open`。本模块只做弹层状态、渲染与键盘/鼠标编排。
//! 浮层走官方 `ui.overlay`，列表走官方 `ui.list` + `scroll_to_row`，行内容用官方控件组合。

use aimio_i18n::t;
use aimio_workspace::{QuickOpenEntry, QuickOpenKind};
use cpui::accesskit::Role;
use cpui::{IconName, Key, Place, Response, Style, Ui};

use crate::app::{App, MainView};
use crate::ui::icons;
use crate::ui::tokens::ICON_MD;

const RECENT_LIMIT: usize = 8;
const LIMIT: usize = 50;
const INPUT_HEIGHT: f32 = 48.;
const RESULT_ROW_HEIGHT: f32 = 44.;
const GROUP_HEADER_HEIGHT: f32 = 30.;
const EMPTY_HEIGHT: f32 = 88.;
const FOOTER_HEIGHT: f32 = 28.;
const CARD_MAX_WIDTH: f32 = 640.;
const CARD_MAX_HEIGHT: f32 = 480.;
const CARD_MARGIN: f32 = 24.;

/// 当前上下文是否允许呼出快速打开（设置页/未保存确认/文件操作 prompt/系统对话框/图片 lightbox
/// 挂起时不响应；Phase-17 设计稿 01 §2.1）。
pub(crate) fn allowed(app: &App) -> bool {
    app.main_view != MainView::Settings
        && app.unsaved.is_none()
        && app.prompt.is_none()
        && app.dialogs.request().is_none()
        && !app.lightbox.is_open()
        && app.export_overwrite.is_none()
        && !app.clear_cache_confirm
}

/// 重置弹层状态（不请求重绘；由调用方决定）。
fn reset_state(app: &mut App) {
    app.quick_open_query.clear();
    app.quick_open_selected = 0;
    app.quick_open_scroll = 0.;
    app.quick_open_just_opened = false;
    app.quick_open_opened_at = None;
    app.quick_open_dirty = false;
    app.quick_open_hits.clear();
    app.quick_open_truncated = false;
    app.quick_open_group = false;
    app.quick_open_cache_query.clear();
    app.quick_open_entries_gen = u64::MAX;
    app.quick_open_entries_workspaces = usize::MAX;
}

/// 打开弹层（主页入口/快捷键共用；不满足条件时忽略）。
pub(crate) fn open(app: &mut App, _ui: &mut Ui<'_>) {
    if !allowed(app) {
        return;
    }
    open_state(app);
}

/// 无 ui 的打开入口（离屏样本用）；实际交互走 [`open`]。
pub(crate) fn open_state(app: &mut App) {
    reset_state(app);
    app.quick_open_open = true;
    app.quick_open_just_opened = true;
    app.quick_open_dirty = true;
}

/// 关闭弹层并清理输入/焦点（不打开任何结果）。
pub(crate) fn close(app: &mut App, ui: &mut Ui<'_>) {
    reset_state(app);
    app.quick_open_open = false;
    ui.clear_focus();
}

fn recompute(app: &mut App) {
    if app.quick_open_query.trim().is_empty() {
        let recent = aimio_workspace::recent_entries(
            &app.workspaces,
            &app.config.recent,
            &app.config.recent_workspaces,
            RECENT_LIMIT,
        );
        app.quick_open_hits = aimio_workspace::recent_hits(&recent);
        app.quick_open_truncated = false;
        app.quick_open_group = true;
    } else {
        let results =
            aimio_workspace::search(&app.quick_open_entries, &app.quick_open_query, LIMIT);
        app.quick_open_hits = results.hits;
        app.quick_open_truncated = results.truncated;
        app.quick_open_group = false;
    }
    app.quick_open_cache_query = app.quick_open_query.clone();
    let len = app.quick_open_hits.len();
    if app.quick_open_selected >= len {
        app.quick_open_selected = len.saturating_sub(1);
    }
}

fn activate(app: &mut App, entry: QuickOpenEntry) {
    match entry.kind {
        QuickOpenKind::Document => app.open_document(entry.path),
        QuickOpenKind::Workspace => crate::gallery::open(app, entry.path),
    }
}

/// 根层渲染入口（`title_bar::root` 末尾调用；弹层未打开时直接返回）。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if !app.quick_open_open {
        return;
    }

    // 1. 按键：在声明输入框/遮罩之前消费，避免输入框或下层响应；IME 组合期间不拦。
    let composing = !ui.input().preedit.is_empty();
    let escape = !composing && ui.take_key(Key::Escape);
    if escape {
        close(app, ui);
        return;
    }
    let up = !composing && ui.take_key(Key::Up);
    let down = !composing && ui.take_key(Key::Down);
    let submit = !composing && ui.take_key(Key::Enter);

    // 2. 索引与命中缓存：打开/扫描代次变化时重建条目表；查询变化/首次打开时重算命中。
    let index_key = (app.scan_generation, app.workspaces.len());
    let mut index_rebuilt = false;
    if app.quick_open_entries_gen != index_key.0 || app.quick_open_entries_workspaces != index_key.1
    {
        app.quick_open_entries = aimio_workspace::collect_entries(&app.workspaces, &app.scanned);
        app.quick_open_entries_gen = index_key.0;
        app.quick_open_entries_workspaces = index_key.1;
        index_rebuilt = true;
    }
    if app.quick_open_dirty || index_rebuilt || app.quick_open_query != app.quick_open_cache_query {
        recompute(app);
        app.quick_open_dirty = false;
        app.quick_open_selected = 0;
        app.quick_open_scroll = 0.;
    }

    // 3. 选中移动与 Enter 提交。
    let len = app.quick_open_hits.len();
    if len > 0 {
        if up {
            app.quick_open_selected = app.quick_open_selected.saturating_sub(1);
        }
        if down {
            app.quick_open_selected = (app.quick_open_selected + 1).min(len - 1);
        }
    }
    let ensure_visible = up || down;
    if submit && let Some(hit) = app.quick_open_hits.get(app.quick_open_selected) {
        let entry = hit.entry.clone();
        close(app, ui);
        activate(app, entry);
        return;
    }

    // 4. 取局部数据（避免闭包双借 App）。
    let theme = ui.theme();
    let (win_w, win_h) = ui.window_size();
    let panel_w = CARD_MAX_WIDTH.min((win_w - 2. * CARD_MARGIN).max(200.));
    let max_card_h = CARD_MAX_HEIGHT.min((win_h - 96.).max(160.));
    let results_max_h =
        (max_card_h - INPUT_HEIGHT - 1. - FOOTER_HEIGHT - 1.).max(RESULT_ROW_HEIGHT);
    let top = (win_h * 0.10)
        .max(48.)
        .min((win_h - max_card_h - CARD_MARGIN).max(CARD_MARGIN));
    let left = ((win_w - panel_w) / 2.).max(0.);

    let mut query = std::mem::take(&mut app.quick_open_query);
    let hits = std::mem::take(&mut app.quick_open_hits);
    let group = app.quick_open_group;
    let truncated = app.quick_open_truncated;
    let has_workspaces = !app.quick_open_entries.is_empty();
    let selected = app.quick_open_selected;
    let empty_text = if group {
        if has_workspaces {
            t!("home-recent-empty").to_string()
        } else {
            t!("quick-open-no-workspaces").to_string()
        }
    } else {
        t!("quick-open-empty").to_string()
    };

    let header_h = if group && !hits.is_empty() {
        GROUP_HEADER_HEIGHT
    } else {
        0.
    };
    let content_h = if hits.is_empty() {
        EMPTY_HEIGHT
    } else {
        header_h + hits.len() as f32 * RESULT_ROW_HEIGHT
    };
    let viewport = content_h.min(results_max_h);

    let mut open_entry: Option<QuickOpenEntry> = None;
    let mut outside = false;
    let mut list_response: Option<Response> = None;

    // 5. 遮罩（官方 overlay，theme.scrim；点击/右键关闭且不穿透）。
    let (_, scrim) = ui
        .overlay(Place::Fill)
        .style(Style::column().w(win_w).h(win_h).bg(theme.scrim))
        .children_with_response(|_| {});
    if scrim.pressed() || scrim.secondary_clicked() {
        outside = true;
    }

    // 6. 弹层卡片：输入行 + 分隔线 + 结果区（官方 list）+ 分隔线 + 脚注。
    ui.overlay(Place::At(left, top))
        .style(
            Style::column()
                .w(panel_w)
                .bg(theme.surface)
                .border(1, theme.border)
                .rounded(theme.radius_lg)
                .shadow(16, 4, theme.shadow),
        )
        .children(|ui| {
            ui.row()
                .w_fill()
                .h(INPUT_HEIGHT)
                .items_center()
                .pl(14.)
                .pr(12.)
                .gap(8.)
                .children(|ui| {
                    icons::icon(ui, IconName::Search, ICON_MD, theme.muted_foreground);
                    ui.text_input(&mut query)
                        .unframed()
                        .autofocus()
                        .placeholder(t!("quick-open-placeholder"))
                        .w_fill();
                });
            ui.column().w_fill().h(1.).bg(theme.border).children(|_| {});
            if hits.is_empty() {
                ui.column()
                    .w_fill()
                    .h(EMPTY_HEIGHT)
                    .items_center()
                    .justify_center()
                    .children(|ui| {
                        ui.text(empty_text.clone())
                            .text_sm()
                            .text_color(theme.muted_foreground);
                    });
            } else {
                if group {
                    ui.row()
                        .w_fill()
                        .h(GROUP_HEADER_HEIGHT)
                        .items_center()
                        .pl(20.)
                        .children(|ui| {
                            ui.text(t!("quick-open-recent"))
                                .text_sm()
                                .text_color(theme.muted_foreground);
                        });
                }
                let list = ui
                    .list(hits.len())
                    .row_height(RESULT_ROW_HEIGHT)
                    .h(viewport - header_h);
                list_response = Some(list.show(|ui, index| {
                    let hit = &hits[index];
                    let is_selected = index == selected;
                    let name = hit.entry.name.clone();
                    let location = hit.entry.location.clone();
                    let ranges = hit.name_ranges.clone();
                    let icon = match hit.entry.kind {
                        QuickOpenKind::Document => IconName::FileText,
                        QuickOpenKind::Workspace => IconName::Folder,
                    };
                    let width = ui.available_width();
                    let fill = if is_selected {
                        theme.muted
                    } else {
                        theme.muted.alpha(0.)
                    };
                    let response = ui
                        .column()
                        .w_fill()
                        .h(RESULT_ROW_HEIGHT)
                        .children(|ui| {
                            // 无障碍节点：透明满行 canvas 暴露 Button 角色/名称/位置（不接收指针）。
                            ui.column()
                                .absolute()
                                .left(0.)
                                .top(0.)
                                .w(width)
                                .h(RESULT_ROW_HEIGHT)
                                .children(|ui| {
                                    ui.canvas(width, RESULT_ROW_HEIGHT)
                                        .pointer_events_none()
                                        .aria_role(Role::Button)
                                        .aria_label(name.clone())
                                        .aria_description(location.clone())
                                        .paint(|_| {});
                                });
                            let mut row = ui
                                .row()
                                .w_fill()
                                .h(RESULT_ROW_HEIGHT - 2.)
                                .my(1.)
                                .mx(6.)
                                .rounded(theme.radius_sm)
                                .bg(fill);
                            if !is_selected {
                                row = row.hover(|s| s.bg(theme.muted.alpha(0.5)));
                            }
                            row.children_with_response(|ui| {
                                ui.row()
                                    .w_fill()
                                    .h_fill()
                                    .items_center()
                                    .pl(14.)
                                    .pr(14.)
                                    .children(|ui| {
                                        let icon_color = if is_selected {
                                            theme.foreground
                                        } else {
                                            theme.muted_foreground
                                        };
                                        icons::icon(ui, icon, ICON_MD, icon_color);
                                        ui.column().w(4.).children(|_| {});
                                        ui.column().w_fill().children(|ui| {
                                            ui.rich_text::<()>(|t| {
                                                let clamp_boundary = |mut at: usize| {
                                                    at = at.min(name.len());
                                                    while at > 0 && !name.is_char_boundary(at) {
                                                        at -= 1;
                                                    }
                                                    at
                                                };
                                                let mut cursor = 0usize;
                                                for range in &ranges {
                                                    let start = clamp_boundary(range.start);
                                                    let end = clamp_boundary(range.end);
                                                    if end <= start || start < cursor {
                                                        continue;
                                                    }
                                                    if start > cursor {
                                                        t.text(&name[cursor..start]);
                                                    }
                                                    t.text(&name[start..end])
                                                        .text_color(theme.accent);
                                                    cursor = end;
                                                }
                                                if cursor < name.len() {
                                                    t.text(&name[cursor..]);
                                                }
                                            })
                                            .truncate()
                                            .w_fill();
                                            if !location.is_empty() {
                                                ui.text(&location)
                                                    .text_sm()
                                                    .text_color(theme.muted_foreground)
                                                    .truncate()
                                                    .w_fill();
                                            }
                                        });
                                    });
                            })
                            .1
                        });
                    if response.clicked() && open_entry.is_none() {
                        open_entry = Some(hit.entry.clone());
                    }
                }));
            }
            ui.column().w_fill().h(1.).bg(theme.border).children(|_| {});
            ui.row()
                .w_fill()
                .h(FOOTER_HEIGHT)
                .items_center()
                .pl(14.)
                .pr(14.)
                .children(|ui| {
                    ui.text(t!("quick-open-footer"))
                        .text_sm()
                        .text_color(theme.muted_foreground);
                    ui.spacer();
                    if truncated {
                        ui.text(t!("quick-open-limit"))
                            .text_sm()
                            .text_color(theme.muted_foreground);
                    }
                });
        });

    // 7. 收尾：恢复状态、打开结果或关闭。
    app.quick_open_query = query;
    if let Some(entry) = open_entry {
        close(app, ui);
        activate(app, entry);
        return;
    }
    if outside {
        close(app, ui);
        return;
    }
    app.quick_open_hits = hits;
    let query_changed = app.quick_open_query != app.quick_open_cache_query;
    if query_changed {
        // 输入变化后下一帧重算命中并回到顶部。
        app.quick_open_selected = 0;
        app.quick_open_scroll = 0.;
        if let Some(list) = list_response.as_ref() {
            ui.set_scroll_offset(list, 0.);
        }
    } else {
        app.quick_open_selected = selected;
        if let Some(list) = list_response.as_ref() {
            if ensure_visible {
                ui.scroll_to_row(list, selected);
            }
            app.quick_open_scroll = ui.scroll_offset(list);
        }
    }
}
