//! 文档库宫格(M6):目录栈下钻 + 文件夹 / 文档卡片网格。
//!
//! 造型与布局数值的唯一规格 = [gallery-cards.md](docs/design/ui/gallery-cards.md)
//! (2026-12-13 定稿;主参考 plinth,差异裁决见其 §11):网格 24/16 双距、文件夹行
//! 高 ×1.064、行内底对齐、边距长在行上;卡片形状在 `card.rs`。缩略仍是文件头
//! 纯文本降级(ADR-0001),排版微缩链路(Q-074)后期接入。

use aimio_i18n::t;
use std::path::PathBuf;

use cpui::Ui;

use crate::app::{ActiveSurface, App, MainView};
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

/// 实机诊断日志(设置了 `AIMIO_DEBUG_GALLERY` 才写;追加到 `%TEMP%\aimio-debug.log`)。
/// 悬停/按下/转场链路的逐帧事实,用于定位 harness 复现不了、只在实机出现的断点。
/// 调试日志（`AIMIO_DEBUG_GALLERY` 开启才生效）。`msg` 由调用方传**惰性闭包**：
/// 门控关闭时不再为每次调用求值 `format!`（审计 35 Nice；此前 14 个调用点每帧
/// 无谓构造日志字符串）。
pub(crate) fn debug_log(msg: impl FnOnce() -> String) {
    use std::sync::OnceLock;
    static ENABLED: OnceLock<bool> = OnceLock::new();
    let enabled = ENABLED.get_or_init(|| std::env::var_os("AIMIO_DEBUG_GALLERY").is_some());
    // 门控关闭时先返回：不打开/创建日志文件，也不求值日志文本（审计 36 Nice）。
    if !*enabled {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("aimio-debug.log"))
    {
        use std::io::Write as _;
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let _ = writeln!(file, "[{at}] {}", msg());
    }
}

/// 记录目录最近访问（进入目录时调用；列表「最近访问」与排序用）。
///
/// 导航是高频操作（审计 28·4）：只改内存，静默期后由 [`poll_access_save`] 落盘；
/// 访问记录变了还要失效卡片/行缓存（缓存键不含 recent，审计 28·2）。
pub(crate) fn remember_access(app: &mut App, dir: &std::path::Path) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    app.config.gallery.set_accessed_at(dir, now);
    app.gallery_access_dirty_at = Some(std::time::Instant::now());
    data::invalidate_recent_cache(app);
}

/// 帧首收割目录访问配置的防抖落盘（0.3s 静默，同 `settings/reading::poll_save` 口径）。
pub(crate) fn poll_access_save(app: &mut App) {
    if app
        .gallery_access_dirty_at
        .is_some_and(|at| at.elapsed().as_secs_f64() > 0.3)
    {
        app.gallery_access_dirty_at = None;
        crate::settings::config_store::save_config(app);
    }
}

/// 进入某个目录的宫格:栈从工作区根起逐级到该目录(面包屑完整,原版 open_gallery_to)。
pub(crate) fn open(app: &mut App, dir: PathBuf) {
    // 从资料库根视图的工作区卡片/行进入 = 进入该工作区的详情页（左栏切工作区文件树）。
    let from_roots = app.active_surface() == ActiveSurface::LibraryRoots;
    // 统一成去掉 `\\?\` 的绝对路径:宫格栈与侧栏树用同一种写法。
    let dir = crate::workspace::plain(&dir);
    app.gallery_stack.clear();
    let normalized = crate::workspace::workspace_root_for_normalized(&dir, &app.workspaces);
    let matched_root = normalized
        .clone()
        .or_else(|| crate::workspace::workspace_root_for_original(&dir, &app.workspaces));
    if let Some(root) = &matched_root {
        let root = crate::workspace::plain(root);
        app.gallery_stack.push(root.clone());
        // 路径别名（Windows 8.3 短名等）无 IO 前缀匹配失败：改用 canonicalize 后的
        // 路径算相对层级，但栈里仍保留工作区原始写法，后续无 IO 匹配才一致。
        let relative = if normalized.is_some() {
            crate::workspace::relative_under(&dir, &root)
        } else {
            dir.canonicalize()
                .ok()
                .zip(root.canonicalize().ok())
                .and_then(|(dir, root)| crate::workspace::relative_under(&dir, &root))
        };
        if let Some(relative) = relative {
            let mut current = root;
            for component in relative.components() {
                if let std::path::Component::Normal(part) = component {
                    current.push(part);
                    app.gallery_stack.push(current.clone());
                }
            }
        }
    } else {
        app.gallery_stack.push(dir.clone());
    }
    app.enter_library_content();
    app.main_view = MainView::Gallery;
    app.gallery_scroll_reset = true;
    // 进入工作区（或其下目录）即记入最近使用的工作区（Phase-17；落盘随 remember_access 防抖）。
    if let Some(root) = &matched_root {
        aimio_workspace::remember_workspace(&mut app.config, root);
    }
    let top = app.gallery_stack.last().cloned().unwrap_or(dir);
    if from_roots {
        match matched_root.as_ref() {
            Some(root) => app.enter_workspace_detail(crate::workspace::plain(root)),
            None => app.leave_workspace_detail(),
        }
    } else if let Some(detail) = app.workspace_detail.clone()
        && !crate::workspace::path_starts_with(&top, &detail)
    {
        app.leave_workspace_detail();
    }
    remember_access(app, &top);
    crate::gallery::transition::start(app);
}

/// 宫格页渲染:卡片网格(顶栏面包屑由 [`breadcrumb`] 提供);列表视图分发到 `list`。
/// 资料库根视图(Q-187)与工作区宫格走**同一条管线**——只有数据源、布局目录键、
/// 点击动作与卡片菜单目标按表面特化，即时布局/缩略/滚动/转场全量继承。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if data::is_list(app) {
        return list::render(app, ui);
    }
    let at_roots = app.active_surface() == ActiveSurface::LibraryRoots;
    ui.column().w_fill().h_fill().children(|ui| {
        let dir_count = app.dir_count();
        let elapsed = ui.elapsed();
        let cards = if at_roots {
            data::roots_cards(app)
        } else {
            cards_for(app)
        };
        let reduced = app.config.reduce_motion;
        let mut clicked: Option<(bool, PathBuf)> = None;
        let mut actions: Vec<MenuAction> = Vec::new();
        // 目录变化后的下一帧把滚动归零(原版 reset_gallery_scroll 口径)。
        let reset_scroll = std::mem::take(&mut app.gallery_scroll_reset);

        if cards.is_empty() {
            let layout_dir = if at_roots {
                Some(PathBuf::new())
            } else {
                app.gallery_stack.last().cloned()
            };
            app.gallery_layout.reset(layout_dir.as_deref());
            if at_roots {
                if data::roots_loading(app) {
                    render_loading_skeleton(ui);
                } else {
                    render_roots_empty(app, ui);
                }
            } else if data::dir_loading(app) {
                render_loading_skeleton(ui);
            } else {
                render_empty(app, ui);
                store_cards(app, cards);
            }
            // 空目录也归零：reset 标志在判断前已消耗，滚动值不归零会残留到
            // 之后出现的行上（审计 28·6——经空目录中转的导航首帧空白/错位）。
            app.gallery_scroll = 0.;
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
        // 缩略渲染参数：当前阅读偏好 + 当前正文列宽（全宽档按标准 820）；渲染键变化（主题/
        // 排版偏好/字体）整批缩略位图作废重栅格化。
        let thumb_style = app.reading_style(ui.theme().is_dark());
        let thumb_column = aimio_markdown::render::reading::column_width(
            aimio_config::ColumnWidth::from(app.config.body_width),
        )
        .unwrap_or(aimio_markdown::render::reading::STANDARD);
        let thumb_params = thumb::ThumbParams {
            style: thumb_style,
            column: thumb_column,
        };
        let render_key = thumb_params.render_key(
            app.config.reading_font.as_deref(),
            app.config.reading_code_font.as_deref(),
        );
        let fonts_key: thumb::FontsKey = (
            app.config.reading_font.clone(),
            app.config.reading_code_font.clone(),
        );
        let resize_repaint = {
            let mut store = app.gallery_thumbs.borrow_mut();
            store.sync_render_key(render_key, fonts_key);
            store.begin_frame(elapsed, body)
        };
        if let Some(delay) = resize_repaint {
            ui.request_repaint_after(delay);
        }
        let has_folders = cards.iter().any(|card| card.dir);
        // 缩略远程徽标/图片：与阅读/编辑页共享同一 `RemoteImages` 会话与磁盘缓存（按当前代理配置）；
        // 卡片渲染结束即放回，不常驻独立会话。
        let mut remote_images = std::mem::take(&mut app.remote_images);
        remote_images.configure(
            crate::settings::settings_proxy::effective_proxy(app),
            aimio_config::cache_dir(),
        );
        // 只维护可见行附近(上一帧滚动偏移 + 上下各一行余量)的槽位;内容高由动画卡宽算出。
        let offset = if reset_scroll { 0. } else { app.gallery_scroll };
        // 布局的目录键:根视图没有目录栈,用空路径(与任何工作区目录互斥)。
        let layout_dir = if at_roots {
            Some(PathBuf::new())
        } else {
            app.gallery_stack.last().cloned()
        };
        let frame = app.gallery_layout.update(
            layout_dir.as_deref(),
            body,
            &cards,
            has_folders,
            offset,
            ui.window_size().1,
        );
        let slot_views: Vec<SlotView> = app
            .gallery_layout
            .slots()
            .iter()
            .map(|slot| SlotView {
                col: slot.col,
                row: slot.row,
                card: cards[slot.index].clone(),
            })
            .collect();
        let gap = frame.gap;
        let card_w = frame.card_w;
        // 与转场快照共享同一份常驻状态（Rc），不 take/不替换、不随导航清理。
        let thumbs_rc = std::rc::Rc::clone(&app.gallery_thumbs);
        let mut thumb_state = thumbs_rc.borrow_mut();

        let (_, scroll_area) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
            ui.column()
                .w_fill()
                .h(frame.content_h.max(1.))
                .children(|ui| {
                    // 即时布局：槽位按 (row, col) 顺序声明，声明位置稳定，卡片弹簧等 local 状态不重置。
                    for slot in &slot_views {
                        let height = if slot.card.dir {
                            frame.row_h
                        } else {
                            frame.paper_h
                        };
                        let x = ROW_PAD + slot.col as f32 * (card_w + gap);
                        let row_top = GRID_PAD_Y + slot.row as f32 * (frame.row_h + gap);
                        let y = row_top + (frame.row_h - height);
                        ui.column()
                            .absolute()
                            .left(x)
                            .top(y)
                            .w(card_w)
                            .h(height)
                            .children(|ui| {
                                let mut layer = thumb::ThumbLayer {
                                    state: &mut thumb_state,
                                    params: &thumb_params,
                                    now: elapsed,
                                    animate: !reduced,
                                    defer: app.transition.running.is_some(),
                                    allow_raster: true,
                                    remote: Some(&mut remote_images),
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
                                // 转场意图：按住卡片登记（帧首先捕获旧画面；§7.1）。
                                // 文件夹导航与文档打开统一只旧画面淡出（目标页实时渲染）。
                                if hit.pressed {
                                    let rect = hit.hit.rect();
                                    let target = crate::gallery::transition::Target::Live;
                                    debug_log(|| {
                                        format!(
                                            "press intent ({} {})",
                                            if slot.card.dir { "dir" } else { "doc" },
                                            slot.card.name
                                        )
                                    });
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
                                    debug_log(|| {
                                        format!(
                                            "clicked {} {}",
                                            if slot.card.dir { "dir" } else { "doc" },
                                            slot.card.name
                                        )
                                    });
                                    clicked = Some((slot.card.dir, slot.card.path.clone()));
                                }
                                // 悬停按钮（§6）：「+」= 新建文档；「⋯」= 同右键菜单。
                                if let Some(new_doc) = &hit.new_doc
                                    && new_doc.clicked()
                                    && slot.card.dir
                                {
                                    actions.push(MenuAction::NewDocument(slot.card.path.clone()));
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
                                // 菜单挂在卡本体上、每帧声明：鼠标移到菜单时按钮随悬停回落
                                // 或消失，菜单仍可操作；右键/「⋯」打开由卡片命中层登记。
                                // 根视图卡片 = 工作区（Workspace）菜单；目录卡片 = 文件夹/文档菜单。
                                let target = if at_roots {
                                    MenuTarget::Workspace(slot.card.path.clone())
                                } else {
                                    card_menu_target(&slot.card)
                                };
                                show_card_menu(
                                    ui,
                                    &app.config,
                                    target,
                                    MenuState { dir_count },
                                    &hit.hit,
                                    &mut app.menu,
                                    &mut actions,
                                    menu::MenuOrigin::Gallery,
                                );
                            });
                    }
                });
        });
        drop(thumb_state);
        app.remote_images = remote_images;
        if reset_scroll {
            ui.set_scroll_offset(&scroll_area, 0.);
            app.gallery_scroll = 0.;
        } else {
            app.gallery_scroll = ui.scroll_offset(&scroll_area);
        }
        // 根视图的卡片缓存走 `gallery_roots`(store_cards 只在内容层写回,自动跳过)。
        if !at_roots {
            store_cards(app, cards);
        }

        if let Some((dir, path)) = clicked {
            if at_roots {
                // 根视图卡片点击 = 进入该工作区宫格(open:栈构造/访问记录/树联动/转场)。
                open(app, path);
            } else {
                activate_item(app, dir, path);
            }
        }
        for action in actions {
            app.menu_action(action, ui);
        }
    });
}

/// 宫格/根视图慢盘加载骨架：卡片轮廓占位（加载态），不把加载中误画成空库引导。
fn render_loading_skeleton(ui: &mut Ui<'_>) {
    use cpui::{Painter, Rect, Sizing};
    let muted = ui.theme().muted_foreground;
    let border = ui.theme().border;
    let radius = ui.theme().radius_lg;
    let width = (ui.window_size().0 - ROW_PAD * 2.).max(160.);
    let cols = ((width + FOLDER_GAP) / (160. + FOLDER_GAP))
        .floor()
        .clamp(2., 6.) as usize;
    let gap = 16.;
    let card_w = ((width - gap * (cols as f32 - 1.)) / cols as f32).max(80.);
    let card_h = (card_w * CARD_RATIO).min(160.);
    let rows = 2;
    let height = (GRID_PAD_Y * 2. + (card_h + gap) * rows as f32).min(ui.window_size().1.max(120.));
    ui.column().w_fill().h_fill().children(|ui| {
        ui.canvas(Sizing::FILL, height)
            .pointer_events_none()
            .paint(move |p: &mut Painter<'_>| {
                for row in 0..rows {
                    for col in 0..cols {
                        let x = ROW_PAD + col as f32 * (card_w + gap);
                        let y = GRID_PAD_Y + row as f32 * (card_h + gap);
                        p.rounded(Rect::new(x, y, card_w, card_h), radius, muted.alpha(0.10));
                        p.rounded(
                            Rect::new(x + card_w * 0.12, y + card_h * 0.64, card_w * 0.76, 8.),
                            4.,
                            border.alpha(0.85),
                        );
                        p.rounded(
                            Rect::new(x + card_w * 0.12, y + card_h * 0.80, card_w * 0.48, 8.),
                            4.,
                            border.alpha(0.85),
                        );
                    }
                }
            });
    });
}

/// 根视图空态：显示格式全不选沿用宫格引导；否则空库引导（侧栏行尾 + 添加）。
pub(crate) fn render_roots_empty(app: &mut App, ui: &mut Ui<'_>) {
    if app.config.display.library.formats.is_empty() {
        render_empty(app, ui);
        return;
    }
    ui.column()
        .w_fill()
        .h_fill()
        .items_center()
        .justify_center()
        .children(|ui| {
            ui.text(t!("gallery-roots-empty")).muted();
        });
}

/// 点击条目动作（宫格与列表共用）：文件夹逐级进入，文档打开。
pub(crate) fn activate_item(app: &mut App, dir: bool, path: PathBuf) {
    if dir {
        debug_log(|| "nav: enter dir + transition::start".to_owned());
        remember_access(app, &path);
        app.gallery_stack.push(path);
        app.gallery_scroll_reset = true;
        crate::gallery::transition::start(app);
    } else {
        // 先回文档视图,再走打开(未保存确认在 open_document 里)。
        app.enter_library_content();
        app.main_view = MainView::Document;
        // 宫格/列表页打开文档：不联动侧栏（不展开/不高亮/不触发侧栏刷新）。
        app.suppress_sidebar_sync = true;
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
        crate::gallery::snapshot::open_settings_with_transition(app, ui);
        app.settings_section = crate::settings::Section::Display;
    }
}

/// 槽位渲染快照（克隆自布局状态，避免闭包里再借 `App::gallery_layout`）。
struct SlotView {
    col: usize,
    row: usize,
    card: Card,
}

/// 卡片的菜单目标(文件夹 / 文档;右键与「⋯」共用)。
fn card_menu_target(card: &Card) -> MenuTarget {
    if card.dir {
        MenuTarget::Folder(card.path.clone())
    } else {
        MenuTarget::Document(card.path.clone())
    }
}

/// 渲染一张卡的上下文菜单(卡本体右键与「⋯」按钮同一份菜单);`origin` 决定
/// 「定位到侧栏」是否生成(Q-188:宫格卡片 Gallery、列表行 List)。
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_card_menu(
    ui: &mut Ui<'_>,
    config: &aimio_config::Config,
    target: MenuTarget,
    state: MenuState,
    response: &cpui::Response,
    menus: &mut crate::ui::menu_system::MenuSystem,
    actions: &mut Vec<MenuAction>,
    origin: menu::MenuOrigin,
) {
    let items = menu::menu_items(&target, &state, origin);
    if let Some(action) = crate::ui::menu_system::context(ui, menus, response, |m| {
        crate::shell::menu::fill_entries(m, &items, config);
    }) {
        actions.push(action);
    }
}

// ===== 卡片数据 =====

pub(crate) mod breadcrumb;
/// 一张卡片(渲染阶段只读;点击/菜单在外层处理)。
mod card;
pub(crate) mod data;
pub(crate) mod display_menu;
pub(crate) mod folder_summary;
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
mod transition_render;

pub(crate) use breadcrumb::breadcrumb;
use card::{CardButtons, card_view};
use data::{Card, store_cards};
use rebuild::cards_for;

#[cfg(test)]
mod roots_tests;
