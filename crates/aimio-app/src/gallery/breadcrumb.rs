//! 宫格 / 列表顶栏面包屑与返回转场锚点（自 `mod.rs` 拆出守 600 行，审计 28·13）。

use aimio_i18n::t;
use cpui::{IconName, Key, Sizing, Ui, accesskit::Role};

use crate::app::App;

use super::data::entries_under;
use super::{GRID_PAD_Y, ROW_PAD, grid_geometry, remember_access, sync_tree};

/// 宫格面包屑(顶栏):「资料库」段(回根视图,Q-187)+ 目录栈链,点某一级回到该目录。
pub(crate) fn breadcrumb(app: &mut App, ui: &mut Ui<'_>) {
    // 与顶栏「资料库」根视图标题同字号（font_size 13），面包屑段不另缩小。
    let size = ui.theme().font_size;
    if app.gallery_stack.is_empty() {
        ui.text(t!("settings-library")).text_size(size);
        return;
    }
    let theme = ui.theme();
    let (ink, muted, chevron) = (
        theme.foreground,
        theme.muted_foreground,
        theme.border_strong,
    );
    // 按可用宽度截断(与原版同一规则:≥1260 全显 / ≥900 两段 / 否则一段)。
    let sidebar = app.sidebar_visible(ui.window_size().0);
    let available = ui.window_size().0 - if sidebar { app.sidebar_width } else { 0. };
    let keep = if available >= 1260. {
        usize::MAX
    } else if available >= 900. {
        2
    } else {
        1
    };
    let start = app.gallery_stack.len().saturating_sub(keep);
    let last = app.gallery_stack.len() - 1;
    let mut back_to: Option<usize> = None;
    let mut back_to_roots = false;
    ui.row().gap(6.).items_center().children(|ui| {
        // 「资料库」段(Q-187):点回根视图(工作区卡片列表);Exit 转场旧画面回缩到
        // 根视图中该工作区的卡片(锚点见 [`roots_exit_anchor`])。
        let roots_key = "crumb-roots";
        let roots_hovered = crate::ui::components::hover_shown(ui, roots_key);
        let roots_color = if roots_hovered { ink } else { muted };
        let roots_label = t!("sidebar-section-library").to_string();
        let roots = ui
            .row()
            .children_with_response(|ui| {
                ui.text(roots_label.clone())
                    .text_size(size)
                    .text_color(roots_color)
                    .truncate();
                ui.column()
                    .absolute()
                    .left(0.)
                    .top(0.)
                    .w_fill()
                    .h_fill()
                    .children_with_response(|ui| {
                        ui.canvas(Sizing::FILL, Sizing::FILL)
                            .rounded(crate::ui::tokens::RADIUS_ROW)
                            .focusable()
                            .keys(&[Key::Enter, Key::Space])
                            .aria_role(Role::Link)
                            .aria_label(roots_label)
                            .paint(|_| {})
                    })
                    .0
            })
            .0;
        crate::ui::components::hover_commit(ui, roots_key, roots.hovered());
        if roots.pressed() {
            let root = app.gallery_stack.first().cloned();
            let anchor = root
                .as_deref()
                .map(|root| roots_exit_anchor(app, ui, root))
                .unwrap_or_else(|| main_center(app, ui));
            let view_key = crate::gallery::snapshot::view_key(app);
            crate::gallery::transition::press(
                app,
                view_key,
                crate::gallery::transition::Dir::Exit,
                anchor,
                crate::gallery::transition::Target::Live,
            );
        }
        if crate::ui::components::activated(ui, &roots) {
            back_to_roots = true;
        }
        crate::ui::icons::icon(
            ui,
            IconName::ChevronRight,
            crate::ui::tokens::ICON_SM,
            chevron,
        );
        if start > 0 {
            ui.text("…").muted().text_size(size);
            crate::ui::icons::icon(
                ui,
                IconName::ChevronRight,
                crate::ui::tokens::ICON_SM,
                chevron,
            );
        }
        // 预克隆 (index, label):循环体内要可变借 app(转场意图),不能悬着栈的迭代。
        let crumbs: Vec<(usize, String)> = app
            .gallery_stack
            .iter()
            .enumerate()
            .skip(start)
            .map(|(index, dir)| {
                let label = if index == 0 {
                    crate::workspace::root_label(dir)
                } else {
                    dir.file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("")
                        .to_owned()
                };
                (index, label)
            })
            .collect();
        for (index, label) in crumbs {
            if index > start {
                crate::ui::icons::icon(
                    ui,
                    IconName::ChevronRight,
                    crate::ui::tokens::ICON_SM,
                    chevron,
                );
            }
            if index == last {
                ui.text(label).text_size(size).text_color(ink).truncate();
            } else {
                // 与文档面包屑同款：无背景，悬停字体颜色加重（muted → ink），字号一致。
                let dir = app.gallery_stack[index].clone();
                let key = ("crumb", dir);
                let hovered = crate::ui::components::hover_shown(ui, &key);
                let color = if hovered { ink } else { muted };
                let label_text = label.clone();
                let back = ui
                    .row()
                    .children_with_response(|ui| {
                        ui.text(label).text_size(size).text_color(color).truncate();
                        ui.column()
                            .absolute()
                            .left(0.)
                            .top(0.)
                            .w_fill()
                            .h_fill()
                            .children_with_response(|ui| {
                                ui.canvas(Sizing::FILL, Sizing::FILL)
                                    .rounded(crate::ui::tokens::RADIUS_ROW)
                                    .focusable()
                                    .keys(&[Key::Enter, Key::Space])
                                    .aria_role(Role::Link)
                                    .aria_label(label_text)
                                    .paint(|_| {})
                            })
                            .0
                    })
                    .0;
                crate::ui::components::hover_commit(ui, &key, back.hovered());
                // 转场意图:按住面包屑登记返回(帧首先捕获子目录画面;§7.1)。
                // 锚点 = 目标目录中离开第一级的文件夹卡(plinth Exit 口径);
                // index < last 才有按钮,`index + 1` 必在栈内。
                if back.pressed() {
                    crate::workspace::filter::ensure_visible(app);
                    let anchor = exit_anchor(
                        app,
                        ui,
                        &app.gallery_stack[index],
                        &app.gallery_stack[index + 1],
                    );
                    let view_key = crate::gallery::snapshot::view_key(app);
                    crate::gallery::transition::press(
                        app,
                        view_key,
                        crate::gallery::transition::Dir::Exit,
                        anchor,
                        crate::gallery::transition::Target::Live,
                    );
                }
                if crate::ui::components::activated(ui, &back) {
                    back_to = Some(index);
                }
            }
        }
    });
    if let Some(index) = back_to {
        app.gallery_stack.truncate(index + 1);
        app.gallery_scroll_reset = true;
        if let Some(dir) = app.gallery_stack.last().cloned() {
            remember_access(app, &dir);
        }
        sync_tree(app);
        crate::gallery::transition::start(app);
    }
    if back_to_roots {
        // 回资料库根视图(Q-187):右栏切工作区卡片列表;栈保留(再进同一工作区可恢复)。
        app.enter_library_roots();
        app.main_view = crate::app::MainView::Gallery;
        crate::gallery::transition::start(app);
    }
}

/// 主区中心(锚点兜底;与 [`exit_anchor`] 的 fallback 同口径)。
fn main_center(app: &App, ui: &Ui<'_>) -> (f32, f32) {
    let (width, height) = ui.window_size();
    let rail = if app.sidebar_visible(width) {
        app.sidebar_width
    } else {
        0.
    };
    (
        rail + (width - rail) / 2.,
        crate::shell::title_bar::BAR_HEIGHT + (height - crate::shell::title_bar::BAR_HEIGHT) / 2.,
    )
}

/// 回根视图的 Exit 锚点:该工作区卡片在根视图网格中的中心(Q-187;定位不出回退
/// 主区中心)。几何与 [`super::render_roots`] 同一套常量,按滚动归零后的位置算。
pub(crate) fn roots_exit_anchor(app: &App, ui: &Ui<'_>, root: &std::path::Path) -> (f32, f32) {
    let (width, height) = ui.window_size();
    let rail = if app.sidebar_visible(width) {
        app.sidebar_width
    } else {
        0.
    };
    let fallback = main_center(app, ui);
    // 列表视图不做行锚点(Exit 回退主区中心)。
    if super::data::is_list(app) {
        return fallback;
    }
    // 锚点计算是低频动作(按住面包屑那一刻),直接装配一次,不依赖渲染缓存。
    // lookup 与真实渲染(`data::roots_entries`)同口径——「最近访问」排序下
    // accessed 参与排序,传 None 会得到标题序的假顺序,锚点指错卡片(审计 33·6)。
    let recent = crate::gallery::data::recent_map(app);
    let folder_accessed = &app.config.gallery.folder_accessed;
    let lookup = |path: &std::path::Path| {
        let key = aimio_config::folder_key(path);
        recent
            .get(&key)
            .or_else(|| folder_accessed.get(&key))
            .copied()
    };
    let entries = aimio_gallery::workspace_entries(
        &app.workspaces,
        &app.scanned,
        crate::gallery::data::roots_sort(app),
        &lookup,
    );
    let Some(index) = entries
        .iter()
        .position(|entry| aimio_gallery::same_path(&entry.path, root))
    else {
        return fallback;
    };
    let grid = grid_geometry((width - rail - ROW_PAD * 2.).max(160.), true);
    let x = rail + ROW_PAD + (index % grid.cols) as f32 * (grid.card_w + grid.gap);
    let y = crate::shell::title_bar::BAR_HEIGHT
        + GRID_PAD_Y
        + (index / grid.cols) as f32 * (grid.row_h + grid.gap);
    let bar = crate::shell::title_bar::BAR_HEIGHT;
    (
        (x + grid.card_w / 2.).clamp(rail + 24., (width - 24.).max(rail + 24.)),
        (y + grid.row_h / 2.).clamp(bar + 24., (height - 24.).max(bar + 24.)),
    )
}

/// 返回转场的锚点:目标目录 `parent` 中、离开的第一级目录 `folder` 的文件夹卡
/// 中心(窗口逻辑坐标;plinth Exit 口径——旧画面回缩到对应文件夹卡,而不是
/// 主区中心,「从外向内收回落进卡片」的方向感靠它)。定位不出(扫描未就绪 /
/// 卡不在列表)时回退主区中心。几何与 [`render`] 的网格同一套常量,按滚动
/// 归零后的位置算(返回后滚动本来就归零)。
pub(crate) fn exit_anchor(
    app: &App,
    ui: &Ui<'_>,
    parent: &std::path::Path,
    folder: &std::path::Path,
) -> (f32, f32) {
    let (width, height) = ui.window_size();
    let rail = if app.sidebar_visible(width) {
        app.sidebar_width
    } else {
        0.
    };
    let fallback = (
        rail + (width - rail) / 2.,
        crate::shell::title_bar::BAR_HEIGHT + (height - crate::shell::title_bar::BAR_HEIGHT) / 2.,
    );
    // 列表视图不做行锚点（Exit 回退主区中心）。
    if super::data::is_list(app) {
        return fallback;
    }
    let Some(entries) = entries_under(app, parent) else {
        return fallback;
    };
    let Some(index) = entries
        .iter()
        .position(|entry| super::data::same_path(&entry.path, folder))
    else {
        return fallback;
    };
    let has_folders = entries
        .iter()
        .any(|entry| matches!(entry.kind, crate::workspace::Kind::Directory));
    let grid = grid_geometry((width - rail - ROW_PAD * 2.).max(160.), has_folders);
    let col = (index % grid.cols) as f32;
    let row = (index / grid.cols) as f32;
    let x = rail + ROW_PAD + col * (grid.card_w + grid.gap);
    let y = crate::shell::title_bar::BAR_HEIGHT + GRID_PAD_Y + row * (grid.row_h + grid.gap);
    // clamp 到主区 24px 边距内(plinth 口径),滚动 / 窄窗时不至于锚出窗口。
    let bar = crate::shell::title_bar::BAR_HEIGHT;
    (
        (x + grid.card_w / 2.).clamp(rail + 24., (width - 24.).max(rail + 24.)),
        (y + grid.row_h / 2.).clamp(bar + 24., (height - 24.).max(bar + 24.)),
    )
}
