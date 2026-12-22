//! 列表视图（Phase-16）：表头四列（标题 / 修改时间 / 创建时间 / 最近访问）+ 行。
//!
//! 与宫格共用目录栈/面包屑、排序后的条目、点击动作、右键/「⋯」菜单与转场骨架；
//! 只跳过两处：弹簧布局动效（不调 `gallery_layout.update`）与缩略图（不触碰 `ThumbStore`）。
//! 点击文件夹逐级进入、点击文档打开，与宫格一致（`gallery::activate_item`）。

use std::path::PathBuf;

use aimio_config::{Config, GallerySortField};
use aimio_gallery::{ListRow, SortField, SortOrder, SortSpec, format_time};
use aimio_i18n::t;
use cpui::{Font, IconName, Rect, Sizing, Theme, Ui};

use crate::app::App;
use crate::shell::menu::{MenuAction, MenuState, MenuTarget};
use crate::ui::tokens::{ICON_SM, nav_fill};

use super::list_snapshot::{current_year, local_time};

/// 列表行高（转场快照同口径）。
pub(crate) const ROW_HEIGHT: f32 = 48.;
pub(super) const HEADER_HEIGHT: f32 = 40.;
pub(super) const TIME_COL: f32 = 160.;
pub(super) const MORE_COL: f32 = 40.;
pub(super) const ROW_PAD: f32 = 24.;
/// 内容左缘相对高亮/分隔线左缘的缩进（与右侧 ⋯ 图标距右缘的留白对称）。
pub(super) const CONTENT_LEFT: f32 = ROW_PAD + 8.;
/// 窄窗列隐藏阈值：主区可用宽（窗口宽 − 侧栏）。
const WIDTH_ACCESSED: f32 = 900.;
const WIDTH_CREATED: f32 = 700.;

pub(super) struct Columns {
    pub(super) title_w: f32,
    pub(super) show_created: bool,
    pub(super) show_accessed: bool,
}

pub(super) fn columns(width: f32) -> Columns {
    let show_accessed = width >= WIDTH_ACCESSED;
    let show_created = width >= WIDTH_CREATED;
    let time_cols = 1 + usize::from(show_created) + usize::from(show_accessed);
    let title_w =
        (width - CONTENT_LEFT - ROW_PAD - TIME_COL * time_cols as f32 - MORE_COL).max(120.);
    Columns {
        title_w,
        show_created,
        show_accessed,
    }
}

/// 资料库根视图列表形态（Q-187）：工作区行（名称升序；排序首版不接，无表头）。
/// 点击 = `gallery::open` 进入该工作区宫格；行菜单 = 工作区（Workspace）菜单。
pub(crate) fn render_roots(app: &mut App, ui: &mut Ui<'_>) {
    ui.column().w_fill().h_fill().children(|ui| {
        let rows = crate::gallery::data::roots_rows(app);
        let reset_scroll = std::mem::take(&mut app.gallery_scroll_reset);
        if rows.is_empty() {
            crate::gallery::render_roots_empty(app, ui);
            app.gallery_scroll = 0.;
            return;
        }
        let window = ui.window_size();
        let rail = if app.sidebar_visible(window.0) {
            app.sidebar_width
        } else {
            0.
        };
        let width = (window.0 - rail).max(160.);
        let cols = columns(width);
        let locale = aimio_i18n::locale();
        let current_year = current_year();
        let dir_count = app.dir_count();
        let mut open: Option<PathBuf> = None;
        let mut pressed: Option<(f32, f32)> = None;
        let mut actions: Vec<MenuAction> = Vec::new();
        let offset = if reset_scroll { 0. } else { app.gallery_scroll };
        let viewport_h = (window.1 - crate::shell::title_bar::BAR_HEIGHT).max(1.);
        let first = (offset.max(0.) / ROW_HEIGHT).floor() as usize;
        let visible = (viewport_h / ROW_HEIGHT).ceil() as usize + 1;
        let start = first.saturating_sub(2);
        let end = (first + visible + 2).min(rows.len());
        let config = &app.config;
        let menus = &mut app.menu;
        let (_, scroll_area) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
            ui.column()
                .w(width)
                .h((rows.len() as f32 * ROW_HEIGHT).max(1.))
                .children(|ui| {
                    for (index, row) in rows.iter().enumerate().take(end).skip(start) {
                        let outcome = row_view(
                            ui,
                            row,
                            index,
                            width,
                            &cols,
                            locale,
                            current_year,
                            config,
                            menus,
                            dir_count,
                            true,
                            &mut actions,
                        );
                        if outcome.open.is_some() {
                            open = outcome.open.map(|(_, path)| path);
                        }
                        if outcome.press.is_some() {
                            pressed = outcome.press;
                        }
                    }
                });
        });
        if reset_scroll {
            ui.set_scroll_offset(&scroll_area, 0.);
            app.gallery_scroll = 0.;
        } else {
            app.gallery_scroll = ui.scroll_offset(&scroll_area);
        }
        if let Some(anchor) = pressed {
            // 按下即登记转场意图（与宫格卡片同口径）。
            let view_key = crate::gallery::snapshot::view_key(app);
            crate::gallery::transition::press(
                app,
                view_key,
                crate::gallery::transition::Dir::Enter,
                anchor,
                crate::gallery::transition::Target::Live,
            );
        }
        if let Some(path) = open {
            // 工作区行点击 = 进入该工作区宫格（open 做栈构造/访问记录/树联动/转场）。
            crate::gallery::open(app, path);
        }
        for action in actions {
            app.menu_action(action, ui);
        }
    });
}

/// 列表视图渲染入口（`gallery::render` 在列表模式下分发到这里）。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    ui.column().w_fill().h_fill().children(|ui| {
        let rows = crate::gallery::rebuild::rows_for(app);
        let reset_scroll = std::mem::take(&mut app.gallery_scroll_reset);
        if rows.is_empty() {
            crate::gallery::render_empty(app, ui);
            crate::gallery::data::store_rows(app, rows);
            // 空目录也归零：reset 标志在判断前已消耗，滚动值不归零会残留到
            // 之后出现的行上（审计 28·6——经空目录中转的导航首帧空白/错位）。
            app.gallery_scroll = 0.;
            return;
        }
        let window = ui.window_size();
        let rail = if app.sidebar_visible(window.0) {
            app.sidebar_width
        } else {
            0.
        };
        let width = (window.0 - rail).max(160.);
        let cols = columns(width);
        let sort = crate::gallery::data::sort_spec(app);
        let locale = aimio_i18n::locale();
        let current_year = current_year();
        let dir_count = app.dir_count();
        let mut header_click: Option<GallerySortField> = None;
        let mut open: Option<(bool, PathBuf)> = None;
        let mut pressed: Option<(f32, f32)> = None;
        let mut actions: Vec<MenuAction> = Vec::new();

        if let Some(field) = header_row(ui, width, &cols, sort) {
            header_click = Some(field);
        }
        let border = ui.theme().border.alpha(0.6);
        // 表头分隔线：左右缩进与内容对齐，两头不到头。
        ui.row().w_fill().px(ROW_PAD).children(|ui| {
            ui.column().w_fill().h(1.).bg(border).children(|_| {});
        });

        let offset = if reset_scroll { 0. } else { app.gallery_scroll };
        let viewport_h =
            (window.1 - crate::shell::title_bar::BAR_HEIGHT - HEADER_HEIGHT - 1.).max(1.);
        let first = (offset.max(0.) / ROW_HEIGHT).floor() as usize;
        let visible = (viewport_h / ROW_HEIGHT).ceil() as usize + 1;
        let start = first.saturating_sub(2);
        let end = (first + visible + 2).min(rows.len());
        let config = &app.config;
        let menus = &mut app.menu;
        let (_, scroll_area) = ui.scroll().w_fill().h_fill().children_with_response(|ui| {
            ui.column()
                .w(width)
                .h((rows.len() as f32 * ROW_HEIGHT).max(1.))
                .children(|ui| {
                    for (index, row) in rows.iter().enumerate().take(end).skip(start) {
                        let outcome = row_view(
                            ui,
                            row,
                            index,
                            width,
                            &cols,
                            locale,
                            current_year,
                            config,
                            menus,
                            dir_count,
                            false,
                            &mut actions,
                        );
                        if outcome.open.is_some() {
                            open = outcome.open;
                        }
                        if outcome.press.is_some() {
                            pressed = outcome.press;
                        }
                    }
                });
        });
        if reset_scroll {
            ui.set_scroll_offset(&scroll_area, 0.);
            app.gallery_scroll = 0.;
        } else {
            app.gallery_scroll = ui.scroll_offset(&scroll_area);
        }
        // 帧末把行放回缓存（`rows_for` 命中时 take 走、渲染方放回；与宫格 store_cards
        // 对称。缺这行曾导致列表每帧全量重建排序，审计 28·1）。
        crate::gallery::data::store_rows(app, rows);
        if let Some(anchor) = pressed {
            // 按下即登记转场意图（与宫格卡片同口径）：下一帧帧首捕获旧画面，点击时播进场动效。
            let view_key = crate::gallery::snapshot::view_key(app);
            crate::gallery::transition::press(
                app,
                view_key,
                crate::gallery::transition::Dir::Enter,
                anchor,
                crate::gallery::transition::Target::Live,
            );
        }
        if let Some(field) = header_click {
            crate::gallery::display_menu::apply_header_sort(app, field);
        }
        if let Some((dir, path)) = open {
            crate::gallery::activate_item(app, dir, path);
        }
        for action in actions {
            app.menu_action(action, ui);
        }
    });
}

/// 表头：四列可点排序（同字段翻方向，新字段设升序）。
fn header_row(
    ui: &mut Ui<'_>,
    width: f32,
    cols: &Columns,
    sort: SortSpec,
) -> Option<GallerySortField> {
    let theme = ui.theme();
    let size = theme.font_size_sm + 1.;
    let mut clicked = None;
    // 窄窗隐藏当前排序列时，标题列头代为显示激活箭头（审计 28·17），
    // 否则用户看不到当前排序依据。
    let title_active = sort.field == SortField::Title
        || (sort.field == SortField::Created && !cols.show_created)
        || (sort.field == SortField::Accessed && !cols.show_accessed);
    ui.column().w_fill().children(|ui| {
        ui.row()
            .w(width)
            .h(HEADER_HEIGHT)
            .pl(CONTENT_LEFT)
            .pr(ROW_PAD)
            .items_center()
            .children(|ui| {
                let label = t!("workspace-gallery-sort-title");
                if header_cell(
                    ui,
                    cols.title_w,
                    label,
                    title_active,
                    sort.order,
                    size,
                    &theme,
                )
                .clicked()
                {
                    clicked = Some(GallerySortField::Title);
                }
                let label = t!("workspace-gallery-col-modified");
                if header_cell(
                    ui,
                    TIME_COL,
                    label,
                    sort.field == SortField::Modified,
                    sort.order,
                    size,
                    &theme,
                )
                .clicked()
                {
                    clicked = Some(GallerySortField::Modified);
                }
                if cols.show_created {
                    let label = t!("workspace-gallery-col-created");
                    if header_cell(
                        ui,
                        TIME_COL,
                        label,
                        sort.field == SortField::Created,
                        sort.order,
                        size,
                        &theme,
                    )
                    .clicked()
                    {
                        clicked = Some(GallerySortField::Created);
                    }
                }
                if cols.show_accessed {
                    let label = t!("workspace-gallery-col-accessed");
                    if header_cell(
                        ui,
                        TIME_COL,
                        label,
                        sort.field == SortField::Accessed,
                        sort.order,
                        size,
                        &theme,
                    )
                    .clicked()
                    {
                        clicked = Some(GallerySortField::Accessed);
                    }
                }
                ui.column().w(MORE_COL).h_fill().children(|_| {});
            });
    });
    clicked
}

fn header_cell(
    ui: &mut Ui<'_>,
    width: f32,
    label: &str,
    active: bool,
    order: SortOrder,
    size: f32,
    theme: &Theme,
) -> cpui::Response {
    let key = ("gallery-list-header", label);
    let hovered = crate::ui::components::hover_shown(ui, key);
    let color = if active || hovered {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let font = Font::ui(size);
    let metrics = ui.font_system().metrics(font);
    let text_w = ui.font_system().measure(font, label);
    let scale = ui.scale_factor();
    let label_owned = label.to_owned();
    let active_icon = active.then_some(match order {
        SortOrder::Asc => IconName::ChevronUp,
        SortOrder::Desc => IconName::ChevronDown,
    });
    let response = ui
        .canvas(width, HEADER_HEIGHT)
        .aria_role(cpui::accesskit::Role::Button)
        .aria_label(label_owned.clone())
        .paint(move |p| {
            let (w, h) = p.size();
            let text_y = (h - (metrics.ascent + metrics.descent)) / 2.0;
            p.text(font, (0.0, text_y), label_owned.as_str(), color);
            if let Some(icon) = active_icon {
                let x = (text_w + 4.0).min((w - ICON_SM).max(0.0));
                let y = (h - ICON_SM) / 2.0;
                crate::ui::icons::paint(p, icon, Rect::new(x, y, ICON_SM, ICON_SM), color, scale);
            }
        });
    crate::ui::components::hover_commit(ui, key, response.hovered());
    if response.hovered() {
        ui.set_cursor(cpui::CursorIcon::Pointer);
    }
    response
}

/// 一行的交互结果：点击打开/进入与按下转场锚点。
struct RowOutcome {
    open: Option<(bool, PathBuf)>,
    press: Option<(f32, f32)>,
}

/// 一行：命中层 canvas（aria ListItem）+ 被动内容层；点击打开/进入、右键与「⋯」菜单
/// 与卡片共用同一份菜单实现。`workspace_root`（根视图工作区行）时菜单用 Workspace 目标。
#[allow(clippy::too_many_arguments)]
fn row_view(
    ui: &mut Ui<'_>,
    row: &ListRow,
    index: usize,
    width: f32,
    cols: &Columns,
    locale: aimio_i18n::Locale,
    current_year: u16,
    config: &Config,
    menus: &mut crate::ui::menu_system::MenuSystem,
    dir_count: usize,
    workspace_root: bool,
    actions: &mut Vec<MenuAction>,
) -> RowOutcome {
    let theme = ui.theme();
    let key = ("gallery-list-row", row.path.clone());
    let hovered = crate::ui::components::hover_shown(ui, &key);
    let hover_bg = nav_fill(&theme, 1.0);
    let radius = theme.radius_sm;
    let border = theme.border.alpha(0.6);
    let mut more_clicked = false;
    let mut more_rect = Rect::new(0., 0., 0., 0.);
    let (hit, _) = ui
        .column()
        .absolute()
        .left(0.)
        .top(index as f32 * ROW_HEIGHT)
        .w(width)
        .h(ROW_HEIGHT)
        .children_with_response(|ui| {
            let hit = ui
                .canvas(Sizing::FILL, Sizing::FILL)
                .aria_role(cpui::accesskit::Role::ListItem)
                .aria_label(row.name.clone())
                .paint(move |p| {
                    let (w, h) = p.size();
                    if hovered {
                        // 悬停高亮左右缩进与内容对齐；上边与分隔线各留 1px 不粘连。
                        p.rounded(
                            Rect::new(ROW_PAD, 1., (w - ROW_PAD * 2.).max(1.), (h - 3.).max(1.)),
                            radius,
                            hover_bg,
                        );
                    }
                    // 行分隔线：左右缩进与内容对齐，两头不到头。
                    p.rounded(
                        Rect::new(ROW_PAD, h - 1., (w - ROW_PAD * 2.).max(1.), 1.),
                        0.,
                        border,
                    );
                });
            ui.row()
                .absolute()
                .left(0.)
                .top(0.)
                .w(width)
                .h(ROW_HEIGHT)
                .pl(CONTENT_LEFT)
                .pr(ROW_PAD)
                .py(1.)
                .items_center()
                .children(|ui| {
                    let (clicked, rect) =
                        row_content(ui, row, cols, locale, current_year, &theme, true);
                    more_clicked = clicked;
                    more_rect = rect;
                });
            hit
        });
    crate::ui::components::hover_commit(ui, &key, hit.hovered());

    let target = if workspace_root {
        MenuTarget::Workspace(row.path.clone())
    } else if row.dir {
        MenuTarget::Folder(row.path.clone())
    } else {
        MenuTarget::Document(row.path.clone())
    };
    if more_clicked {
        // 菜单锚定在三点按钮下方、右缘对齐（不盖住按钮）。
        menus.open_anchored(&hit, more_rect, cpui::Align::End);
    }
    crate::gallery::show_card_menu(
        ui,
        config,
        target,
        MenuState { dir_count },
        &hit,
        menus,
        actions,
        crate::shell::menu::MenuOrigin::List,
    );
    let open = if hit.clicked() && !more_clicked {
        Some((row.dir, row.path.clone()))
    } else {
        None
    };
    let press = if hit.pressed() {
        let rect = hit.rect();
        Some((rect.x + rect.w / 2., rect.y + rect.h / 2.))
    } else {
        None
    };
    RowOutcome { open, press }
}

/// 被动图标（不抢行命中层的点击）。
fn passive_icon(ui: &mut Ui<'_>, name: IconName, size: f32, color: cpui::Color) {
    let scale = ui.scale_factor();
    ui.canvas(size, size).pointer_events_none().paint(move |p| {
        crate::ui::icons::paint(p, name, Rect::new(0., 0., size, size), color, scale);
    });
}

/// 行内容（图标 + 标题 + 时间列 + 「⋯」）：实时行与转场快照共用同一份渲染
/// （审计 28·9——此前快照是手写近似版，图标 16px/字号 font_size 与实时行
/// 18px/`font_size + 1` 漂移，转场首帧肉眼可见轻微「缩一下」）。
/// `interactive` 时「⋯」是可点按钮（实时行）；快照传 `false` 画静态图标。
/// 返回（「⋯」是否被点击，「⋯」矩形；静态版恒 `(false, ZERO)`）。
pub(super) fn row_content(
    ui: &mut Ui<'_>,
    row: &ListRow,
    cols: &Columns,
    locale: aimio_i18n::Locale,
    current_year: u16,
    theme: &Theme,
    interactive: bool,
) -> (bool, Rect) {
    ui.row()
        .w(cols.title_w)
        .h_fill()
        .items_center()
        .gap(8.)
        .children(|ui| {
            passive_icon(
                ui,
                if row.dir {
                    IconName::Folder
                } else {
                    IconName::FileText
                },
                18.,
                theme.muted_foreground,
            );
            ui.text(row.name.clone())
                .text_size(theme.font_size + 1.)
                .text_color(theme.foreground)
                .truncate();
        });
    time_cell(ui, row.modified, current_year, locale, theme);
    if cols.show_created {
        time_cell(ui, row.created, current_year, locale, theme);
    }
    if cols.show_accessed {
        time_cell(ui, row.accessed, current_year, locale, theme);
    }
    let mut clicked = false;
    let mut rect = Rect::new(0., 0., 0., 0.);
    ui.row()
        .w(MORE_COL)
        .h_fill()
        .items_center()
        .justify_center()
        .children(|ui| {
            if interactive {
                let more = crate::ui::components::icon_button(ui, IconName::More, t!("menu-more"));
                rect = more.rect();
                clicked = more.clicked();
            } else {
                passive_icon(ui, IconName::More, 18., theme.muted_foreground);
            }
        });
    (clicked, rect)
}

pub(super) fn time_cell(
    ui: &mut Ui<'_>,
    secs: Option<u64>,
    current_year: u16,
    locale: aimio_i18n::Locale,
    theme: &Theme,
) {
    let text = format_time(local_time(secs), current_year, locale);
    ui.column()
        .w(TIME_COL)
        .h_fill()
        .justify_center()
        .children(|ui| {
            ui.text(text)
                .text_size(theme.font_size)
                .text_color(theme.muted_foreground)
                .truncate();
        });
}
