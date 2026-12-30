//! 主页（Phase-17）：标识（logo + 名称 + 版本）+ 开始动作 + 最近（文档/工作区混排）+ 快速打开入口。
//!
//! 排版参考 `briefs/222`（Winc / Plinth 起始页）：窄列左对齐（净宽 420），行高 32、分组标题 28、
//! 快捷键胶囊、最近路径紧随名称；快速打开入口在最近区下方。最近条目由
//! `aimio_workspace::recent_entries` 装配（过滤失效项，最多 8 条）。
//! 实时渲染与离屏快照共用同一份数据和视觉函数（设计稿 `docs/design/specs/phase-17/00-home.md`）。

use std::sync::OnceLock;

use aimio_i18n::t;
use aimio_workspace::{RecentEntry, RecentKind};
use cpui::accesskit::Role;
use cpui::{Bitmap, Font, IconName, Rect, Sizing, Ui};

use crate::app::{App, MainView};
use crate::ui::icons;
use crate::ui::tokens::{ICON_MD, row_fills};
use crate::workspace::document::APP_NAME;
use crate::workspace::sidebar::paint::truncate_text;

const MAX_RECENT: usize = 8;
/// 界面字号三档：主标题 20 / 正文 13 / 说明 11（[typography](../../docs/design/ui/typography.md)）。
const TITLE_SIZE: f32 = 20.;
const BODY_SIZE: f32 = 13.;
const SMALL_SIZE: f32 = 11.;
/// 内容列外宽上限 = 净宽 420 + 左右内边距 24 × 2。
const CONTENT_WIDTH: f32 = 468.;
const PAD_X: f32 = 24.;
const ROW_HEIGHT: f32 = 32.;
const SECTION_HEIGHT: f32 = 28.;
const BRAND_HEIGHT: f32 = 44.;
const LOGO_SIZE: f32 = 44.;
const BRAND_GAP: f32 = 12.;
const SECTION_GAP: f32 = 20.;
/// 标题/分组题左缘；行图标中心 18（x=10..26）；行文字左缘 36。
const TEXT_INSET: f32 = 10.;
const ROW_TEXT_X: f32 = 36.;
const ROW_RIGHT_PAD: f32 = 12.;
const KEYCAP_HEIGHT: f32 = 20.;
const KEYCAP_PAD_X: f32 = 7.;
const KEYCAP_RIGHT: f32 = 6.;
const KEYCAP_GAP: f32 = 8.;
const PATH_GAP: f32 = 10.;
/// 最近行路径剩余宽不足该值则不画路径（避免只剩省略号）。
const PATH_MIN_ROOM: f32 = 40.;
const CLEAR_ROW_PAD: f32 = 4.;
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
    /// 主页可用高度（主区高度 = 窗口高 − 顶栏）；实时与快照同口径，否则垂直居中位
    /// 置会差一个顶栏高度，转场结束切回实时内容时「噔」地跳一下。
    pub(crate) viewport_h: f32,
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

/// 行尾内容类型：快捷键胶囊 / 名称后紧随的路径。
#[derive(Clone, Copy, PartialEq, Eq)]
enum TrailingKind {
    Keycap,
    Path,
}

fn shortcuts(app: &App) -> HomeShortcuts {
    use crate::shell::menu::shortcut_text;
    HomeShortcuts {
        new_document: shortcut_text(&app.config, "new-document"),
        open_file: shortcut_text(&app.config, "open-file"),
        add_folder: shortcut_text(&app.config, "add-folder"),
        settings: shortcut_text(&app.config, "settings"),
        quick_open: shortcut_text(&app.config, "quick-open"),
    }
}

/// 主页当前最近条目（文档 + 工作区混排，过滤失效项，最多 8 条）。
///
/// 每帧渲染只读缓存：配置签名（最近路径/时间、工作区列表）变化或 TTL（5s）到期才
/// 重新 stat 文件存在性——离线网络盘/断开映射盘上不再整页卡死（审计 45 附录）。
pub(crate) fn recent_entries(app: &App) -> Vec<RecentEntry> {
    use std::hash::{Hash, Hasher};
    const TTL: std::time::Duration = std::time::Duration::from_secs(5);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    app.workspaces.hash(&mut hasher);
    app.config.recent.len().hash(&mut hasher);
    for item in &app.config.recent {
        item.path.hash(&mut hasher);
        item.opened_at.hash(&mut hasher);
    }
    app.config.recent_workspaces.len().hash(&mut hasher);
    for item in &app.config.recent_workspaces {
        item.path.hash(&mut hasher);
        item.opened_at.hash(&mut hasher);
    }
    let key = hasher.finish();
    {
        let cache = app.home_recent_cache.borrow();
        if let Some((cached_key, refreshed, cached)) = cache.as_ref()
            && *cached_key == key
            && refreshed.elapsed() < TTL
        {
            return cached.clone();
        }
    }
    let entries = aimio_workspace::recent_entries(
        &app.workspaces,
        &app.config.recent,
        &app.config.recent_workspaces,
        MAX_RECENT,
    );
    *app.home_recent_cache.borrow_mut() = Some((key, std::time::Instant::now(), entries.clone()));
    entries
}

/// 快照用窄状态：进入快照前在帧首取一次；`viewport_h` 传主区高度（离屏 target 即主区）。
pub(crate) fn snapshot_state(app: &App, viewport_h: f32) -> SnapshotState {
    SnapshotState {
        entries: recent_entries(app),
        shortcuts: shortcuts(app),
        viewport_h,
    }
}

/// 主页右栏入口：渲染当前主页并执行动作。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let entries = recent_entries(app);
    let shortcuts = shortcuts(app);
    let window_h = ui.window_size().1;
    let viewport_h = (window_h - crate::shell::title_bar::BAR_HEIGHT).max(0.);
    let (pressed_recent, event) = view(&entries, &shortcuts, viewport_h, ui);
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
                    && app
                        .document_path
                        .as_deref()
                        .is_some_and(|current| crate::workspace::path_eq(current, &entry.path));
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
    let _ = view(&state.entries, &state.shortcuts, state.viewport_h, ui);
}

/// 应用图标（`assets/brand/aimio.png`，128×128 透明圆角，解码一次）。
fn logo() -> Option<&'static Bitmap> {
    static LOGO: OnceLock<Option<Bitmap>> = OnceLock::new();
    LOGO.get_or_init(|| Bitmap::from_png(include_bytes!("../../assets/brand/aimio.png")).ok())
        .as_ref()
}

/// 主页视图本体：返回 `(按下了最近条目, 动作事件)`。
fn view(
    entries: &[RecentEntry],
    shortcuts: &HomeShortcuts,
    viewport_h: f32,
    ui: &mut Ui<'_>,
) -> (bool, Option<HomeEvent>) {
    let mut pressed_recent = false;
    let mut event: Option<HomeEvent> = None;
    let theme = ui.theme();
    let ink = theme.foreground;
    let muted = theme.muted_foreground;
    let scale = ui.scale_factor();

    let start_title = t!("home-start-title").to_string();
    let recent_title = t!("home-recent-title").to_string();
    let clear_label = t!("home-recent-clear").to_string();
    let empty_label = t!("home-recent-empty").to_string();
    let quick_label = t!("home-quick-open").to_string();
    let quick_aria = t!("menu-quick-open").to_string();
    let actions: [(StartAction, IconName, String, Option<&str>); 4] = [
        (
            StartAction::NewDocument,
            IconName::FilePlus,
            t!("workspace-new-document").to_string(),
            shortcuts.new_document.as_deref(),
        ),
        (
            StartAction::OpenFile,
            IconName::FolderOpen,
            t!("menu-open-file").to_string(),
            shortcuts.open_file.as_deref(),
        ),
        (
            StartAction::AddFolder,
            IconName::FolderPlus,
            t!("workspace-add-folder").to_string(),
            shortcuts.add_folder.as_deref(),
        ),
        (
            StartAction::Settings,
            IconName::Settings,
            t!("workspace-settings").to_string(),
            shortcuts.settings.as_deref(),
        ),
    ];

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
                        brand(ui, ink, muted);

                        // 开始：四行动作（行高 32，右侧快捷键胶囊）。
                        ui.column().w_fill().mt(SECTION_GAP).children(|ui| {
                            section_title(ui, &start_title, muted);
                            for (action, icon, label, hint) in &actions {
                                let row = home_row(
                                    ui,
                                    *icon,
                                    label,
                                    label,
                                    hint.map(|hint| (hint, TrailingKind::Keycap)),
                                    false,
                                    scale,
                                );
                                if crate::ui::components::activated(ui, &row) && event.is_none() {
                                    event = Some(HomeEvent::Start(*action));
                                }
                            }
                        });

                        // 最近：文档 + 工作区混排；下方紧随快速打开入口。
                        ui.column().w_fill().mt(SECTION_GAP).children(|ui| {
                            recent_header(
                                ui,
                                &recent_title,
                                &clear_label,
                                muted,
                                !entries.is_empty(),
                                &mut event,
                            );
                            if entries.is_empty() {
                                ui.row()
                                    .w_fill()
                                    .h(ROW_HEIGHT)
                                    .items_center()
                                    .pl(TEXT_INSET)
                                    .children(|ui| {
                                        ui.text(&empty_label)
                                            .text_size(SMALL_SIZE)
                                            .text_color(muted);
                                    });
                            }
                            for entry in entries {
                                let icon = match entry.kind {
                                    RecentKind::Document => IconName::FileText,
                                    RecentKind::Workspace => IconName::Folder,
                                };
                                let trailing = (!entry.location.is_empty())
                                    .then_some((entry.location.as_str(), TrailingKind::Path));
                                let row = home_row(
                                    ui,
                                    icon,
                                    &entry.name,
                                    &entry.name,
                                    trailing,
                                    false,
                                    scale,
                                );
                                if row.pressed() {
                                    pressed_recent = true;
                                }
                                if crate::ui::components::activated(ui, &row) && event.is_none() {
                                    event = Some(HomeEvent::Jump(entry.clone()));
                                }
                            }
                            // 快速打开入口：最近区下方（紧随列表/空态，同 32 行距）。
                            let quick = home_row(
                                ui,
                                IconName::Search,
                                &quick_label,
                                &quick_aria,
                                shortcuts
                                    .quick_open
                                    .as_deref()
                                    .map(|hint| (hint, TrailingKind::Keycap)),
                                true,
                                scale,
                            );
                            if crate::ui::components::activated(ui, &quick) && event.is_none() {
                                event = Some(HomeEvent::Start(StartAction::QuickOpen));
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

/// 应用标识区：logo 44 + 应用名（20）+ 版本（11 灰）；左缘与分组题/图标槽同列（x=10）。
fn brand(ui: &mut Ui<'_>, ink: cpui::Color, muted: cpui::Color) {
    let version = env!("CARGO_PKG_VERSION");
    let version_text = t!("home-app-version", version = version).to_string();
    ui.row()
        .w_fill()
        .h(BRAND_HEIGHT)
        .items_center()
        .gap(BRAND_GAP)
        .pl(TEXT_INSET)
        .children(|ui| {
            if let Some(bitmap) = logo() {
                ui.image(bitmap).w(LOGO_SIZE).h(LOGO_SIZE);
            }
            ui.column().gap(0.).children(|ui| {
                ui.text(APP_NAME).text_size(TITLE_SIZE).text_color(ink);
                ui.text(&version_text)
                    .text_size(SMALL_SIZE)
                    .text_color(muted)
                    .mt(2.);
            });
        });
}

/// 分组标题（「开始」/「最近」）：高 28、左缘 x=10、11px 灰。
fn section_title(ui: &mut Ui<'_>, label: &str, muted: cpui::Color) {
    ui.row()
        .w_fill()
        .h(SECTION_HEIGHT)
        .items_center()
        .pl(TEXT_INSET)
        .children(|ui| {
            ui.text(label).text_size(SMALL_SIZE).text_color(muted);
        });
}

/// 最近组头：左侧「最近」11 灰；右侧「清空」有内容时显示（右缘 x=净宽−12）。
fn recent_header(
    ui: &mut Ui<'_>,
    title: &str,
    clear_label: &str,
    muted: cpui::Color,
    show_clear: bool,
    event: &mut Option<HomeEvent>,
) {
    let theme = ui.theme();
    let label = clear_label.to_owned();
    ui.row()
        .w_fill()
        .h(SECTION_HEIGHT)
        .items_center()
        .pl(TEXT_INSET)
        .pr(CLEAR_ROW_PAD)
        .children(|ui| {
            ui.text(title).text_size(SMALL_SIZE).text_color(muted);
            ui.spacer();
            if !show_clear {
                return;
            }
            let font = Font::ui(SMALL_SIZE);
            let text_w = ui.font_system().measure(font, &label);
            let clear = ui
                .canvas(text_w + 16., SECTION_HEIGHT)
                .aria_role(Role::Button)
                .aria_label(label.clone())
                .rounded(theme.radius_sm)
                .paint(move |p| {
                    let (w, h) = p.size();
                    let theme = *p.theme();
                    let lit = p.response().hovered() || p.response().pressed();
                    let color = if lit {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    };
                    let font = Font::ui(SMALL_SIZE);
                    let text_w = p.measure(font, &label);
                    p.text(font, ((w - text_w) / 2., (h - 15.) / 2.), &label, color);
                });
            if clear.clicked() && event.is_none() {
                *event = Some(HomeEvent::ClearRecent);
            }
        });
}

/// 主页列表行（动作行 / 最近行 / 快速打开入口共用）：行高 32、整行悬停高亮（圆角 4）；
/// 图标 16 居中于 x=18（矩形左缘 10）；文字左缘 x=36；快捷键胶囊高 20、内边距 7、底色
/// `secondary`、右缘 x=宽−6；最近路径紧随名称（间隔 10、11px 灰、剩余宽不足 40 则省略）。
#[allow(clippy::too_many_arguments)]
fn home_row(
    ui: &mut Ui<'_>,
    icon: IconName,
    label: &str,
    aria_label: &str,
    trailing: Option<(&str, TrailingKind)>,
    muted_label: bool,
    scale: f32,
) -> cpui::Response {
    let theme = ui.theme();
    let label_owned = label.to_owned();
    let aria_owned = aria_label.to_owned();
    let trailing_owned = trailing.map(|(text, kind)| (text.to_owned(), kind));
    let aria_desc = trailing_owned
        .as_ref()
        .map(|(text, _)| text.clone())
        .unwrap_or_default();
    ui.canvas(Sizing::FILL, ROW_HEIGHT)
        .aria_role(Role::Button)
        .aria_label(aria_owned)
        .aria_description(aria_desc)
        .rounded(theme.radius_sm)
        .focusable()
        .keys(&[cpui::Key::Enter, cpui::Key::Space])
        .paint(move |p| {
            let (w, h) = p.size();
            let theme = *p.theme();
            let lit = p.response().hovered() || p.response().pressed();
            let (hover_fill, press_fill) = row_fills(&theme);
            if lit {
                p.rounded(
                    Rect::new(0., 0., w, h),
                    theme.radius_sm,
                    if p.response().pressed() {
                        press_fill
                    } else {
                        hover_fill
                    },
                );
            }
            let icon_color = if lit {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            icons::paint(
                p,
                icon,
                Rect::new(TEXT_INSET, (h - ICON_MD) / 2., ICON_MD, ICON_MD),
                icon_color,
                scale,
            );
            let label_font = Font::ui(BODY_SIZE);
            let small_font = Font::ui(SMALL_SIZE);
            let label_color = if muted_label {
                if lit {
                    theme.foreground
                } else {
                    theme.muted_foreground
                }
            } else {
                theme.foreground
            };
            match trailing_owned.as_ref() {
                Some((location, TrailingKind::Path)) => {
                    let name_max = (w - ROW_RIGHT_PAD - ROW_TEXT_X).max(0.);
                    let name = truncate_text(p, label_font, &label_owned, name_max);
                    let name_w = p.measure(label_font, &name);
                    p.text(label_font, (ROW_TEXT_X, (h - 18.) / 2.), &name, label_color);
                    let path_x = ROW_TEXT_X + name_w + PATH_GAP;
                    let room = w - ROW_RIGHT_PAD - path_x;
                    if room > PATH_MIN_ROOM {
                        let path = truncate_text(p, small_font, location, room);
                        p.text(
                            small_font,
                            (path_x, (h - 15.) / 2.),
                            &path,
                            theme.muted_foreground,
                        );
                    }
                }
                Some((hint, TrailingKind::Keycap)) => {
                    let hint_w = p.measure(small_font, hint);
                    let chip_w = hint_w + KEYCAP_PAD_X * 2.;
                    let chip_x = (w - KEYCAP_RIGHT - chip_w).max(ROW_TEXT_X);
                    let chip_y = ((h - KEYCAP_HEIGHT) / 2.).round();
                    p.rounded(
                        Rect::new(chip_x, chip_y, chip_w, KEYCAP_HEIGHT),
                        theme.radius_sm,
                        theme.secondary,
                    );
                    p.text(
                        small_font,
                        (chip_x + KEYCAP_PAD_X, (h - 15.) / 2.),
                        hint,
                        theme.muted_foreground,
                    );
                    let label_max = (chip_x - KEYCAP_GAP - ROW_TEXT_X).max(0.);
                    let text = truncate_text(p, label_font, &label_owned, label_max);
                    p.text(label_font, (ROW_TEXT_X, (h - 18.) / 2.), &text, label_color);
                }
                None => {
                    let label_max = (w - ROW_RIGHT_PAD - ROW_TEXT_X).max(0.);
                    let text = truncate_text(p, label_font, &label_owned, label_max);
                    p.text(label_font, (ROW_TEXT_X, (h - 18.) / 2.), &text, label_color);
                }
            }
        })
}
