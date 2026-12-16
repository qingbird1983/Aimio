//! 自研侧栏树行：虚拟列表 + 自绘行（分组头、资料库条目、扫描树、空态）。
//!
//! 只自研行层：虚拟列表/滚动/右键菜单浮层/主题由 cpui 提供；每行是一个
//! 带无障碍 TreeItem 名称的 canvas，点击与右键语义按行类型分派。

use aimio_i18n::t;
use std::path::PathBuf;

use cpui::{Font, IconName, Rect, Sizing, Ui, accesskit::Role};

use crate::app::{ActiveSurface, App};
use crate::shell::menu::{self, MenuAction, MenuState, MenuTarget};
use crate::ui::tokens::{RADIUS_ITEM, row_fills};
use crate::workspace::Kind;
use crate::workspace::section::SectionId;
use crate::workspace::sidebar::model::{self, Row, RowKind};
use crate::workspace::sidebar::paint::{paint_chevron, truncate_text};

const ROW_DEPTH_INDENT: f32 = 16.;
const BASE_ICON_LEFT: f32 = 20.;

enum RowClick {
    Home,
    LibraryHeader { chevron: bool, plus: bool },
    Empty,
    Workspace(PathBuf),
    Entry { path: PathBuf, is_dir: bool },
}

struct PaintRow {
    label: String,
    truncated: bool,
    icon: Option<IconName>,
    depth: usize,
    chevron: Option<f32>,
    selected: bool,
    current_section: bool,
    plus: bool,
    empty: bool,
}

pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let rows = model::build_rows(
        &app.workspaces,
        &app.scanned,
        &app.expanded,
        app.library_expanded,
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
    let mut clicks: Vec<RowClick> = Vec::new();
    let mut actions: Vec<MenuAction> = Vec::new();

    let library_expanded = app.library_expanded;
    let list = ui
        .list(rows.len())
        .fill()
        .scrollbar_gutter()
        .row_key(|index| rows[index].key.clone());
    list.show(|ui, index| {
        let row = &rows[index];
        let paint = paint_row(
            row,
            &selected_path,
            content_selected,
            home_selected,
            library_overview_selected,
            library_current,
            library_expanded,
        );
        let label = paint.label.clone();
        let response = ui
            .canvas(Sizing::FILL, Sizing::FILL)
            .aria_role(Role::TreeItem)
            .aria_label(label)
            .paint(move |p| draw_row(p, paint));
        if response.clicked() {
            let pointer = ui.pointer();
            let rect = response.rect();
            let local_x = pointer.map(|(x, _)| x - rect.x);
            let plus_click = local_x.is_some_and(|x| x >= rect.w - 36.);
            let chevron_click = local_x.is_some_and(|x| x <= 20.);
            match &row.kind {
                RowKind::SectionHome => clicks.push(RowClick::Home),
                RowKind::SectionLibrary => clicks.push(RowClick::LibraryHeader {
                    chevron: chevron_click && !plus_click,
                    plus: plus_click,
                }),
                RowKind::LibraryEmpty => clicks.push(RowClick::Empty),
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
            ui.context_menu(&response).children(|ui| {
                crate::workspace::sidebar_row::menu_items(ui, &items, &mut actions, config);
            });
        }
    });

    for click in clicks {
        match click {
            RowClick::Home => app.enter_home(),
            RowClick::LibraryHeader { chevron, plus } => {
                if plus {
                    ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
                } else if chevron {
                    app.library_expanded = !app.library_expanded;
                } else {
                    app.enter_library_overview();
                }
            }
            RowClick::Empty => {
                ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
            }
            RowClick::Workspace(root) => activate(app, root, true),
            RowClick::Entry { path, is_dir } => activate(app, path, is_dir),
        }
    }
    for action in actions {
        app.menu_action(action, ui);
    }
}

fn paint_row(
    row: &Row,
    selected_path: &Option<PathBuf>,
    content_selected: bool,
    home_selected: bool,
    library_overview_selected: bool,
    library_current: bool,
    library_expanded: bool,
) -> PaintRow {
    match &row.kind {
        RowKind::SectionHome => PaintRow {
            label: SectionId::Home.title().to_owned(),
            truncated: false,
            icon: Some(SectionId::Home.icon()),
            depth: 0,
            chevron: None,
            selected: home_selected,
            current_section: home_selected,
            plus: false,
            empty: false,
        },
        RowKind::SectionLibrary => PaintRow {
            label: SectionId::Library.title().to_owned(),
            truncated: false,
            icon: Some(SectionId::Library.icon()),
            depth: 0,
            chevron: Some(if library_expanded { 1. } else { 0. }),
            selected: library_overview_selected,
            current_section: library_current,
            plus: true,
            empty: false,
        },
        RowKind::LibraryEmpty => PaintRow {
            label: t!("sidebar-library-empty").to_owned(),
            truncated: false,
            icon: None,
            depth: row.depth,
            chevron: None,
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
            icon: Some(IconName::Folder),
            depth: row.depth,
            chevron: Some(if *expanded { 1. } else { 0. }),
            selected: content_selected && selected_path.as_ref() == Some(root),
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
                IconName::Folder
            } else {
                IconName::FileText
            }),
            depth: row.depth,
            chevron: (*kind == Kind::Directory).then_some(if *expanded { 1. } else { 0. }),
            selected: content_selected && selected_path.as_ref() == Some(path),
            current_section: false,
            plus: false,
            empty: false,
        },
    }
}

fn draw_row(p: &mut cpui::Painter<'_>, row: PaintRow) {
    let (w, h) = p.size();
    let theme = *p.theme();
    let hovered = p.response().hovered();
    let (hover_fill, selected_fill) = row_fills(&theme);
    if row.selected || hovered {
        let fill = if row.selected {
            selected_fill
        } else {
            hover_fill
        };
        p.rounded(
            Rect::new(8., 1., (w - 16.).max(0.), (h - 2.).max(0.)),
            RADIUS_ITEM,
            fill,
        );
    }
    if row.empty {
        let font = Font::ui(theme.font_size_sm);
        let x = BASE_ICON_LEFT + row.depth as f32 * ROW_DEPTH_INDENT + 22.;
        let text = truncate_text(p, font, &row.label, (w - x - 18.).max(0.));
        p.text(
            font,
            (x, (h - theme.font_size_sm - 3.) / 2.),
            text,
            theme.muted_foreground,
        );
        return;
    }
    let icon_left = BASE_ICON_LEFT + row.depth as f32 * ROW_DEPTH_INDENT;
    if let Some(turn) = row.chevron {
        paint_chevron(p, (icon_left - 6., h / 2.), turn, theme.muted_foreground);
    }
    let icon_color = if row.selected || hovered || row.current_section {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    if let Some(icon) = row.icon {
        p.icon(
            icon,
            Rect::new(icon_left, (h - 16.) / 2., 16., 16.),
            icon_color,
        );
    }
    let label_font = Font::ui(theme.font_size);
    let label_x = icon_left + 16. + 6.;
    let reserve_right = if row.plus { 36. } else { 18. };
    let max_width = (w - reserve_right - label_x).max(0.);
    let suffix = if row.truncated {
        t!("workspace-scan-truncated")
    } else {
        ""
    };
    if row.plus && hovered {
        let plus_x = (w - 8. - 24. + 4.).max(0.);
        p.icon(
            IconName::Plus,
            Rect::new(plus_x, (h - 16.) / 2., 16., 16.),
            theme.muted_foreground,
        );
    }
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
        app.sidebar_selected = Some(path.clone());
        app.main_view = crate::app::MainView::Document;
        app.open_document(path);
    }
}
