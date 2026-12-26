//! 快速打开弹层（Phase-17）：主页入口与 `Ctrl+P` 呼出，搜索已添加工作区的文档与工作区。
//!
//! 视觉/交互规格见 `docs/design/specs/phase-17/01-quick-open.md`；匹配排序纯逻辑在
//! `aimio_workspace::quick_open`。本模块只做弹层状态、渲染与键盘/鼠标编排。

use std::ops::Range;

use aimio_i18n::t;
use aimio_workspace::{QuickOpenEntry, QuickOpenKind};
use cpui::accesskit::Role;
use cpui::{Color, Font, IconName, Key, Painter, Place, Rect, Sizing, Style, Ui};

use crate::app::{App, MainView};
use crate::ui::icons;
use crate::ui::tokens::{ICON_MD, nav_icon_slot, row_fills};
use crate::workspace::sidebar::paint::truncate_text;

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
        && app.storage.pending.is_none()
}

/// 重置弹层状态（不请求重绘；由调用方决定）。
fn reset_state(app: &mut App) {
    app.quick_open_query.clear();
    app.quick_open_selected = 0;
    app.quick_open_scroll = 0.;
    app.quick_open_dirty = false;
    app.quick_open_hits.clear();
    app.quick_open_truncated = false;
    app.quick_open_group = false;
    app.quick_open_cache_query.clear();
    app.quick_open_entries_gen = u64::MAX;
    app.quick_open_entries_workspaces = usize::MAX;
}

/// 打开弹层（主页入口/快捷键共用；不满足条件时忽略）。
pub(crate) fn open(app: &mut App, ui: &mut Ui<'_>) {
    if !allowed(app) {
        return;
    }
    open_state(app);
    ui.request_repaint();
}

/// 无 ui 的打开入口（离屏样本用）；实际交互走 [`open`]。
pub(crate) fn open_state(app: &mut App) {
    reset_state(app);
    app.quick_open_open = true;
    app.quick_open_dirty = true;
    // 快速打开需要全工作区文档索引：仅此时按需后台全量扫描一次（日常浏览不深读）。
    if !app.full_scan_done {
        crate::workspace::sidebar::rescan(app);
    }
}

/// 关闭弹层并清理输入/焦点（不打开任何结果）。
pub(crate) fn close(app: &mut App, ui: &mut Ui<'_>) {
    reset_state(app);
    app.quick_open_open = false;
    ui.clear_focus();
    ui.request_repaint();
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
    // 入场淡入走官方 animate_with（key 常驻：关闭时目标 0，打开时从当前值过渡；自动补帧）。
    let fade = crate::ui::motion::panel(ui, "quick-open-fade", app.quick_open_open);
    if !app.quick_open_open {
        return;
    }
    let opacity = fade;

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
    let index_key = (app.scan_epoch, app.workspaces.len());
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
    let scale = ui.scale_factor();
    let slot = nav_icon_slot(&theme);

    let mut query = std::mem::take(&mut app.quick_open_query);
    let hits = std::mem::take(&mut app.quick_open_hits);
    let group = app.quick_open_group;
    let truncated = app.quick_open_truncated;
    let has_workspaces = !app.quick_open_entries.is_empty();
    let selected = app.quick_open_selected;
    let scroll = app.quick_open_scroll;
    let empty_text = if group {
        if has_workspaces {
            t!("home-recent-empty").to_string()
        } else {
            t!("quick-open-no-workspaces").to_string()
        }
    } else {
        t!("quick-open-empty").to_string()
    };

    // 6. 结果区高度与选中行滚动目标。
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
    let mut scroll_target = scroll;
    if !hits.is_empty() && viewport > 0. {
        let row_top = header_h + selected as f32 * RESULT_ROW_HEIGHT;
        let row_bottom = row_top + RESULT_ROW_HEIGHT;
        if row_top < scroll_target {
            scroll_target = row_top;
        } else if row_bottom > scroll_target + viewport {
            scroll_target = row_bottom - viewport;
        }
        scroll_target = scroll_target.clamp(0., (content_h - viewport).max(0.));
    }

    let mut open_entry: Option<QuickOpenEntry> = None;
    let mut outside = false;
    let mut scroll_area: Option<cpui::Response> = None;

    // 7. 遮罩（theme.scrim，与对话框同口径；点击/右键关闭且不穿透）。
    ui.overlay(Place::Fill)
        .style(
            Style::column()
                .w(win_w)
                .h(win_h)
                .bg(theme.scrim)
                .opacity(opacity),
        )
        .children(|ui| {
            let mask = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {});
            if mask.pressed() || mask.secondary_clicked() {
                outside = true;
            }
        });

    // 8. 弹层卡片：输入行 + 分隔线 + 结果区 + 分隔线 + 脚注。
    ui.overlay(Place::At(left, top))
        .style(
            Style::column()
                .w(panel_w)
                .bg(theme.surface)
                .border(1, theme.border)
                .rounded(theme.radius_lg)
                .shadow(16, 4, theme.shadow)
                .opacity(opacity),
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
                    ui.add(
                        crate::ui::input::TextField::new(&mut query)
                            .frameless()
                            .autofocus()
                            .placeholder(t!("quick-open-placeholder"))
                            .w_fill(),
                    );
                });
            ui.column().w_fill().h(1.).bg(theme.border).children(|_| {});
            let (_, area) = ui
                .scroll()
                .w_fill()
                .max_h(viewport)
                .children_with_response(|ui| {
                    if hits.is_empty() {
                        crate::ui::motion::snap_glide(ui, "quick-open-highlight", 0.0);
                        ui.column()
                            .w_fill()
                            .h(EMPTY_HEIGHT)
                            .items_center()
                            .justify_center()
                            .children(|ui| {
                                ui.text(empty_text.clone())
                                    .text_size(theme.font_size_sm)
                                    .text_color(theme.muted_foreground);
                            });
                    } else {
                        if group {
                            let label = t!("quick-open-recent").to_string();
                            let muted = theme.muted_foreground;
                            let small = theme.font_size_sm;
                            ui.canvas(Sizing::FILL, GROUP_HEADER_HEIGHT)
                                .pointer_events_none()
                                .paint(move |p| {
                                    p.text(Font::ui(small), (20., 7.5), &label, muted);
                                });
                        }
                        let target_y = header_h + selected as f32 * RESULT_ROW_HEIGHT + 1.0;
                        let y = crate::ui::motion::glide(ui, "quick-open-highlight", target_y);
                        let block_w = (ui.available_width() - 12.0).max(0.0);
                        let (selected_fill, radius) = {
                            let theme = ui.theme();
                            (row_fills(&theme).1, theme.radius_sm)
                        };
                        ui.column()
                            .absolute()
                            .left(6.0)
                            .top(y)
                            .w(block_w)
                            .h(RESULT_ROW_HEIGHT - 2.0)
                            .rounded(radius)
                            .bg(selected_fill);
                        for (index, hit) in hits.iter().enumerate() {
                            let is_selected = index == selected;
                            let name = hit.entry.name.clone();
                            let location = hit.entry.location.clone();
                            let ranges = hit.name_ranges.clone();
                            let icon = match hit.entry.kind {
                                QuickOpenKind::Document => IconName::FileText,
                                QuickOpenKind::Workspace => IconName::Folder,
                            };
                            let aria_desc = location.clone();
                            let row = ui
                                .canvas(Sizing::FILL, RESULT_ROW_HEIGHT)
                                .aria_role(Role::Button)
                                .aria_label(name.clone())
                                .aria_description(aria_desc)
                                .rounded(theme.radius_sm)
                                .paint(move |p| {
                                    paint_hit_row(
                                        p,
                                        icon,
                                        &name,
                                        &location,
                                        &ranges,
                                        is_selected,
                                        slot,
                                        scale,
                                    );
                                });
                            if row.clicked() && open_entry.is_none() {
                                open_entry = Some(hit.entry.clone());
                            }
                        }
                    }
                });
            scroll_area = Some(area);
            ui.column().w_fill().h(1.).bg(theme.border).children(|_| {});
            ui.row()
                .w_fill()
                .h(FOOTER_HEIGHT)
                .items_center()
                .pl(14.)
                .pr(14.)
                .children(|ui| {
                    ui.text(t!("quick-open-footer"))
                        .text_size(theme.font_size_sm)
                        .text_color(theme.muted_foreground);
                    ui.spacer();
                    if truncated {
                        ui.text(t!("quick-open-limit"))
                            .text_size(theme.font_size_sm)
                            .text_color(theme.muted_foreground);
                    }
                });
        });

    // 9. 收尾：恢复状态、打开结果或关闭。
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
        // 输入变化后下一帧重算命中并回到顶部（请求重绘保证追上最后输入的字符）。
        app.quick_open_selected = 0;
        app.quick_open_scroll = 0.;
        if let Some(area) = scroll_area.as_ref() {
            ui.set_scroll_offset(area, 0.);
        }
        ui.request_repaint();
    } else {
        app.quick_open_selected = selected;
        if let Some(area) = scroll_area.as_ref() {
            if ensure_visible {
                ui.set_scroll_offset(area, scroll_target);
                app.quick_open_scroll = scroll_target;
            } else {
                app.quick_open_scroll = ui.scroll_offset(area);
            }
        }
    }
}

/// 结果行绘制（44 高、两行文字、命中字符 accent 着色不加粗）。
#[allow(clippy::too_many_arguments)]
fn paint_hit_row(
    p: &mut Painter<'_>,
    icon: IconName,
    name: &str,
    location: &str,
    ranges: &[Range<usize>],
    selected: bool,
    slot: f32,
    scale: f32,
) {
    let (w, h) = p.size();
    let theme = *p.theme();
    let hovered = p.response().hovered();
    let hover_fill = row_fills(&theme).0;
    if hovered && !selected {
        p.rounded(
            Rect::new(6., 1., (w - 12.).max(0.), h - 2.),
            theme.radius_sm,
            hover_fill,
        );
    }
    let icon_color = if selected || hovered {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let slot_x = 20.;
    let glyph_off = (slot - ICON_MD) / 2.;
    icons::paint(
        p,
        icon,
        Rect::new(slot_x + glyph_off, (h - ICON_MD) / 2., ICON_MD, ICON_MD),
        icon_color,
        scale,
    );
    let text_x = 40.;
    let right_edge = w - 14.;
    let max_w = (right_edge - text_x).max(0.);
    let name_font = Font::ui(13.);
    let path_font = Font::ui(11.);
    let display_name = truncate_text(p, name_font, name, max_w);
    let name_y = (h - 35.) / 2.;
    paint_highlighted(
        p,
        name_font,
        (text_x, name_y),
        &display_name,
        ranges,
        theme.foreground,
        theme.accent,
    );
    if !location.is_empty() {
        let display_path = truncate_text(p, path_font, location, max_w);
        p.text(
            path_font,
            (text_x, name_y + 19.),
            &display_path,
            theme.muted_foreground,
        );
    }
}

/// 分段绘制名称：命中区间（原文字节，可能超出截断后的显示文本）用 accent 色，其余前景色。
fn paint_highlighted(
    p: &mut Painter<'_>,
    font: Font,
    pos: (f32, f32),
    text: &str,
    ranges: &[Range<usize>],
    base: Color,
    accent: Color,
) {
    let clamp_boundary = |mut at: usize| {
        at = at.min(text.len());
        while at > 0 && !text.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    let mut x = pos.0;
    let mut cursor = 0usize;
    for range in ranges {
        let start = clamp_boundary(range.start);
        let end = clamp_boundary(range.end);
        if end <= start || start < cursor {
            continue;
        }
        if start > cursor {
            let seg = &text[cursor..start];
            p.text(font, (x, pos.1), seg, base);
            x += p.measure(font, seg);
        }
        let seg = &text[start..end];
        p.text(font, (x, pos.1), seg, accent);
        x += p.measure(font, seg);
        cursor = end;
    }
    if cursor < text.len() {
        let seg = &text[cursor..];
        p.text(font, (x, pos.1), seg, base);
    }
}
