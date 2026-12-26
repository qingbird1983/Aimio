//! 菜单面板与二级子菜单浮层的绘制（Phase-16；自 `menu_system.rs` 拆出守体积）。

use cpui::accesskit::Role;
use cpui::{Font, Id, Key, Place, Rect, Response, Style, Ui, Widget};

use crate::ui::menu_row::MenuRowWidget;
use crate::ui::menu_system::{
    Entry, ICON_GAP, Item, PANEL_PAD, ROW_HEIGHT, ROW_PAD_X, SHORTCUT_GAP,
};
use crate::ui::motion;
use crate::ui::tokens::nav_fill;

pub(super) fn panel_width<T>(
    ui: &Ui<'_>,
    entries: &[Entry<'_, T>],
    font: Font,
    small: Font,
    icon_slot: f32,
    any_icon: bool,
) -> f32 {
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Item(item, _) => {
                let mut w = ROW_PAD_X * 2.0;
                if any_icon {
                    w += icon_slot + ICON_GAP;
                }
                w += ui.font_system().measure(font, &item.label);
                if let Some(hint) = &item.shortcut {
                    w += SHORTCUT_GAP + ui.font_system().measure(small, hint);
                }
                if item.checked || item.submenu {
                    w += icon_slot + ICON_GAP;
                }
                w
            }
            Entry::Header(label) => ROW_PAD_X * 2.0 + ui.font_system().measure(small, label),
            Entry::Submenu { label, .. } => {
                let mut w = ROW_PAD_X * 2.0;
                if any_icon {
                    w += icon_slot + ICON_GAP;
                }
                w + ui.font_system().measure(font, label) + icon_slot + ICON_GAP
            }
            Entry::Separator | Entry::Custom(_) => 0.0,
        })
        .fold(0.0f32, f32::max)
}

pub(super) struct PanelState<'c, T> {
    pub(super) chosen: Option<T>,
    pub(super) rows: Vec<Response>,
    /// 本帧渲染到的子菜单行（父行矩形, 子菜单条目），按声明顺序编号。
    pub(super) submenus: Vec<(Rect, Vec<Entry<'c, T>>)>,
    /// 本帧悬停/点击的子菜单行编号。
    pub(super) hovered_submenu: Option<usize>,
    /// 本帧是否悬停了普通项（悬停普通项收起已展开的子菜单）。
    pub(super) hovered_item: bool,
    /// 本帧活动行（悬停优先、其次键盘焦点）在 `rows` 里的下标（Q-204：游走高亮的目标）。
    pub(super) active: Option<usize>,
}

pub(super) struct MenuPanelWidget<'c, 's, T> {
    pub(super) place: Place,
    pub(super) panel_w: f32,
    pub(super) inner_w: f32,
    pub(super) entries: Vec<Entry<'c, T>>,
    pub(super) any_icon: bool,
    /// 进入/退出进度 0..1（Q-204-A）：透明度即进度。
    pub(super) progress: f32,
    /// 本帧位移（像素；父菜单向下滑入、子菜单向右滑入），由 [`motion::slot`] 换算。
    pub(super) slide: (f32, f32),
    /// 关闭淡出中只绘制不响应指针/键盘，点击不产生选中。
    pub(super) interactive: bool,
    /// 上一帧活动行的局部纵坐标；高亮块从这里滑向本帧的活动行（Q-204）。
    pub(super) lit_y: Option<f32>,
    /// 高亮弹簧的键：主菜单 `(key, 0)`，子菜单 `(key, 子菜单下标 + 1)`。
    pub(super) lit_key: (Id, usize),
    pub(super) state: &'s mut PanelState<'c, T>,
}

impl<'c, T> Widget for MenuPanelWidget<'c, '_, T> {
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let MenuPanelWidget {
            place,
            panel_w,
            inner_w,
            entries,
            any_icon,
            progress,
            slide,
            interactive,
            lit_y,
            lit_key,
            state,
        } = self;
        let progress = progress.clamp(0., 1.);
        let scale = ui.scale_factor();
        let theme = ui.theme();
        let (_, response) = ui
            .overlay(place)
            .style(
                Style::column()
                    .w(panel_w)
                    .p(PANEL_PAD)
                    .gap(0.0)
                    .bg(theme.surface)
                    .border(1, theme.border)
                    // 与原生 cpui `menu_panel` 同圆角（theme.radius 8；不用 radius_lg）。
                    .rounded(theme.radius)
                    .shadow(16, 4, theme.shadow)
                    .opacity(progress)
                    .offset(slide.0, slide.1),
            )
            .children_with_response(|ui| {
                // 单一高亮块：在行之前绘制、按弹簧纵向游走（Q-204：面板高亮平滑游走）。
                if let Some(target) = lit_y {
                    let theme = ui.theme();
                    let y = motion::glide(ui, ("menu-lit", lit_key), target);
                    ui.row()
                        .absolute()
                        .left(0.0)
                        .top(y)
                        .w(inner_w)
                        .h(ROW_HEIGHT)
                        .rounded(theme.radius_sm)
                        .bg(nav_fill(&theme, 1.0));
                }
                for entry in entries {
                    match entry {
                        Entry::Item(spec, value) => {
                            let aria = spec.label.clone();
                            let disabled = spec.disabled;
                            let row = ui
                                .add(MenuRowWidget {
                                    spec,
                                    width: inner_w,
                                    any_icon,
                                    scale,
                                })
                                .aria_role(Role::MenuItem)
                                .aria_label(aria.as_str())
                                .tab_stop(false)
                                .disabled(disabled)
                                .response();
                            if disabled {
                                continue;
                            }
                            let row_index = state.rows.len();
                            if interactive && row.hovered() {
                                // 悬停普通项：收起已展开的子菜单。
                                state.hovered_item = true;
                            }
                            if row.hovered() || (row.focused() && state.active.is_none()) {
                                state.active = Some(row_index);
                            }
                            let activated = interactive
                                && (row.clicked()
                                    || (row.focused()
                                        && (ui.key_pressed_on(&row, Key::Enter)
                                            || ui.key_pressed_on(&row, Key::Space))));
                            if activated && state.chosen.is_none() {
                                state.chosen = Some(value);
                            }
                            state.rows.push(row);
                        }
                        Entry::Separator => {
                            ui.column().w_fill().py(4.0).children(|ui| {
                                ui.separator();
                            });
                        }
                        Entry::Header(label) => {
                            ui.column()
                                .w(inner_w)
                                .px(ROW_PAD_X)
                                .pt(6.0)
                                .pb(2.0)
                                .children(|ui| {
                                    let size = ui.theme().font_size_sm;
                                    ui.text(label).text_size(size).muted();
                                });
                        }
                        Entry::Submenu {
                            label,
                            entries: sub_entries,
                        } => {
                            let spec = Item::new(label.clone()).submenu();
                            let aria = spec.label.clone();
                            let row = ui
                                .add(MenuRowWidget {
                                    spec,
                                    width: inner_w,
                                    any_icon,
                                    scale,
                                })
                                .aria_role(Role::MenuItem)
                                .aria_label(aria.as_str())
                                .tab_stop(false)
                                .response();
                            let index = state.submenus.len();
                            let row_index = state.rows.len();
                            if row.hovered() || (row.focused() && state.active.is_none()) {
                                state.active = Some(row_index);
                            }
                            // 键盘激活与普通项同口径（审计 28·7）：焦点在父行上按
                            // Enter/Space 也展开子菜单，无鼠标路径可达。
                            let activated = interactive
                                && (row.clicked()
                                    || (row.focused()
                                        && (ui.key_pressed_on(&row, Key::Enter)
                                            || ui.key_pressed_on(&row, Key::Space))));
                            if interactive && (row.hovered() || activated) {
                                state.hovered_submenu = Some(index);
                            }
                            state.submenus.push((row.rect(), sub_entries));
                            state.rows.push(row);
                        }
                        Entry::Custom(f) => {
                            let state = &mut *state;
                            ui.column().w(inner_w).children(|ui| {
                                if interactive
                                    && let Some(value) = f(ui)
                                    && state.chosen.is_none()
                                {
                                    state.chosen = Some(value);
                                }
                            });
                        }
                    }
                }
            });
        response
    }
}
