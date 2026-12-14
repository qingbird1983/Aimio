//! 文件夹侧栏:当前工作区树 + 其他工作区根行、添加工作区、底部设置入口。
//!
//! 结构对齐原版实物(briefs/111):侧栏占满窗口高度、自带头部;顶部右侧两个图标
//! (添加文件夹 / 收起);下面是当前工作区行(高亮、∨)+ 其内容树(缩进一级),
//! 其他工作区以根行列在内容之后(点行切换);底部齿轮「设置」。
//!
//! 扫描规则在 [`crate::workspace::scan`](纯逻辑迁自原版);后台扫描用
//! `std::thread` + `mpsc`(cpui 官方后台模式),代次丢弃过期结果。

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use aimio_i18n::Text;
use cpui::IconName;

use crate::app::{App, MainView};
use crate::settings::config_store::save_config;
use crate::ui::tokens::{RADIUS_ITEM, SPACE_1, SPACE_2};
use crate::workspace::{self};

/// 侧栏宽度范围：值来自配置层（同一真源），这里只转成界面用的 f32。
pub(crate) const SIDEBAR_WIDTH_MIN: f32 = aimio_config::SIDEBAR_WIDTH_MIN as f32;
pub(crate) const SIDEBAR_WIDTH_MAX: f32 = aimio_config::SIDEBAR_WIDTH_MAX as f32;

/// 添加一个工作区目录:入配置(去重)→ 后台重扫 → 写回配置。
pub(crate) fn add_workspace(app: &mut App, root: PathBuf) {
    let root = workspace::absolute(&workspace::native(&root));
    if !root.is_dir() {
        return;
    }
    if !app.workspaces.contains(&root) {
        app.workspaces.push(root.clone());
        app.config.workspaces.push(root.display().to_string());
        save_config(app);
    }
    // 第一个工作区自动成为当前显示;新工作区默认展开到根。
    if app.active_workspace.is_none() {
        app.active_workspace = Some(root.clone());
    }
    app.expanded.insert(root.clone());
    rescan(app);
}

/// 移除一个工作区:摘除配置与内存;派生缓存清理随 M3 接入(译文缓存 purge)。
pub(crate) fn remove_workspace(app: &mut App, root: &PathBuf) {
    app.workspaces.retain(|entry| entry != root);
    app.config
        .workspaces
        .retain(|entry| Path::new(entry) != root.as_path());
    app.scanned.retain(|(entry, _)| entry != root.as_path());
    if app.active_workspace.as_ref() == Some(root) {
        app.active_workspace = app.workspaces.first().cloned();
    }
    app.gallery_stack.clear();
    save_config(app);
}

/// 后台重扫全部工作区(一个工作线程扫全部;完成后一次回传)。
pub(crate) fn rescan(app: &mut App) {
    app.scan_generation += 1;
    // 已有扫描在跑：只登记「落地后再扫一次」，避免连续文件操作叠加全量扫描。
    if app.scan_rx.is_some() {
        app.scan_pending = true;
        return;
    }
    let generation = app.scan_generation;
    let roots = app.workspaces.clone();
    let (tx, rx) = mpsc::channel();
    app.scan_rx = Some(rx);
    std::thread::spawn(move || {
        let trees: Vec<(PathBuf, workspace::ScanOutcome)> = roots
            .into_iter()
            .map(|root| {
                let tree = workspace::scan(&root);
                (root, tree)
            })
            .collect();
        let _ = tx.send((generation, trees));
    });
}

/// 每帧收割一次在途扫描;代次不匹配(期间又增删了工作区)则丢弃。
pub(crate) fn poll_scan(app: &mut App) {
    let Some(result) = app.scan_rx.as_ref().map(|rx| rx.try_recv()) else {
        return;
    };
    let (generation, trees) = match result {
        Ok(value) => value,
        Err(std::sync::mpsc::TryRecvError::Empty) => return,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            // 线程异常退出：释放通道，别让后续重扫永远卡在「在途」。
            app.scan_rx = None;
            app.scan_pending = false;
            return;
        }
    };
    app.scan_rx = None;
    if app.scan_pending {
        // 在途期间工作区 / 文件又变了：旧结果作废，按当前工作区补扫一次。
        app.scan_pending = false;
        rescan(app);
        return;
    }
    if generation == app.scan_generation {
        app.scanned = trees;
        // 新扫描树落地:文件夹卡的纸源缓存整体失效(gallery 按代次重建)。
        app.scan_epoch += 1;
    }
}

/// 侧栏:全高、纯色底分层;头部 + 工作区区(滚动)+ 底部设置。
/// 右侧发丝线由 `title_bar::sidebar_split` 画在侧栏边界上(不在这里画,避免错位)。
pub(crate) fn render(app: &mut App, ui: &mut cpui::Ui<'_>) {
    ui.column().w_fill().h_fill().bg_muted().children(|ui| {
        render_header(app, ui);
        crate::workspace::sidebar_tree::render(app, ui);
        render_footer(app, ui);
    });
}

/// 头部(高 48,与主区顶栏对齐):右侧添加文件夹 / 收起两个图标。
fn render_header(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let add_label = app.tr(Text::AddFolder);
    let collapse_label = app.tr(Text::ToggleSidebar);
    ui.row()
        .w_fill()
        .h(crate::shell::title_bar::BAR_HEIGHT)
        .items_center()
        .justify_end()
        .gap(SPACE_1)
        .px(SPACE_2)
        .children(|ui| {
            if crate::ui::components::toolbar_button(ui, IconName::FolderPlus, add_label).clicked()
            {
                ui.show_file_dialog("add-folder", cpui::FileDialog::open_folder());
            }
            if crate::ui::components::toolbar_button(ui, IconName::SidebarCollapsed, collapse_label)
                .clicked()
            {
                app.sidebar_open = false;
            }
        });
    if let Some(paths) = ui.file_dialog_result("add-folder")
        && let Some(root) = paths.first()
    {
        add_workspace(app, root.clone());
    }
}

/// 宫格目录变化后让树跟随:展开到当前目录并高亮它,本工作区内其余展开项收起
/// (面包屑回退逐级收叠);其他工作区的展开状态不受影响。
pub(crate) fn sync_to(app: &mut App, dir: &Path) {
    // 宫格栈存 canonicalize 过的路径;树与工作区用去掉 `\\?\` 前缀的普通绝对路径。
    let dir = crate::workspace::absolute(dir);
    let Some(root) = app
        .workspaces
        .iter()
        .filter(|root| dir.starts_with(root))
        .max_by_key(|root| root.as_os_str().len())
        .cloned()
    else {
        return;
    };
    // 当前路径:工作区根 → 当前目录。
    let mut path = vec![dir.clone()];
    let mut current = dir.parent();
    while let Some(at) = current {
        path.push(at.to_path_buf());
        if at == root.as_path() {
            break;
        }
        current = at.parent();
    }
    app.expanded
        .retain(|open| !open.starts_with(&root) || path.contains(open));
    app.expanded.extend(path);
    app.sidebar_selected = Some(dir);
}

/// 底部:设置入口(左对齐,与树行同一网格;原版齿轮 + 文字在左下)。
fn render_footer(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let settings = app.tr(Text::Settings);
    let theme = ui.theme();
    let (hover_fill, _) = crate::ui::tokens::row_fills(&theme);
    let (row_height, icon, muted) = (theme.row_height, IconName::Settings, theme.muted_foreground);
    ui.column().w_fill().p(SPACE_1).children(|ui| {
        // 读与写必须在同一 parent 下(local 的键带容器 id),所以放在闭包内。
        let hovered = ui.local_mut("settings-row", || false, |state| *state);
        let row = ui
            .row()
            .w_fill()
            .h(row_height)
            .items_center()
            .gap(6.)
            .px(8.)
            .rounded(RADIUS_ITEM);
        let row = if hovered { row.bg(hover_fill) } else { row };
        let response = row
            .children_with_response(|ui| {
                ui.icon(icon)
                    .size(crate::ui::tokens::ICON_MD)
                    .text_color(muted);
                ui.text(settings).muted();
            })
            .1;
        ui.local_mut(
            "settings-row",
            || false,
            |state| *state = response.hovered(),
        );
        if response.clicked() {
            app.main_view = if app.main_view == MainView::Settings {
                MainView::Document
            } else {
                MainView::Settings
            };
        }
    });
}

/// 侧栏宽度钳位(拖宽边界;配置与运行时共用)。
pub(crate) fn clamp_width(width: f32) -> f32 {
    width.clamp(SIDEBAR_WIDTH_MIN, SIDEBAR_WIDTH_MAX)
}
