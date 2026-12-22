//! 文档库宫格(M6):目录栈下钻 + 文件夹 / 文档卡片网格。
//!
//! 造型与布局数值的唯一规格 = [gallery-cards.md](docs/design/ui/gallery-cards.md)
//! (2026-12-13 定稿;主参考 plinth,差异裁决见其 §11):网格 24/16 双距、文件夹行
//! 高 ×1.064、行内底对齐、边距长在行上;卡片形状在 `card.rs`。缩略仍是文件头
//! 纯文本降级(ADR-0001),排版微缩链路(Q-074)后期接入。

use aimio_i18n::t;
use std::path::PathBuf;

use cpui::{IconName, Ui};

use crate::app::{App, MainView};
use crate::shell::menu::{self, MenuAction, MenuState, MenuTarget};
use crate::ui::tokens::SPACE_2;

/// 卡片高宽比(5:6 纸,高 = 宽 × 1.2;gallery-cards §1)。
const CARD_RATIO: f32 = 1.2;
/// 有文件夹层的列 / 行距;纯文档层 16。
const FOLDER_GAP: f32 = 24.;
const DOCUMENT_GAP: f32 = 16.;
/// 行级左右内边距:边距长在行上,容器瞬时宽度不一致时不挤最后一列(原版 Q-052 教训)。
const ROW_PAD: f32 = 24.;
/// 网格顶部 / 底部留白(本仓宫格无标题区,顶栏下方直接网格;原版 GRID_TOP=78 含标题区)。
const GRID_PAD_Y: f32 = 24.;

/// 实机诊断日志(设置了 `AIMIO_MD_DEBUG_GALLERY` 才写;追加到 `%TEMP%\aimio-md-debug.log`)。
/// 悬停/按下/转场链路的逐帧事实,用于定位 harness 复现不了、只在实机出现的断点。
pub(crate) fn debug_log(msg: &str) {
    use std::sync::OnceLock;
    static ENABLED: OnceLock<bool> = OnceLock::new();
    let enabled = ENABLED.get_or_init(|| std::env::var_os("AIMIO_MD_DEBUG_GALLERY").is_some());
    if let (true, Ok(mut file)) = (
        *enabled,
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(std::env::temp_dir().join("aimio-md-debug.log")),
    ) {
        use std::io::Write as _;
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let _ = writeln!(file, "[{at}] {msg}");
    }
}

/// 记录目录最近访问（进入目录时调用；列表「最近访问」与排序用）。
pub(crate) fn remember_access(app: &mut App, dir: &std::path::Path) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    app.config.gallery.set_accessed_at(dir, now);
    crate::settings::config_store::save_config(app);
}

/// 进入某个目录的宫格:栈从工作区根起逐级到该目录(面包屑完整,原版 open_gallery_to)。
pub(crate) fn open(app: &mut App, dir: PathBuf) {
    // 统一成去掉 `\\?\` 的绝对路径:宫格栈与侧栏树用同一种写法。
    let dir = crate::workspace::plain(&dir);
    app.gallery_stack.clear();
    match crate::workspace::workspace_root_for(&dir, &app.workspaces) {
        Some(root) => {
            let root = crate::workspace::plain(&root);
            app.gallery_stack.push(root.clone());
            if let Ok(relative) = dir.strip_prefix(&root) {
                let mut current = root;
                for component in relative.components() {
                    if let std::path::Component::Normal(part) = component {
                        current.push(part);
                        app.gallery_stack.push(current.clone());
                    }
                }
            }
        }
        None => app.gallery_stack.push(dir.clone()),
    }
    app.enter_library_content();
    app.main_view = MainView::Gallery;
    app.gallery_scroll_reset = true;
    remember_access(app, &dir);
    sync_tree(app);
    crate::gallery::transition::start(app);
}

/// 目录栈变化后让侧栏树跟随(展开到当前目录并高亮它)。
fn sync_tree(app: &mut App) {
    if let Some(dir) = app.gallery_stack.last().cloned() {
        crate::workspace::sidebar::sync_to(app, &dir);
    }
}

/// 宫格页渲染:卡片网格(顶栏面包屑由 [`breadcrumb`] 提供);列表视图分发到 `list`。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if data::is_list(app) {
        return list::render(app, ui);
    }
    ui.column().w_fill().h_fill().children(|ui| {
        let dir_count = app.dir_count();
        let elapsed = ui.elapsed();
        let cards = cards_for(app);
        let reduced = app.config.reduce_motion;
        let mut open: Option<(bool, PathBuf)> = None;
        let mut actions: Vec<MenuAction> = Vec::new();
        // 目录变化后的下一帧把滚动归零(原版 reset_gallery_scroll 口径)。
        let reset_scroll = std::mem::take(&mut app.gallery_scroll_reset);

        if cards.is_empty() {
            render_empty(app, ui);
            store_cards(app, cards);
            return;
        }

        // 网格体宽 = 窗口宽 − 侧栏(与 breadcrumb 同一口径):scroll 的 children 声明期
        // available_width 取不到父容器宽,会回退成窗口全宽,把卡片挤出主区。
        let window = ui.window_size().0;
        let rail = if app.sidebar_visible(window) {
            app.sidebar_width
        } else {
            0.
        };
        let body = (window - rail - ROW_PAD * 2.).max(160.);
        let has_folders = cards.iter().any(|card| card.dir);
        // 只维护可见行附近(上一帧滚动偏移 + 上下各一行余量)的槽位;内容高由动画卡宽算出。
        let offset = if reset_scroll { 0. } else { app.gallery_scroll };
        let frame = app.gallery_layout.update(
            elapsed,
            app.gallery_stack.last().map(PathBuf::as_path),
            body,
            &cards,
            has_folders,
            offset,
            ui.window_size().1,
            reduced,
        );
        let slot_views: Vec<SlotView> = app
            .gallery_layout
            .slots()
            .iter()
            .map(|slot| SlotView {
                col: slot.col,
                row: slot.row,
                card: slot.card.clone(),
                fade_from: slot.fade_from.clone(),
                progress: slot.slide.value().clamp(0., 1.),
                slide_dx: slot.slide.offset(frame.card_w + frame.gap),
                exiting: slot.exiting,
            })
            .collect();
        let gap = frame.gap;
        let card_w = frame.card_w;
        // 矢量缩略参数：当前阅读偏好 + 当前正文列宽（全宽档按标准 820）。
        let thumb_style = app.reading_style(ui.theme().is_dark());
        let thumb_column = crate::preview::body_width::column_width(app.config.body_width)
            .unwrap_or(crate::preview::body_width::STANDARD);
        let thumb_params = thumb::ThumbParams {
            style: thumb_style,
            column: thumb_column,
        };
        // 与转场快照共享同一份常驻状态（Rc），不 take/不替换、不随导航清理。
        let thumbs_rc = std::rc::Rc::clone(&app.gallery_thumbs);
        let mut thumb_state = thumbs_rc.borrow_mut();

        let (_, scroll_area) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
            ui.column()
                .w_fill()
                .h(frame.content_h.max(1.))
                .children(|ui| {
                    // 滑出中的槽位先声明(画在现有/滑入槽位之下),只画静态外观、不参与命中。
                    for pass in [true, false] {
                        for slot in slot_views.iter().filter(|slot| slot.exiting == pass) {
                            let height = if slot.card.dir {
                                frame.row_h
                            } else {
                                frame.paper_h
                            };
                            let x = ROW_PAD + slot.col as f32 * (card_w + gap) + slot.slide_dx;
                            let row_top = GRID_PAD_Y + slot.row as f32 * (frame.row_h + gap);
                            let y = row_top + (frame.row_h - height);
                            // 旧外观按自己的卡型(文件夹更高、行内底对齐)摆放。
                            let ghost = |ui: &mut Ui<'_>, card: &Card, alpha: f32| {
                                let ghost_h = if card.dir { frame.row_h } else { frame.paper_h };
                                ui.column()
                                    .absolute()
                                    .left(x)
                                    .top(row_top + (frame.row_h - ghost_h))
                                    .w(card_w)
                                    .h(ghost_h)
                                    .children(|ui| {
                                        card_ghost(ui, card, card_w, ghost_h, alpha);
                                    });
                            };
                            if slot.exiting {
                                if let Some((old, t)) = &slot.fade_from {
                                    ghost(ui, old, slot.progress * (1. - *t));
                                    ghost(ui, &slot.card, slot.progress * *t);
                                } else {
                                    ghost(ui, &slot.card, slot.progress);
                                }
                                continue;
                            }
                            let fade = slot.fade_from.as_ref().map(|(_, t)| *t).unwrap_or(1.);
                            ui.column()
                                .absolute()
                                .left(x)
                                .top(y)
                                .w(card_w)
                                .h(height)
                                .opacity(slot.progress * fade)
                                .children(|ui| {
                                    let mut layer = thumb::ThumbLayer {
                                        state: &mut thumb_state,
                                        params: &thumb_params,
                                        now: elapsed,
                                        animate: !reduced,
                                    };
                                    let hit = card_view(
                                        ui,
                                        &slot.card,
                                        card_w,
                                        height,
                                        reduced,
                                        CardButtons::for_card(slot.card.dir),
                                        Some(&mut layer),
                                        &mut app.menu,
                                    );
                                    // 转场意图:按住卡片登记(帧首先捕获旧画面;§7.1)。
                                    // 文件夹导航与文档打开统一只旧画面淡出（目标页实时渲染）：
                                    // 不再为新宫格页做第二次离屏快照，避免快照与实时页重绘差异闪一下。
                                    if hit.pressed {
                                        let rect = hit.hit.rect();
                                        let target = crate::gallery::transition::Target::Live;
                                        debug_log(&format!(
                                            "press intent ({} {})",
                                            if slot.card.dir { "dir" } else { "doc" },
                                            slot.card.name
                                        ));
                                        let view_key = crate::gallery::snapshot::view_key(app);
                                        crate::gallery::transition::press(
                                            app,
                                            view_key,
                                            crate::gallery::transition::Dir::Enter,
                                            (rect.x + rect.w / 2., rect.y + rect.h / 2.),
                                            target,
                                        );
                                    }
                                    if hit.clicked {
                                        debug_log(&format!(
                                            "clicked {} {}",
                                            if slot.card.dir { "dir" } else { "doc" },
                                            slot.card.name
                                        ));
                                        open = Some((slot.card.dir, slot.card.path.clone()));
                                    }
                                    // 悬停按钮(§6):「+」= 新建文档;「⋯」= 同右键菜单。
                                    if let Some(new_doc) = &hit.new_doc
                                        && new_doc.clicked()
                                        && slot.card.dir
                                    {
                                        actions
                                            .push(MenuAction::NewDocument(slot.card.path.clone()));
                                    }
                                    if let Some(more) = &hit.more
                                        && more.clicked()
                                    {
                                        let rect = more.rect();
                                        app.menu.open_at(
                                            &hit.hit,
                                            (rect.x + rect.w / 2., rect.y + rect.h / 2.),
                                        );
                                    }
                                    // 菜单挂在卡本体上、每帧声明:鼠标移到菜单时按钮随悬停回落
                                    // 或消失,菜单仍可操作;右键/「⋯」打开由卡片命中层登记。
                                    show_card_menu(
                                        ui,
                                        &app.config,
                                        card_menu_target(&slot.card),
                                        MenuState { dir_count },
                                        &hit.hit,
                                        &mut app.menu,
                                        &mut actions,
                                    );
                                });
                            if let Some((old, t)) = &slot.fade_from {
                                ghost(ui, old, slot.progress * (1. - *t));
                            }
                        }
                    }
                });
        });
        drop(thumb_state);
        if reset_scroll {
            ui.set_scroll_offset(&scroll_area, 0.);
            app.gallery_scroll = 0.;
        } else {
            app.gallery_scroll = ui.scroll_offset(&scroll_area);
        }
        if frame.moving {
            ui.request_repaint();
        }
        store_cards(app, cards);

        if let Some((dir, path)) = open {
            activate_item(app, dir, path);
        }
        for action in actions {
            app.menu_action(action, ui);
        }
    });
}

/// 点击条目动作（宫格与列表共用）：文件夹逐级进入，文档打开。
pub(crate) fn activate_item(app: &mut App, dir: bool, path: PathBuf) {
    if dir {
        debug_log("nav: enter dir + transition::start");
        remember_access(app, &path);
        app.gallery_stack.push(path);
        app.gallery_scroll_reset = true;
        sync_tree(app);
        crate::gallery::transition::start(app);
    } else {
        // 先回文档视图,再走打开(未保存确认在 open_document 里)。
        app.enter_library_content();
        app.main_view = MainView::Document;
        app.open_document(path);
        // 没有未保存确认挂起才播进入转场;弹确认时硬切,避免旧宫格盖住对话框。
        if app.unsaved.is_none() {
            crate::gallery::transition::start(app);
        }
    }
}

/// 宫格 / 列表空态（未选格式引导或空目录提示）；宫格与列表共用。
pub(crate) fn render_empty(app: &mut App, ui: &mut Ui<'_>) {
    let formats_empty = app.config.display.library.formats.is_empty();
    let mut open_display = false;
    ui.column()
        .w_fill()
        .h_fill()
        .items_center()
        .justify_center()
        .gap(SPACE_2)
        .children(|ui| {
            if formats_empty {
                ui.text(t!("workspace-gallery-formats-empty")).muted();
                if ui
                    .button(t!("workspace-gallery-formats-empty-action"))
                    .clicked()
                {
                    open_display = true;
                }
            } else {
                ui.text(t!("workspace-gallery-empty")).muted();
            }
        });
    if open_display {
        app.open_settings();
        app.settings_section = crate::settings::Section::Display;
    }
}

/// 槽位渲染快照(克隆自布局状态,避免闭包里再借 `App::gallery_layout`)。
struct SlotView {
    col: usize,
    row: usize,
    card: Card,
    fade_from: Option<(Card, f32)>,
    progress: f32,
    slide_dx: f32,
    exiting: bool,
}

/// 卡片的菜单目标(文件夹 / 文档;右键与「⋯」共用)。
fn card_menu_target(card: &Card) -> MenuTarget {
    if card.dir {
        MenuTarget::Folder(card.path.clone())
    } else {
        MenuTarget::Document(card.path.clone())
    }
}

/// 渲染一张卡的上下文菜单(卡本体右键与「⋯」按钮同一份菜单)。
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_card_menu(
    ui: &mut Ui<'_>,
    config: &aimio_config::Config,
    target: MenuTarget,
    state: MenuState,
    response: &cpui::Response,
    menus: &mut crate::ui::menu_system::MenuSystem,
    actions: &mut Vec<MenuAction>,
) {
    let items = menu::menu_items(&target, &state);
    if let Some(action) = crate::ui::menu_system::context(ui, menus, response, |m| {
        crate::shell::menu::fill_entries(m, &items, config);
    }) {
        actions.push(action);
    }
}

/// 宫格面包屑(顶栏):目录栈链,点某一级回到该目录。
pub(crate) fn breadcrumb(app: &mut App, ui: &mut Ui<'_>) {
    let size = ui.theme().font_size_sm + 1.;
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
    ui.row().gap(6.).items_center().children(|ui| {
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
                let back = ui
                    .row()
                    .children_with_response(|ui| {
                        ui.text(label).text_size(size).text_color(color).truncate();
                    })
                    .1;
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
                if back.clicked() {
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
    if data::is_list(app) {
        return fallback;
    }
    let Some(entries) = entries_under(app, parent) else {
        return fallback;
    };
    let Some(index) = entries
        .iter()
        .position(|entry| data::same_path(&entry.path, folder))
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

// ===== 卡片数据 =====

/// 一张卡片(渲染阶段只读;点击/菜单在外层处理)。
mod card;
pub(crate) mod data;
pub(crate) mod display_menu;
mod grid;
pub(crate) use grid::{grid_geometry, render_grid};
pub(crate) mod layout;
pub(crate) mod list;
mod list_snapshot;
#[cfg(test)]
mod list_tests;
pub(crate) mod memory;
pub(crate) mod motion;
pub(crate) mod rebuild;
pub(crate) mod snapshot;
pub(crate) mod thumb;
pub(crate) mod transition;

use card::{CardButtons, card_ghost, card_view};
use data::{Card, entries_under, store_cards};
use rebuild::cards_for;
