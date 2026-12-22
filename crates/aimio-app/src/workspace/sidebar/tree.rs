//! 自研侧栏树行：虚拟列表 + 自绘行（分组头、资料库条目、扫描树、空态）。
//!
//! 只自研行层：虚拟列表/滚动/右键菜单浮层/主题由 cpui 提供；每行是一个
//! 带无障碍 TreeItem 名称的 canvas，点击与右键语义按行类型分派。

use aimio_i18n::t;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use cpui::{Font, IconName, Rect, Sizing, Ui, accesskit::Role};

use crate::app::{ActiveSurface, App};
use crate::shell::menu::{self, MenuAction, MenuState, MenuTarget};
use crate::ui::motion::Presence;
use crate::ui::tokens::{NAV_GAP, NAV_PAD_INNER, NAV_PAD_X, nav_fill, nav_icon_slot};
use crate::workspace::Kind;
use crate::workspace::section::{self, SectionId};
use crate::workspace::sidebar::model::{self, Row, RowKind};
use crate::workspace::sidebar::paint::{paint_chevron, truncate_text};

const ROW_DEPTH_INDENT: f32 = 16.;
/// 首列内容左缘 = 高亮左缘 14 + 内边距 8(与设置页左导航同列)。
const NAV_ICON_LEFT: f32 = NAV_PAD_X + NAV_PAD_INNER;
const NAV_RIGHT_INSET: f32 = NAV_PAD_X + NAV_PAD_INNER;
/// 行尾 `+` 点击热区宽度(从右缘算起,覆盖 24 图标盒与右侧内边距)。
const PLUS_HIT_FROM_RIGHT: f32 = NAV_RIGHT_INSET + 24.;
/// 侧栏展开/折叠进度状态（按路径持久化在 ui.local）。
const FOLD_KEY: &str = "sidebar-fold";

/// 缩进档位：顶部「资料库」分组（depth 0）与二级目录/资料库（depth 1）不缩进，
/// 三级（depth 2）起每级 +16。
fn level_shift(depth: usize) -> usize {
    depth.saturating_sub(1)
}

fn slot_left(depth: usize) -> f32 {
    NAV_ICON_LEFT + level_shift(depth) as f32 * ROW_DEPTH_INDENT
}

/// 展开目录的发丝竖线：淡蓝主色低透明度，叠在悬停/选中高亮上仍连续可辨；比图标槽中线左偏 1px。
fn guide_x(depth: usize, icon_slot: f32) -> f32 {
    slot_left(depth) + icon_slot / 2. - 1.
}

fn guide_color(theme: &cpui::Theme, alpha: f32) -> cpui::Color {
    let base = if theme.is_dark() { 0.34 } else { 0.24 };
    theme.accent.alpha(base * alpha.clamp(0., 1.))
}

enum RowClick {
    Home,
    LibraryHeader,
    AddFolder,
    Empty,
    FormatEmpty,
    Workspace(PathBuf),
    Entry { path: PathBuf, is_dir: bool },
}

struct PaintContext<'a> {
    shown: &'a HashMap<PathBuf, f32>,
    selected_path: &'a Option<PathBuf>,
    content_selected: bool,
    home_selected: bool,
    library_overview_selected: bool,
    library_current: bool,
    library_turn: f32,
}

struct PaintRow {
    label: String,
    truncated: bool,
    icon: Option<IconName>,
    depth: usize,
    /// 顶级分组（资料库）固定的左侧箭头。
    leading_chevron: Option<f32>,
    /// 一级资料库 / 目录：常态显示 icon，悬停换成旋转 turn 的三角。
    merge_turn: Option<f32>,
    /// 祖先展开的二级及更深目录：(depth, 展开进度)，画左侧发丝竖线。
    guides: Vec<(usize, f32)>,
    selected: bool,
    current_section: bool,
    plus: bool,
    empty: bool,
}

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let now = ui.elapsed();
    let motion = ui.theme().motion;
    let reduced = app.config.reduce_motion;
    let expanded_target = app.expanded.clone();
    let (shown, fold_animating) =
        ui.local_mut(FOLD_KEY, HashMap::<PathBuf, Presence>::new, |states| {
            let mut animating = false;
            let mut shown = HashMap::new();
            for path in &expanded_target {
                let state = states.entry(path.clone()).or_default();
                let value = state.update(now, motion, reduced, true);
                animating |= value.animating;
                shown.insert(path.clone(), value.share);
            }
            for (path, state) in states.iter_mut() {
                if expanded_target.contains(path) {
                    continue;
                }
                let value = state.update(now, motion, reduced, false);
                animating |= value.animating;
                if value.share > 0.001 {
                    shown.insert(path.clone(), value.share);
                }
            }
            (shown, animating)
        });
    if fold_animating {
        ui.request_repaint();
    }
    let library = ui.local_mut("sidebar-library-fold", Presence::default, |state| {
        state.update(now, motion, reduced, app.library_expanded)
    });
    if library.animating {
        ui.request_repaint();
    }
    crate::workspace::filter::ensure_visible(app);
    let formats_empty = app.config.display.library.formats.is_empty();
    let rows = model::build_rows(
        &app.workspaces,
        &app.visibility.visible,
        &app.expanded,
        app.library_expanded,
        library.share,
        &shown,
        formats_empty,
    );
    let surface = app.active_surface();
    let home_selected = surface == ActiveSurface::Home;
    let library_overview_selected = surface == ActiveSurface::LibraryOverview;
    let library_current = matches!(
        surface,
        ActiveSurface::LibraryOverview | ActiveSurface::LibraryContent
    );
    let content_selected = surface == ActiveSurface::LibraryContent;
    let selected_path = app.sidebar_selected.clone();
    let menu_state = MenuState {
        dir_count: app.dir_count(),
    };
    let config = &app.config;
    let menus = &mut app.menu;
    let add_hint =
        crate::shell::shortcuts::tooltip(config, "add_folder", t!("workspace-add-folder"));
    let mut clicks: Vec<RowClick> = Vec::new();
    let mut actions: Vec<MenuAction> = Vec::new();
    let mut pressed_nav: Option<bool> = None;

    let paint_ctx = PaintContext {
        shown: &shown,
        selected_path: &selected_path,
        content_selected,
        home_selected,
        library_overview_selected,
        library_current,
        library_turn: library.share,
    };
    let row_height = ui.theme().row_height;
    // 不预留额外滚动条槽:高亮左右各留 NAV_PAD_X(14) 已把滚动条让在右侧留白里,
    // 与设置页左导航同口径(高亮不被槽挤窄)。行高随展开/折叠进度伸缩（estimated 行高）。
    let list = ui
        .list(rows.len())
        .estimated_row_height(row_height)
        .fill()
        .row_key(|index| rows[index].key.clone());
    list.show(|ui, index| {
        let row = &rows[index];
        let row_h = (row_height * row.scale).clamp(0., row_height);
        let paint = paint_row(row, &paint_ctx);
        let label = paint.label.clone();
        let is_library = matches!(&row.kind, RowKind::SectionLibrary);
        let (response, _) = ui
            .column()
            .w_fill()
            .h(row_h)
            .overflow_hidden()
            .children_with_response(|ui| {
                let scale = ui.scale_factor();
                let response = ui
                    .canvas(Sizing::FILL, Sizing::FILL)
                    .aria_role(Role::TreeItem)
                    .aria_label(label)
                    .paint(move |p| draw_row(p, paint, row_height, scale));
                if is_library {
                    ui.column()
                        .absolute()
                        .right(NAV_RIGHT_INSET)
                        .top((row_height - 24.) / 2.)
                        .w(24.)
                        .h(24.)
                        .children(|ui| {
                            if crate::ui::components::icon_button(ui, IconName::Plus, &add_hint)
                                .clicked()
                            {
                                clicks.push(RowClick::AddFolder);
                            }
                        });
                }
                response
            });
        let pointer = ui.pointer();
        let rect = response.rect();
        let local_x = pointer.map(|(x, _)| x - rect.x);
        // 资料库行尾的 + 由独立按钮处理（悬停气泡/点击打开文件夹），行按下/点击不重复触发。
        let on_plus = is_library && local_x.is_some_and(|x| x >= rect.w - PLUS_HIT_FROM_RIGHT);
        if !on_plus && response.pressed() {
            // 按下登记转场意图（帧首 poll 捕获旧画面）；点击导航后 start。
            let snapshotable = match &row.kind {
                RowKind::SectionHome => (surface != ActiveSurface::Home).then_some(true),
                RowKind::SectionLibrary => {
                    (surface != ActiveSurface::LibraryOverview).then_some(true)
                }
                RowKind::Workspace { .. } => Some(true),
                RowKind::Entry { kind, .. } => Some(*kind == Kind::Directory),
                RowKind::LibraryEmpty | RowKind::LibraryFormatEmpty => None,
            };
            if let Some(snapshotable) = snapshotable {
                pressed_nav = Some(snapshotable);
            }
        }
        if !on_plus && response.clicked() {
            match &row.kind {
                RowKind::SectionHome => clicks.push(RowClick::Home),
                RowKind::SectionLibrary => clicks.push(RowClick::LibraryHeader),
                RowKind::LibraryEmpty => clicks.push(RowClick::Empty),
                RowKind::LibraryFormatEmpty => clicks.push(RowClick::FormatEmpty),
                RowKind::Workspace { root, .. } => clicks.push(RowClick::Workspace(root.clone())),
                RowKind::Entry { path, kind, .. } => clicks.push(RowClick::Entry {
                    path: path.clone(),
                    is_dir: *kind == Kind::Directory,
                }),
            }
        }
        let target = match &row.kind {
            RowKind::Workspace { root, .. } => Some(MenuTarget::Workspace(root.clone())),
            RowKind::Entry { path, kind, .. } => Some(if *kind == Kind::Directory {
                MenuTarget::Folder(path.clone())
            } else {
                MenuTarget::Document(path.clone())
            }),
            _ => None,
        };
        if let Some(target) = target {
            let items = menu::menu_items(&target, &menu_state);
            if let Some(action) = crate::ui::menu_system::context(ui, menus, &response, |m| {
                crate::shell::menu::fill_entries(m, &items, config);
            }) {
                actions.push(action);
            }
        }
    });
    if let Some(snapshotable) = pressed_nav {
        crate::gallery::snapshot::press_nav(
            app,
            ui,
            crate::gallery::transition::Dir::Switch,
            snapshotable,
        );
    }
    // 可见的可展开行登记进进度表（初始为收起），点击展开时才有 0 → 1 的过渡。
    ui.local_mut(FOLD_KEY, HashMap::<PathBuf, Presence>::new, |states| {
        for row in &rows {
            let path = match &row.kind {
                RowKind::Workspace { root, .. } => Some(root),
                RowKind::Entry {
                    path,
                    kind: Kind::Directory,
                    ..
                } => Some(path),
                _ => None,
            };
            if let Some(path) = path
                && !states.contains_key(path)
            {
                let mut presence = Presence::default();
                presence.update(now, motion, reduced, expanded_target.contains(path));
                states.insert(path.clone(), presence);
            }
        }
    });

    for click in clicks {
        match click {
            RowClick::Home => {
                app.enter_home();
                crate::gallery::transition::start(app);
            }
            RowClick::LibraryHeader => {
                if app.active_surface() == ActiveSurface::LibraryOverview {
                    app.library_expanded = !app.library_expanded;
                } else {
                    app.enter_library_overview();
                    crate::gallery::transition::start(app);
                }
            }
            RowClick::AddFolder | RowClick::Empty => {
                app.dialogs.open(
                    ui,
                    crate::shell::dialogs::FileAction::AddFolder,
                    crate::shell::dialogs::FileRequest::Folder,
                );
            }
            RowClick::FormatEmpty => {
                app.open_settings();
                app.settings_section = crate::settings::Section::Display;
            }
            RowClick::Workspace(root) => activate(app, root, true),
            RowClick::Entry { path, is_dir } => activate(app, path, is_dir),
        }
    }
    for action in actions {
        app.menu_action(action, ui);
    }
}

fn turn_of(shown: &HashMap<PathBuf, f32>, path: &Path, expanded: bool) -> f32 {
    shown
        .get(path)
        .copied()
        .unwrap_or(if expanded { 1. } else { 0. })
        .clamp(0., 1.)
}

fn paint_row(row: &Row, ctx: &PaintContext<'_>) -> PaintRow {
    match &row.kind {
        RowKind::SectionHome => PaintRow {
            label: section::title(SectionId::Home).to_owned(),
            truncated: false,
            icon: Some(section::icon(SectionId::Home)),
            depth: 0,
            leading_chevron: None,
            merge_turn: None,
            guides: row.guides.clone(),
            selected: ctx.home_selected,
            current_section: ctx.home_selected,
            plus: false,
            empty: false,
        },
        RowKind::SectionLibrary => PaintRow {
            label: section::title(SectionId::Library).to_owned(),
            truncated: false,
            icon: Some(IconName::ShoppingBag),
            depth: 0,
            leading_chevron: None,
            merge_turn: Some(ctx.library_turn),
            guides: row.guides.clone(),
            selected: ctx.library_overview_selected,
            current_section: ctx.library_current,
            plus: true,
            empty: false,
        },
        RowKind::LibraryEmpty => PaintRow {
            label: t!("sidebar-library-empty").to_owned(),
            truncated: false,
            icon: None,
            depth: row.depth,
            leading_chevron: None,
            merge_turn: None,
            guides: row.guides.clone(),
            selected: false,
            current_section: false,
            plus: false,
            empty: true,
        },
        RowKind::LibraryFormatEmpty => PaintRow {
            label: t!("sidebar-library-formats-empty").to_owned(),
            truncated: false,
            icon: None,
            depth: row.depth,
            leading_chevron: None,
            merge_turn: None,
            guides: row.guides.clone(),
            selected: false,
            current_section: false,
            plus: false,
            empty: true,
        },
        RowKind::Workspace {
            root,
            label,
            expanded,
            truncated,
        } => PaintRow {
            label: label.clone(),
            truncated: *truncated,
            icon: Some(if *expanded {
                IconName::FolderOpen
            } else {
                IconName::Folder
            }),
            depth: row.depth,
            leading_chevron: None,
            merge_turn: Some(turn_of(ctx.shown, root, *expanded)),
            guides: row.guides.clone(),
            selected: ctx.content_selected && ctx.selected_path.as_ref() == Some(root),
            current_section: false,
            plus: false,
            empty: false,
        },
        RowKind::Entry {
            path,
            name,
            kind,
            expanded,
        } => PaintRow {
            label: name.clone(),
            truncated: false,
            icon: Some(if *kind == Kind::Directory {
                if *expanded {
                    IconName::FolderOpen
                } else {
                    IconName::Folder
                }
            } else {
                IconName::FileText
            }),
            depth: row.depth,
            leading_chevron: None,
            merge_turn: (*kind == Kind::Directory).then(|| turn_of(ctx.shown, path, *expanded)),
            guides: row.guides.clone(),
            selected: ctx.content_selected && ctx.selected_path.as_ref() == Some(path),
            current_section: false,
            plus: false,
            empty: false,
        },
    }
}

fn draw_row(p: &mut cpui::Painter<'_>, row: PaintRow, full_height: f32, scale: f32) {
    // 行高由外层裁剪容器控制（展开/折叠动画）；内容按完整行高布局，从顶部露出。
    let w = p.size().0;
    let h = full_height;
    let theme = *p.theme();
    let hovered = p.response().hovered();
    // 高亮与设置页左导航同口径:左右各 14、内高 28(上下各 1)、圆角 radius_sm,
    // 悬停 = 前景 0.036,选中 = 前景 0.072(亮暗一致)。
    if row.selected || hovered {
        let lit = if row.selected { 1. } else { 0.5 };
        p.rounded(
            Rect::new(
                NAV_PAD_X,
                1.,
                (w - NAV_PAD_X * 2.).max(0.),
                (h - 2.).max(0.),
            ),
            theme.radius_sm,
            nav_fill(&theme, lit),
        );
    }
    let icon_slot = nav_icon_slot(&theme);
    // 展开目录左侧的发丝竖线画在高亮之后（悬停/选中底不会盖断它）：祖先连续画满行高；
    // 父行自己不顶到图标下方，只从高亮盒下边接到行底，子行线从行顶接上。
    for &(depth, alpha) in &row.guides {
        let x = guide_x(depth, icon_slot);
        p.rect(Rect::new(x, 0., 1., h), guide_color(&theme, alpha));
    }
    if row.depth >= 1
        && let Some(turn) = row.merge_turn
        && turn > 0.001
    {
        let x = guide_x(row.depth, icon_slot);
        let top = (h - 1.).max(0.);
        p.rect(
            Rect::new(x, top, 1., (h - top).max(0.)),
            guide_color(&theme, turn),
        );
    }
    if row.empty {
        let font = Font::ui(theme.font_size_sm);
        let icon_left = slot_left(row.depth);
        let x = icon_left + icon_slot + NAV_GAP;
        let text = truncate_text(p, font, &row.label, (w - x - NAV_RIGHT_INSET).max(0.));
        p.text(
            font,
            (x, (h - theme.font_size_sm - 3.) / 2.),
            text,
            theme.muted_foreground,
        );
        return;
    }
    let icon_left = slot_left(row.depth);
    let icon_color = if row.selected || hovered || row.current_section {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    if let Some(turn) = row.leading_chevron {
        paint_chevron(p, (icon_left - 6., h / 2.), turn, icon_color);
    }
    if let Some(turn) = row.merge_turn {
        if hovered {
            paint_chevron(p, (icon_left + icon_slot / 2., h / 2.), turn, icon_color);
        } else if let Some(icon) = row.icon {
            crate::ui::icons::paint(
                p,
                icon,
                Rect::new(icon_left, (h - icon_slot) / 2., icon_slot, icon_slot),
                icon_color,
                scale,
            );
        }
    } else if let Some(icon) = row.icon {
        crate::ui::icons::paint(
            p,
            icon,
            Rect::new(icon_left, (h - icon_slot) / 2., icon_slot, icon_slot),
            icon_color,
            scale,
        );
    }
    let label_font = Font::ui(theme.font_size);
    let label_x = icon_left + icon_slot + NAV_GAP;
    let reserve_right = if row.plus {
        NAV_RIGHT_INSET + 24. + NAV_GAP
    } else {
        NAV_RIGHT_INSET
    };
    let max_width = (w - reserve_right - label_x).max(0.);
    let suffix = if row.truncated {
        t!("workspace-scan-truncated")
    } else {
        ""
    };
    let label_y = (h - theme.font_size - 3.) / 2.;
    if suffix.is_empty() {
        let text = truncate_text(p, label_font, &row.label, max_width);
        p.text(label_font, (label_x, label_y), text, theme.foreground);
    } else {
        let suffix_font = Font::ui(theme.font_size_sm);
        let suffix_w = p.measure(suffix_font, suffix);
        let label_max = (max_width - suffix_w - 2.).max(0.);
        let text = truncate_text(p, label_font, &row.label, label_max);
        let drawn_w = p.measure(label_font, &text);
        p.text(label_font, (label_x, label_y), &text, theme.foreground);
        p.text(
            suffix_font,
            (label_x + drawn_w + 2., (h - theme.font_size_sm - 3.) / 2.),
            suffix,
            theme.muted_foreground,
        );
    }
}

/// 单击一行：目录选中并展开 / 再点收起（不靠双击），文件打开文档（沿用旧语义）。
fn activate(app: &mut App, path: PathBuf, is_dir: bool) {
    app.enter_library_content();
    let was_open = app.expanded.contains(&path);
    let is_root = app.workspaces.iter().any(|root| root == &path);
    let was_active = app.active_workspace.as_deref() == Some(path.as_path());
    if let Some(root) = app
        .workspaces
        .iter()
        .filter(|root| path.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
    {
        app.active_workspace = Some(root.clone());
    }
    if is_dir {
        crate::gallery::open(app, path.clone());
        if is_root {
            // 手风琴：点资料库条目时，其它条目的展开项一起收起。
            let workspaces = app.workspaces.clone();
            app.expanded.retain(|open| {
                !workspaces
                    .iter()
                    .any(|root| root != &path && open.starts_with(root))
            });
        }
        if is_root && !was_active {
            app.expanded.insert(path);
        } else if was_open {
            app.expanded.remove(&path);
        } else {
            app.expanded.insert(path);
        }
    } else {
        let same = app.active_surface() == ActiveSurface::LibraryContent
            && app.main_view == crate::app::MainView::Document
            && app.document_path.as_deref() == Some(path.as_path());
        app.sidebar_selected = Some(path.clone());
        app.main_view = crate::app::MainView::Document;
        app.open_document(path);
        // 未保存确认挂起时直切，避免旧画面盖住确认框；同一篇文档不重播转场。
        if !same && app.unsaved.is_none() {
            crate::gallery::transition::start(app);
        }
    }
}

#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;
