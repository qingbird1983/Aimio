//! 查看器底部工具条、顶部信息胶囊与旋转/翻转弹出面板（Q-245）。
//!
//! 视觉沿用 lightbox 覆盖层 tokens（`lightbox_fg` / `lightbox_scrim`）；按钮均为圆形命中 +
//! tooltip + `Role::Button` 无障碍名，禁用项置灰但仍显示提示。

use aimio_i18n::t;
use aimio_markdown::media::image::viewer::Orientation;
use cpui::accesskit::Role;
use cpui::{Color, IconName, Key, Sizing, Ui};

use crate::ui::tokens;

const BTN: f32 = 32.0;
const ICON: f32 = 16.0;
/// 工具条高度（按钮 32 + 上下 padding 6×2）与底部距离；旋转菜单据此定位。
pub(crate) const BAR_H: f32 = 44.0;
pub(crate) const BAR_BOTTOM: f32 = 24.0;
const MENU_W: f32 = 188.0;
const MENU_ROW_H: f32 = 30.0;
const MENU_ITEMS: usize = 5;

pub(crate) struct ToolbarView {
    /// 当前显示比例（四舍五入整数百分比；相对原图 1:1 像素）。
    pub scale_percent: i32,
    /// 当前项序号（从 1 起；无图集/单图表为 1）。
    pub index: usize,
    /// 总项数（至少 1；<=1 时上一张/下一张禁用）。
    pub total: usize,
    /// 内容就绪（加载中/失败时禁用缩放、适应、旋转）。
    pub content_ready: bool,
    /// 静态位图才可旋转/翻转（GIF 与图表禁用）。
    pub can_orient: bool,
    /// 本地源文件存在才可打开（远程/data URL/图表禁用）。
    pub can_open_source: bool,
    pub rotate_menu_open: bool,
    pub orientation: Orientation,
    pub window: (f32, f32),
}

#[derive(Default)]
pub(crate) struct ToolbarActions {
    pub close: bool,
    pub switch_delta: i32,
    pub zoom_factor: f32,
    pub fit: bool,
    pub actual: bool,
    pub toggle_rotate_menu: bool,
    pub open_source: bool,
    /// 旋转与翻转菜单选中结果（应用后关闭弹出面板）。
    pub orientation: Option<Orientation>,
}

/// 顶部中上图片信息胶囊（`文件名 · alt` 或图表名）；过长省略，tooltip 显示完整文本。
pub(crate) fn header(ui: &mut Ui<'_>, window_w: f32, text: &str, full: &str) {
    let fg = tokens::lightbox_fg();
    ui.row()
        .absolute()
        .top(16.)
        .left(0.)
        .w(window_w)
        .justify_center()
        .children(|ui| {
            let (_, pill) = ui
                .row()
                .rounded(16.)
                .bg(tokens::lightbox_panel())
                .border(1., fg.alpha(0.18))
                .px(14.)
                .py(6.)
                .children_with_response(|ui| {
                    ui.text(text).text_color(fg).text_size(13.);
                });
            if full != text {
                ui.tooltip(&pill, full);
            }
        });
}

/// 指针是否落在底部工具条（含展开的旋转菜单）或其预留带内；用于避免按钮点击误触遮罩关闭。
pub(crate) fn on_toolbar(pointer: (f32, f32), window: (f32, f32), rotate_menu: bool) -> bool {
    let (ww, wh) = window;
    if pointer.1 >= wh - BAR_BOTTOM - BAR_H {
        let half = ((ww * 0.5) - 8.0).max(0.0);
        // 工具条居中胶囊宽度随项数变化；保守取中间大半宽度，两侧仍算遮罩。
        let toolbar_half = half.min(240.0);
        if (pointer.0 - ww * 0.5).abs() <= toolbar_half {
            return true;
        }
    }
    if rotate_menu {
        let menu_h = MENU_ITEMS as f32 * MENU_ROW_H + 8.0;
        let left = ((ww - MENU_W) * 0.5).max(8.0);
        let top = (wh - BAR_BOTTOM - BAR_H - 8.0 - menu_h).max(8.0);
        if pointer.0 >= left
            && pointer.0 <= left + MENU_W
            && pointer.1 >= top
            && pointer.1 <= top + menu_h
        {
            return true;
        }
    }
    false
}

/// 底部居中工具条。`actions` 只记录本次点击，由调用方应用到查看器状态。
pub(crate) fn toolbar(ui: &mut Ui<'_>, view: &ToolbarView, actions: &mut ToolbarActions) {
    let fg = tokens::lightbox_fg();
    let nav_ok = view.total > 1;
    let zoom_ok = view.content_ready;
    let pct = format!("{}%", view.scale_percent);
    ui.row()
        .absolute()
        .bottom(BAR_BOTTOM)
        .left(0.)
        .w(view.window.0)
        .justify_center()
        .children(|ui| {
            ui.row()
                .rounded(18.)
                .bg(tokens::lightbox_panel())
                .border(1., fg.alpha(0.18))
                .px(8.)
                .py(6.)
                .gap(4.)
                .items_center()
                .children(|ui| {
                    if overlay_button(ui, t!("preview-lightbox-prev"), BTN, nav_ok, |ui, color| {
                        icons::icon(ui, IconName::ChevronLeft, ICON, color);
                    }) && nav_ok
                    {
                        actions.switch_delta = -1;
                    }
                    ui.column()
                        .w(48.)
                        .h(BTN)
                        .justify_center()
                        .items_center()
                        .children(|ui| {
                            ui.text(format!("{}/{}", view.index, view.total))
                                .text_color(fg)
                                .text_size(13.);
                        });
                    if overlay_button(ui, t!("preview-lightbox-next"), BTN, nav_ok, |ui, color| {
                        icons::icon(ui, IconName::ChevronRight, ICON, color);
                    }) && nav_ok
                    {
                        actions.switch_delta = 1;
                    }
                    separator(ui);
                    if overlay_button(
                        ui,
                        t!("preview-lightbox-zoom-out"),
                        BTN,
                        zoom_ok,
                        |ui, c| {
                            icons::icon(ui, IconName::ZoomOut, ICON, c);
                        },
                    ) && zoom_ok
                    {
                        actions.zoom_factor = 1.0 / 1.25;
                    }
                    if overlay_button(
                        ui,
                        t!("preview-lightbox-actual-size"),
                        56.0,
                        zoom_ok,
                        |ui, c| {
                            ui.text(pct.as_str()).text_color(c).text_size(13.);
                        },
                    ) && zoom_ok
                    {
                        actions.actual = true;
                    }
                    if overlay_button(ui, t!("preview-lightbox-zoom-in"), BTN, zoom_ok, |ui, c| {
                        icons::icon(ui, IconName::ZoomIn, ICON, c);
                    }) && zoom_ok
                    {
                        actions.zoom_factor = 1.25;
                    }
                    if overlay_button(ui, t!("preview-lightbox-fit"), BTN, zoom_ok, |ui, c| {
                        icons::icon(ui, IconName::Expand, ICON, c);
                    }) && zoom_ok
                    {
                        actions.fit = true;
                    }
                    separator(ui);
                    if overlay_button(
                        ui,
                        t!("preview-lightbox-transform"),
                        BTN,
                        zoom_ok && view.can_orient,
                        |ui, c| {
                            icons::icon(ui, IconName::RotateCcw, ICON, c);
                        },
                    ) && zoom_ok
                        && view.can_orient
                    {
                        actions.toggle_rotate_menu = true;
                    }
                    if overlay_button(
                        ui,
                        t!("preview-lightbox-open-source"),
                        BTN,
                        view.can_open_source,
                        |ui, c| {
                            icons::icon(ui, IconName::FolderOpen, ICON, c);
                        },
                    ) && view.can_open_source
                    {
                        actions.open_source = true;
                    }
                    if overlay_button(ui, t!("preview-lightbox-close"), BTN, true, |ui, c| {
                        icons::icon(ui, IconName::Close, ICON, c);
                    }) {
                        actions.close = true;
                    }
                });
        });
    if view.rotate_menu_open {
        rotate_menu(ui, view, actions);
    }
}

fn separator(ui: &mut Ui<'_>) {
    let fg = tokens::lightbox_fg();
    ui.column().w(1.).h(18.).bg(fg.alpha(0.2)).children(|_| {});
}

/// 旋转与翻转弹出面板（工具条按钮上方居中）。
fn rotate_menu(ui: &mut Ui<'_>, view: &ToolbarView, actions: &mut ToolbarActions) {
    let fg = tokens::lightbox_fg();
    let (ww, wh) = view.window;
    let menu_h = MENU_ITEMS as f32 * MENU_ROW_H + 8.0;
    let left = ((ww - MENU_W) * 0.5).max(8.0);
    let top = (wh - BAR_BOTTOM - BAR_H - 8.0 - menu_h).max(8.0);
    let orientation = view.orientation;
    let mut chosen: Option<Orientation> = None;
    ui.column()
        .absolute()
        .left(left)
        .top(top)
        .w(MENU_W)
        .p(4.)
        .rounded(10.)
        .bg(tokens::lightbox_panel())
        .border(1., fg.alpha(0.22))
        .children(|ui| {
            let items: [(Orientation, String); MENU_ITEMS] = [
                (
                    orientation.rotate_cw(),
                    t!("preview-lightbox-rotate-cw").to_string(),
                ),
                (
                    orientation.rotate_ccw(),
                    t!("preview-lightbox-rotate-ccw").to_string(),
                ),
                (
                    orientation.rotate_180(),
                    t!("preview-lightbox-rotate-180").to_string(),
                ),
                (
                    orientation.flipped_h(),
                    t!("preview-lightbox-flip-h").to_string(),
                ),
                (
                    orientation.flipped_v(),
                    t!("preview-lightbox-flip-v").to_string(),
                ),
            ];
            for (result, label) in items {
                if menu_row(ui, &label) {
                    chosen = Some(result);
                }
            }
        });
    if let Some(result) = chosen {
        actions.orientation = Some(result);
    }
}

fn menu_row(ui: &mut Ui<'_>, label: &str) -> bool {
    let fg = tokens::lightbox_fg();
    let width = ui.available_width().max(1.0);
    let aria = label.to_owned();
    let (hit, _) = ui
        .row()
        .w(width)
        .h(MENU_ROW_H)
        .px(10.)
        .items_center()
        .rounded(6.)
        .hover(|style| style.bg(fg.alpha(0.12)))
        .children_with_response(|ui| {
            ui.text(label).text_color(fg).text_size(13.);
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w_fill()
                .h_fill()
                .children_with_response(|ui| {
                    ui.canvas(Sizing::FILL, Sizing::FILL)
                        .rounded(6.)
                        .focusable()
                        .keys(&[Key::Enter, Key::Space])
                        .aria_role(Role::Button)
                        .aria_label(aria)
                        .paint(|_| {})
                })
                .0
        });
    crate::ui::components::activated(ui, &hit)
}

/// 圆形覆盖层按钮（沿用旧 lightbox 按钮样式；禁用态置灰且不可点）。
fn overlay_button(
    ui: &mut Ui<'_>,
    hint: impl std::fmt::Display,
    size: f32,
    enabled: bool,
    draw: impl FnOnce(&mut Ui<'_>, Color),
) -> bool {
    let fg = tokens::lightbox_fg();
    let color = if enabled { fg } else { fg.alpha(0.35) };
    let label = hint.to_string();
    let aria = label.clone();
    let bg = if enabled {
        fg.alpha(0.12)
    } else {
        fg.alpha(0.05)
    };
    let (hit, _) = ui
        .row()
        .w(size)
        .h(size)
        .rounded(size / 2.0)
        .justify_center()
        .items_center()
        .bg(bg)
        .hover(|style| style.bg(if enabled { fg.alpha(0.24) } else { bg }))
        .children_with_response(|ui| {
            draw(ui, color);
            ui.column()
                .absolute()
                .left(0.)
                .top(0.)
                .w_fill()
                .h_fill()
                .children_with_response(|ui| {
                    ui.canvas(Sizing::FILL, Sizing::FILL)
                        .rounded(size / 2.0)
                        .focusable()
                        .keys(&[Key::Enter, Key::Space])
                        .aria_role(Role::Button)
                        .aria_label(aria)
                        .paint(|_| {})
                })
                .0
        });
    ui.tooltip(&hit, label.as_str());
    enabled && crate::ui::components::activated(ui, &hit)
}

use crate::ui::icons;
