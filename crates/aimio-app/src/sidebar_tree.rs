//! 文件树:整块自绘(参照 plinth 的行绘制 + 指针命中)。
//!
//! 只有可见行被绘制;悬停行由指针与上一帧画布矩形算出(当前帧生效);
//! 行尾「…」「+」打开的是状态驱动的上下文菜单,鼠标移进菜单不会消失。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use cpui::{Font, IconName, Rect, Sizing, Ui};

use crate::app::App;
use crate::menu::{self, MenuAction, MenuTarget};
use crate::tokens::row_fills;
use crate::workspace::{Entry, Kind};

/// 每级缩进、行左/右留白、图标与行尾按钮的尺寸。
const INDENT: f32 = 14.;
const PAD: f32 = 4.;
const ICON: f32 = 18.;
const BUTTON: f32 = 24.;
/// 折叠三角(自绘细线,随展开进度旋转):线宽与半长。
const CHEVRON_WIDTH: f32 = 1.2;
const CHEVRON_RADIUS: f32 = 3.2;

/// 一行树项(只带绘制/点击需要的字段,不复制子树)。
struct TreeRow {
    path: PathBuf,
    name: String,
    depth: usize,
    dir: bool,
    open: bool,
}

/// 展开后的可见行:每个工作区根 + 已展开目录的子项。
fn visible_rows(app: &App) -> Vec<TreeRow> {
    fn walk(entries: &[Entry], depth: usize, expanded: &BTreeSet<PathBuf>, out: &mut Vec<TreeRow>) {
        for entry in entries {
            let dir = entry.kind == Kind::Directory;
            let open = dir && expanded.contains(&entry.path);
            out.push(TreeRow {
                path: entry.path.clone(),
                name: entry.name.clone(),
                depth,
                dir,
                open,
            });
            if open {
                walk(&entry.children, depth + 1, expanded, out);
            }
        }
    }
    let mut rows = Vec::new();
    for root in &app.workspaces {
        let open = app.expanded.contains(root);
        rows.push(TreeRow {
            path: root.clone(),
            name: root_label(root),
            depth: 0,
            dir: true,
            open,
        });
        if open && let Some((_, entries)) = app.scanned.iter().find(|(dir, _)| dir == root) {
            walk(entries, 1, &app.expanded, &mut rows);
        }
    }
    rows
}

fn root_label(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string())
}

fn target_for(app: &App, path: &Path) -> MenuTarget {
    if app.workspaces.iter().any(|root| root == path) {
        MenuTarget::Workspace(path.to_path_buf())
    } else if path.is_dir() {
        MenuTarget::Folder(path.to_path_buf())
    } else {
        MenuTarget::Document(path.to_path_buf())
    }
}

/// 文件树:滚动容器里一块高为「行数 × 行高」的画布。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let rows = visible_rows(app);
    let locale = app.locale;
    let files = aimio_i18n::tr(locale, aimio_i18n::Text::SidebarFiles);
    let menu_state = menu::MenuState {
        dir_count: app.dir_count(),
    };
    let row_height = ui.theme().row_height;
    let (hover_fill, selected_fill) = row_fills(&ui.theme());
    let (ink, muted, faint, font_size) = {
        let theme = ui.theme();
        (
            theme.foreground,
            theme.muted_foreground,
            theme.muted,
            theme.font_size,
        )
    };
    let selected = app.sidebar_selected.clone();
    let menu_path = app.tree_menu.clone();
    // 折叠三角随展开进度转动:收起 0(指向右) → 展开 90°(指向下)。
    let angles: Vec<f32> = rows
        .iter()
        .map(|row| {
            if row.dir {
                crate::motion::fold(ui, ("tree-chevron", &row.path), row.open)
                    * std::f32::consts::FRAC_PI_2
            } else {
                0.
            }
        })
        .collect();
    let height = (rows.len() as f32 * row_height).max(1.);
    // 悬停用上一帧的画布矩形 + 当前指针,本帧就画出来(不必等下一帧)。
    let rect = app.tree_rect;
    let pointer = ui.pointer();
    let row_at = |at: (f32, f32)| -> Option<usize> {
        let (rx, ry, rw, _) = rect?;
        if at.0 < rx || at.0 > rx + rw {
            return None;
        }
        let y = at.1 - ry;
        if y < 0. || y >= height {
            return None;
        }
        Some((y / row_height) as usize)
    };
    let hover_path = pointer
        .and_then(row_at)
        .map(|index| rows[index].path.clone());
    let canvas = ui.scroll().w_fill().h_fill().children(|ui| {
        ui.canvas(Sizing::FILL, height)
            .aria_label(files)
            .paint(|p| {
                let font = Font::ui(font_size);
                let width = p.size().0;
                for (index, row) in rows.iter().enumerate() {
                    let y = index as f32 * row_height;
                    let hovered = hover_path.as_deref() == Some(row.path.as_path());
                    let is_selected = selected.as_deref() == Some(row.path.as_path());
                    let in_menu = menu_path.as_deref() == Some(row.path.as_path());
                    let lit = hovered || is_selected;
                    let color = if lit { ink } else { muted };
                    let pill = Rect::new(PAD, y + 1., (width - PAD * 2.).max(0.), row_height - 2.);
                    if is_selected {
                        p.rounded(pill, 9., selected_fill);
                    } else if hovered {
                        p.rounded(pill, 9., hover_fill);
                    }
                    let cy = y + row_height / 2.;
                    let x = PAD + 6. + INDENT * row.depth as f32;
                    if row.dir {
                        if hovered || in_menu {
                            // 悬停时文件夹原位换成细线三角,按展开进度转动。
                            chevron(p, (x + ICON / 2., cy), angles[index], faint);
                        } else {
                            let icon = if row.open {
                                IconName::FolderOpen
                            } else {
                                IconName::Folder
                            };
                            p.icon(icon, Rect::new(x, cy - ICON / 2., ICON, ICON), color);
                        }
                    } else {
                        p.icon(
                            IconName::FileText,
                            Rect::new(x, cy - ICON / 2., ICON, ICON),
                            color,
                        );
                    }
                    // 行尾「…」「+」悬停出现;菜单打开时该行保持显示。
                    let buttons = if hovered || in_menu {
                        if row.dir { 2. } else { 1. }
                    } else {
                        0.
                    };
                    let right = width - PAD;
                    let text_x = x + ICON + 4.;
                    let text_right = right - BUTTON * buttons;
                    let name = ellipsize(p, font, &row.name, (text_right - text_x).max(0.));
                    p.text(font, (text_x, cy - font_size * 0.6), name, color);
                    if buttons > 0. {
                        let dots = right - BUTTON * 1.5;
                        p.icon(
                            IconName::More,
                            Rect::new(dots - 8., cy - 8., 16., 16.),
                            faint,
                        );
                        if row.dir {
                            let plus = right - BUTTON / 2.;
                            p.icon(
                                IconName::Plus,
                                Rect::new(plus - 8., cy - 8., 16., 16.),
                                faint,
                            );
                        }
                    }
                }
            })
    });
    let placed = canvas.rect();
    app.tree_rect = Some((placed.x, placed.y, placed.w, placed.h));

    if canvas.clicked()
        && let Some(at) = pointer
        && let Some(index) = row_at(at)
    {
        let row = &rows[index];
        let local_x = at.0 - placed.x;
        let on_dots = local_x >= placed.w - PAD - BUTTON * 2. && local_x < placed.w - PAD - BUTTON;
        let on_plus = row.dir && local_x >= placed.w - PAD - BUTTON;
        if on_dots || on_plus {
            app.tree_menu = Some(row.path.clone());
            app.tree_menu_new = on_plus;
            ui.open_context_menu_at(&canvas, (at.0, at.1 + 2.));
        } else {
            activate(app, row);
        }
    }
    if canvas.secondary_clicked() {
        app.tree_menu = pointer
            .and_then(row_at)
            .map(|index| rows[index].path.clone());
        app.tree_menu_new = false;
    }

    // 行菜单:同一份数据由右键、行尾「…」「+」共用;关闭后清掉目标。
    if let Some(path) = app.tree_menu.clone() {
        let target = target_for(app, &path);
        let mut items = menu::menu_items(&target, &menu_state);
        if app.tree_menu_new {
            items.retain(|item| {
                matches!(
                    item.action,
                    MenuAction::NewDocument(_) | MenuAction::NewFolder(_)
                )
            });
        }
        let mut actions: Vec<MenuAction> = Vec::new();
        let open = ui
            .context_menu(&canvas)
            .children(|ui| crate::sidebar_row::menu_items(ui, &items, &mut actions, locale));
        if open.is_none() {
            app.tree_menu = None;
        }
        for action in actions {
            app.menu_action(action, ui);
        }
    }
}

/// 点击一行:目录进宫格并展开 / 再点收叠;文件打开文档。
fn activate(app: &mut App, row: &TreeRow) {
    let (path, dir, was_open) = (row.path.clone(), row.dir, row.open);
    if row.depth == 0 {
        app.active_workspace = Some(path.clone());
    } else if let Some(root) = app
        .workspaces
        .iter()
        .filter(|root| path.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
    {
        app.active_workspace = Some(root.clone());
    }
    if dir {
        crate::gallery::open(app, path.clone());
        if was_open {
            app.expanded.remove(&path);
        }
    } else {
        app.sidebar_selected = Some(path.clone());
        app.open_document(path);
    }
}

/// 折叠三角:基础形状指向右,`angle` 顺时针旋转(90° 指向下)。
fn chevron(p: &mut cpui::Painter<'_>, center: (f32, f32), angle: f32, color: cpui::Color) {
    let (sin, cos) = angle.sin_cos();
    let rotate = |x: f32, y: f32| (center.0 + x * cos - y * sin, center.1 + x * sin + y * cos);
    let a = rotate(-CHEVRON_RADIUS, -CHEVRON_RADIUS);
    let b = rotate(CHEVRON_RADIUS, 0.);
    let c = rotate(-CHEVRON_RADIUS, CHEVRON_RADIUS);
    p.line(a, b, CHEVRON_WIDTH, color);
    p.line(b, c, CHEVRON_WIDTH, color);
}

/// 名称超出可用宽度时按字符截断并加省略号。
fn ellipsize(p: &cpui::Painter<'_>, font: Font, text: &str, max: f32) -> String {
    if max <= 0. || p.measure(font, text) <= max {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut next = out.clone();
        next.push(ch);
        next.push('…');
        if p.measure(font, &next) > max {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}
