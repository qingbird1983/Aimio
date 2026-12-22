//! 主页（Phase-17）：应用标识 + 快速打开入口 + 开始动作 + 最近（文档/工作区混排）。
//!
//! 最近条目由 `aimio_workspace::recent_entries` 装配（文档 + 工作区，过滤失效项，最多 8 条），
//! 实时渲染与离屏快照共用同一份数据和视觉函数（设计稿 `docs/design/specs/phase-17/00-home.md`）。

use aimio_i18n::t;
use aimio_workspace::{RecentEntry, RecentKind};
use cpui::accesskit::Role;
use cpui::{Font, IconName, Rect, Sizing, Ui};

use crate::app::{App, MainView};
use crate::ui::icons;
use crate::ui::tokens::{ICON_MD, nav_icon_slot, row_fills};
use crate::workspace::document::APP_NAME;
use crate::workspace::sidebar::paint::truncate_text;

const MAX_RECENT: usize = 8;
const CONTENT_WIDTH: f32 = 720.;
const PAD_X: f32 = 24.;
const ROW_HEIGHT: f32 = 30.;
const ROW_PAD_X: f32 = 14.;
const ROW_PAD_INNER: f32 = 8.;
const ICON_GAP: f32 = 4.;
const QUICK_OPEN_HEIGHT: f32 = 40.;
const TOP_MIN: f32 = 48.;
const BOTTOM_MIN: f32 = 60.;

/// 主页四行动作与快速打开入口当前生效的快捷键文本（无绑定时为 None）。
#[derive(Clone, Default)]
pub(crate) struct HomeShortcuts {
    pub(crate) new_document: Option<String>,
    pub(crate) open_file: Option<String>,
    pub(crate) add_folder: Option<String>,
    pub(crate) settings: Option<String>,
    pub(crate) quick_open: Option<String>,
}

/// 主页快照与实时渲染共用的窄状态（不借用 App）。
#[derive(Clone)]
pub(crate) struct SnapshotState {
    pub(crate) entries: Vec<RecentEntry>,
    pub(crate) shortcuts: HomeShortcuts,
}

#[derive(Clone, Copy)]
enum StartAction {
    NewDocument,
    OpenFile,
    AddFolder,
    Settings,
    QuickOpen,
}

enum HomeEvent {
    Jump(RecentEntry),
    Start(StartAction),
    ClearRecent,
}

fn shortcuts(app: &App) -> HomeShortcuts {
    use crate::shell::menu::shortcut_text;
    HomeShortcuts {
        new_document: shortcut_text(&app.config, "new_document"),
        open_file: shortcut_text(&app.config, "open_file"),
        add_folder: shortcut_text(&app.config, "add_folder"),
        settings: shortcut_text(&app.config, "settings"),
        quick_open: shortcut_text(&app.config, "quick_open"),
    }
}

/// 主页当前最近条目（文档 + 工作区混排，过滤失效项，最多 8 条）。
pub(crate) fn recent_entries(app: &App) -> Vec<RecentEntry> {
    aimio_workspace::recent_entries(
        &app.workspaces,
        &app.config.recent,
        &app.config.recent_workspaces,
        MAX_RECENT,
    )
}

/// 快照用窄状态：进入快照前在帧首取一次。
pub(crate) fn snapshot_state(app: &App) -> SnapshotState {
    SnapshotState {
        entries: recent_entries(app),
        shortcuts: shortcuts(app),
    }
}

/// 主页右栏入口：渲染当前主页并执行动作。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let entries = recent_entries(app);
    let shortcuts = shortcuts(app);
    let (pressed_recent, event) = view(&entries, &shortcuts, ui);
    if pressed_recent {
        // 旧画面快照由帧首 poll 捕获；新页为文档/宫格。
        crate::gallery::snapshot::press_nav(
            app,
            ui,
            crate::gallery::transition::Dir::Switch,
            false,
        );
    }
    let Some(event) = event else {
        return;
    };
    match event {
        HomeEvent::Jump(entry) => match entry.kind {
            RecentKind::Document => {
                let same = app.active_surface() == crate::app::ActiveSurface::LibraryContent
                    && app.main_view == MainView::Document
                    && app.document_path.as_deref() == Some(entry.path.as_path());
                app.enter_library_content();
                app.main_view = MainView::Document;
                app.open_document(entry.path);
                if !same && app.unsaved.is_none() {
                    crate::gallery::transition::start(app);
                }
            }
            RecentKind::Workspace => {
                // 进入工作区宫格：内部记录访问、按 ADR-0018 分档联动侧栏，并自行武装页面转场。
                crate::gallery::open(app, entry.path);
            }
        },
        HomeEvent::Start(action) => match action {
            StartAction::NewDocument => app.new_document_flow(ui),
            StartAction::OpenFile => app.prompt_open_file(ui),
            StartAction::AddFolder => app.dialogs.open(
                ui,
                crate::shell::dialogs::FileAction::AddFolder,
                crate::shell::dialogs::FileRequest::Folder,
            ),
            StartAction::Settings => {
                crate::gallery::snapshot::open_settings_with_transition(app, ui)
            }
            StartAction::QuickOpen => crate::shell::quick_open::open(app, ui),
        },
        HomeEvent::ClearRecent => {
            app.config.clear_recent();
            crate::settings::config_store::save_config(app);
            // 宫格/列表的「最近访问」排序依赖 config.recent，清空后缓存必须失效。
            crate::gallery::data::invalidate_recent_cache(app);
        }
    }
}

/// 离屏快照渲染主页（与实时同一视觉函数，忽略交互结果）。
pub(crate) fn snapshot(state: &SnapshotState, ui: &mut Ui<'_>) {
    let _ = view(&state.entries, &state.shortcuts, ui);
}

/// 主页视图本体：返回 `(按下了最近条目, 动作事件)`。
fn view(
    entries: &[RecentEntry],
    shortcuts: &HomeShortcuts,
    ui: &mut Ui<'_>,
) -> (bool, Option<HomeEvent>) {
    let mut pressed_recent = false;
    let mut event: Option<HomeEvent> = None;
    let window_h = ui.window_size().1;
    let viewport_h = (window_h - crate::shell::title_bar::BAR_HEIGHT).max(0.);
    let theme = ui.theme();
    let ink = theme.foreground;
    let muted = theme.muted_foreground;
    let small = theme.font_size_sm;
    let body = theme.font_size;
    let slot = nav_icon_slot(&theme);
    let scale = ui.scale_factor();

    ui.scroll().w_fill().h_fill().children(|ui| {
        ui.column()
            .w_fill()
            .min_h(viewport_h)
            .items_center()
            .children(|ui| {
                // 垂直居中偏上的弹性留白：上 0.36 / 下 0.64，各带最小留白。
                ui.column()
                    .w_fill()
                    .h(Sizing::Grow(0.36))
                    .min_h(TOP_MIN)
                    .children(|_| {});
                ui.column()
                    .w_fill()
                    .max_w(CONTENT_WIDTH)
                    .px(PAD_X)
                    .children(|ui| {
                        brand(ui, ink, muted, small);

                        // 快速打开入口（只作触发器，打开弹层）。
                        let quick_label = t!("home-quick-open").to_string();
                        let quick_hint = shortcuts.quick_open.clone();
                        let quick = ui
                            .canvas(Sizing::FILL, QUICK_OPEN_HEIGHT)
                            .aria_role(Role::Button)
                            .aria_label(t!("menu-quick-open").to_string())
                            .rounded(theme.radius)
                            .paint(move |p| {
                                let (w, h) = p.size();
                                let theme = *p.theme();
                                let hovered = p.response().hovered();
                                let pressed = p.response().pressed();
                                let (hover_fill, press_fill) = row_fills(&theme);
                                p.rounded(Rect::new(0., 0., w, h), theme.radius, theme.secondary);
                                if pressed || hovered {
                                    p.rounded(
                                        Rect::new(0., 0., w, h),
                                        theme.radius,
                                        if pressed { press_fill } else { hover_fill },
                                    );
                                }
                                icons::paint(
                                    p,
                                    IconName::Search,
                                    Rect::new(12., (h - ICON_MD) / 2., ICON_MD, ICON_MD),
                                    theme.muted_foreground,
                                    scale,
                                );
                                let hint_w = quick_hint
                                    .as_deref()
                                    .map(|hint| p.measure(Font::ui(11.), hint))
                                    .unwrap_or(0.);
                                let text_x = 12. + ICON_MD + 8.;
                                let text_max =
                                    (w - text_x - 12. - hint_w - if hint_w > 0. { 8. } else { 0. })
                                        .max(0.);
                                let label_font = Font::ui(13.);
                                let label = truncate_text(p, label_font, &quick_label, text_max);
                                p.text(
                                    label_font,
                                    (text_x, (h - 18.) / 2.),
                                    &label,
                                    theme.muted_foreground,
                                );
                                if let Some(hint) = quick_hint.as_deref() {
                                    let font = Font::ui(11.);
                                    p.text(
                                        font,
                                        (w - 12. - hint_w, (h - 15.) / 2.),
                                        hint,
                                        theme.muted_foreground,
                                    );
                                }
                            });
                        if quick.clicked() && event.is_none() {
                            event = Some(HomeEvent::Start(StartAction::QuickOpen));
                        }

                        // 开始动作四行。
                        ui.column().w_fill().mt(16.).children(|ui| {
                            let actions: [(StartAction, IconName, String, Option<&String>); 4] = [
                                (
                                    StartAction::NewDocument,
                                    IconName::FilePlus,
                                    t!("workspace-new-document").to_string(),
                                    shortcuts.new_document.as_ref(),
                                ),
                                (
                                    StartAction::OpenFile,
                                    IconName::FolderOpen,
                                    t!("menu-open-file").to_string(),
                                    shortcuts.open_file.as_ref(),
                                ),
                                (
                                    StartAction::AddFolder,
                                    IconName::FolderPlus,
                                    t!("workspace-add-folder").to_string(),
                                    shortcuts.add_folder.as_ref(),
                                ),
                                (
                                    StartAction::Settings,
                                    IconName::Settings,
                                    t!("workspace-settings").to_string(),
                                    shortcuts.settings.as_ref(),
                                ),
                            ];
                            for (action, icon, label, hint) in actions {
                                let clicked =
                                    list_row(ui, icon, &label, hint.cloned(), false, slot, scale)
                                        .clicked();
                                if clicked && event.is_none() {
                                    event = Some(HomeEvent::Start(action));
                                }
                            }
                        });

                        // 最近区：文档 + 工作区混排。
                        ui.row()
                            .w_fill()
                            .h(ROW_HEIGHT)
                            .items_center()
                            .mt(28.)
                            .pr(ROW_PAD_X)
                            .children(|ui| {
                                let left = ROW_PAD_X + ROW_PAD_INNER;
                                ui.column().w(left).children(|_| {});
                                ui.text(t!("home-recent-title"))
                                    .text_size(body)
                                    .text_color(ink);
                                ui.spacer();
                                if !entries.is_empty() {
                                    let label = t!("home-recent-clear").to_string();
                                    let font = Font::ui(small);
                                    let text_w = ui.font_system().measure(font, &label);
                                    let clear = ui
                                        .canvas(text_w + 16., 28.)
                                        .aria_role(Role::Button)
                                        .aria_label(label.clone())
                                        .rounded(theme.radius_sm)
                                        .paint(move |p| {
                                            let (w, h) = p.size();
                                            let theme = *p.theme();
                                            let hovered = p.response().hovered();
                                            let color = if hovered {
                                                theme.foreground
                                            } else {
                                                theme.muted_foreground
                                            };
                                            let font = Font::ui(theme.font_size_sm);
                                            let text_w = p.measure(font, &label);
                                            p.text(
                                                font,
                                                ((w - text_w) / 2., (h - 15.) / 2.),
                                                &label,
                                                color,
                                            );
                                        });
                                    if clear.clicked() && event.is_none() {
                                        event = Some(HomeEvent::ClearRecent);
                                    }
                                }
                            });
                        ui.column().w_fill().mt(6.).children(|ui| {
                            if entries.is_empty() {
                                ui.row().w_fill().h(ROW_HEIGHT).children(|ui| {
                                    ui.column().w(ROW_PAD_X + ROW_PAD_INNER).children(|_| {});
                                    ui.text(t!("home-recent-empty"))
                                        .text_size(small)
                                        .text_color(muted);
                                });
                            }
                            for entry in entries {
                                let icon = match entry.kind {
                                    RecentKind::Document => IconName::FileText,
                                    RecentKind::Workspace => IconName::Folder,
                                };
                                let row = list_row(
                                    ui,
                                    icon,
                                    &entry.name,
                                    (!entry.location.is_empty()).then(|| entry.location.clone()),
                                    true,
                                    slot,
                                    scale,
                                );
                                if row.pressed() {
                                    pressed_recent = true;
                                }
                                if row.clicked() && event.is_none() {
                                    event = Some(HomeEvent::Jump(entry.clone()));
                                }
                            }
                        });
                    });
                ui.column()
                    .w_fill()
                    .h(Sizing::Grow(0.64))
                    .min_h(BOTTOM_MIN)
                    .children(|_| {});
            });
    });
    (pressed_recent, event)
}

/// 应用标识区：应用名（20）+ 版本（11 灰）+ 副标题（11 灰）。
fn brand(ui: &mut Ui<'_>, ink: cpui::Color, muted: cpui::Color, small: f32) {
    let version = env!("CARGO_PKG_VERSION");
    ui.column().w_fill().gap(0.).children(|ui| {
        ui.text(APP_NAME).text_size(20.).text_color(ink);
        ui.text(t!("home-app-version", version = version))
            .text_size(small)
            .text_color(muted)
            .mt(2.);
        ui.text(t!("home-tagline"))
            .text_size(small)
            .text_color(muted)
            .mt(6.);
    });
}

/// 主页列表行（动作行与最近行共用）：行高 30、悬停高亮 28（左右 14）/圆角 4、
/// 图标槽 18 内字形 16（x=22）、文字 x=44、右侧文本右缘 = 宽 - 22。
///
/// `path` 为 true 时（最近行）右侧文本是路径：11 灰、最大宽为行内可用宽一半；
/// 否则右侧是快捷键。右侧文本同时作 aria description。
fn list_row(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    trailing: Option<String>,
    path: bool,
    slot: f32,
    scale: f32,
) -> cpui::Response {
    let theme = ui.theme();
    let label_owned = label.to_owned();
    let trailing_owned = trailing.clone();
    let aria_desc = trailing_owned.clone().unwrap_or_default();
    ui.canvas(Sizing::FILL, ROW_HEIGHT)
        .aria_role(Role::Button)
        .aria_label(label_owned.clone())
        .aria_description(aria_desc)
        .rounded(theme.radius_sm)
        .paint(move |p| {
            let (w, h) = p.size();
            let theme = *p.theme();
            let hovered = p.response().hovered();
            let pressed = p.response().pressed();
            let (hover_fill, press_fill) = row_fills(&theme);
            if hovered || pressed {
                p.rounded(
                    Rect::new(ROW_PAD_X, 1., (w - 2. * ROW_PAD_X).max(0.), h - 2.),
                    theme.radius_sm,
                    if pressed { press_fill } else { hover_fill },
                );
            }
            let icon_color = if hovered || pressed {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            let slot_x = ROW_PAD_X + ROW_PAD_INNER;
            let glyph_off = (slot - ICON_MD) / 2.;
            icons::paint(
                p,
                icon,
                Rect::new(slot_x + glyph_off, (h - ICON_MD) / 2., ICON_MD, ICON_MD),
                icon_color,
                scale,
            );
            let text_x = slot_x + slot + ICON_GAP;
            let right_edge = w - ROW_PAD_X - ROW_PAD_INNER;
            let label_font = Font::ui(13.);
            let trail_font = Font::ui(11.);
            let trail_w = trailing_owned
                .as_deref()
                .map(|text| p.measure(trail_font, text))
                .unwrap_or(0.);
            let inner_w = (right_edge - text_x).max(0.);
            let reserve = if trailing_owned.is_some() {
                if path {
                    trail_w.min(inner_w * 0.5) + 16.
                } else {
                    trail_w + 16.
                }
            } else {
                0.
            };
            let name_max = (inner_w - reserve).max(0.);
            let name_text = truncate_text(p, label_font, &label_owned, name_max);
            p.text(
                label_font,
                (text_x, (h - 18.) / 2.),
                &name_text,
                theme.foreground,
            );
            if let Some(trailing) = trailing_owned.as_deref()
                && inner_w - p.measure(label_font, &name_text) > trail_w + 12.
            {
                let trail_max = if path {
                    trail_w.min(inner_w * 0.5)
                } else {
                    trail_w
                };
                let text = truncate_text(p, trail_font, trailing, trail_max);
                let text_w = p.measure(trail_font, &text);
                p.text(
                    trail_font,
                    ((right_edge - text_w).max(text_x), (h - 15.) / 2.),
                    &text,
                    theme.muted_foreground,
                );
            }
        })
}
