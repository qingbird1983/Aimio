//! 应用层菜单与下拉面板（P3 自研，替代 cpui `dropdown_menu` / `context_menu` / `menu_item`）。
//!
//! 打开状态集中在 [`MenuSystem`]（挂在 `App::menu`），同一时刻只开一个菜单；面板与行都由
//! `Painter` 自绘（`ui/buttons.rs` 同口径：18px 图标、1.25 笔画、`nav_fill` 高亮），浮层用
//! cpui 公开 `Ui::overlay` + `Place` 定位（自动翻转/钳制在窗口内），外加全屏透明遮罩接外部
//! 点击。键盘：菜单项行聚焦后 Up/Down/Home/End 移动、Enter/Space 选中、Esc 关闭并归还焦点。
//!
//! 用法：
//! - 下拉（点击触发器开合）：[`dropdown`]；
//! - 右键（目标上按次键打开）：[`context`]；任意点打开用 [`MenuSystem::open_at`]。
//!
//! 菜单项内容通过 [`MenuBuilder`] 声明；[`MenuBuilder::custom`] 可插入自定义内容（如顶栏
//! 「更多」的页宽分段、带 logo 的下拉行），其闭包返回 `Option<T>` 作为选中结果。

use std::fmt::Display;

use cpui::accesskit::Role;
use cpui::{
    Align, Font, IconName, Id, Key, Place, Rect, Response, Side, Sizing, Style, Ui, Widget,
};

use crate::ui::menu_row::MenuRowWidget;

const MENU_MIN_WIDTH: f32 = 192.0;
const PANEL_PAD: f32 = 4.0;
pub(super) const ROW_HEIGHT: f32 = 30.0;
pub(super) const ROW_PAD_X: f32 = 8.0;
pub(super) const ICON_GAP: f32 = 8.0;
const SHORTCUT_GAP: f32 = 16.0;

/// 应用级菜单状态（唯一打开项；加在 `App` 上）。
#[derive(Default)]
pub(crate) struct MenuSystem {
    open: Option<OpenMenu>,
    frame: u64,
}

struct OpenMenu {
    key: Id,
    anchor: Rect,
    point: Option<(f32, f32)>,
    align: Align,
    just_opened: bool,
    focus_taken: bool,
    return_focus: Option<Response>,
    seen: u64,
}

impl MenuSystem {
    /// 每帧（每个 pass）开头调用：推进帧号，供 `end_frame` 清理未再声明的菜单。
    pub(crate) fn begin_frame(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    /// `App::ui` 结尾调用：本帧没有再声明的打开菜单自动关闭（目标被滚出/切页）。
    pub(crate) fn end_frame(&mut self) {
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.seen != self.frame)
        {
            self.open = None;
        }
    }

    /// 在指定点打开右键式菜单（卡片「⋯」等程序化入口）：`target` 的 id 作为菜单键。
    pub(crate) fn open_at(&mut self, target: &Response, at: (f32, f32)) {
        self.open = Some(OpenMenu {
            key: target.id(),
            anchor: target.rect(),
            point: Some(at),
            align: Align::Start,
            just_opened: true,
            focus_taken: false,
            return_focus: Some(*target),
            seen: self.frame,
        });
    }

    /// 该目标对应的右键/下拉菜单当前是否打开。
    pub(crate) fn is_open_on(&self, target: &Response) -> bool {
        self.is_open(target.id())
    }

    fn is_open(&self, key: Id) -> bool {
        self.open.as_ref().is_some_and(|open| open.key == key)
    }

    fn open_dropdown(&mut self, trigger: &Response, align: Align) {
        self.open = Some(OpenMenu {
            key: trigger.id(),
            anchor: trigger.rect(),
            point: None,
            align,
            just_opened: true,
            focus_taken: false,
            return_focus: trigger.focused().then_some(*trigger),
            seen: self.frame,
        });
    }
}

/// 菜单项声明（构建期数据；渲染由菜单系统完成）。
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(super) label: String,
    pub(super) icon: Option<IconName>,
    pub(super) shortcut: Option<String>,
    pub(super) danger: bool,
    pub(super) disabled: bool,
    pub(super) icon_lit: bool,
}

impl Item {
    pub(crate) fn new(label: impl Display) -> Self {
        Self {
            label: label.to_string(),
            icon: None,
            shortcut: None,
            danger: false,
            disabled: false,
            icon_lit: false,
        }
    }

    pub(crate) fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub(crate) fn shortcut_if(mut self, hint: Option<String>) -> Self {
        if let Some(hint) = hint {
            self.shortcut = Some(hint);
        }
        self
    }

    pub(crate) fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// 当前项：图标停在墨色（如顶栏「更多」的译文/对照当前视图）。
    pub(crate) fn icon_lit(mut self) -> Self {
        self.icon_lit = true;
        self
    }
}

type CustomFn<'c, T> = Box<dyn for<'a> FnOnce(&mut Ui<'a>) -> Option<T> + 'c>;

enum Entry<'c, T> {
    Item(Item, T),
    Separator,
    Custom(CustomFn<'c, T>),
}

/// 菜单内容构建器：在 [`dropdown`] / [`context`] 的闭包里逐项声明。
pub(crate) struct MenuBuilder<'c, T> {
    entries: Vec<Entry<'c, T>>,
    width: Option<f32>,
}

impl<'c, T> MenuBuilder<'c, T> {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            width: None,
        }
    }

    pub(crate) fn item(&mut self, item: Item, value: T) {
        self.entries.push(Entry::Item(item, value));
    }

    pub(crate) fn separator(&mut self) {
        self.entries.push(Entry::Separator);
    }

    /// 自定义一段内容；闭包返回 `Some(value)` 视为选中该值并关闭菜单。
    pub(crate) fn custom(&mut self, f: impl for<'a> FnOnce(&mut Ui<'a>) -> Option<T> + 'c) {
        self.entries.push(Entry::Custom(Box::new(f)));
    }

    /// 固定面板宽度（默认按菜单项内容与最小宽 192 计算；设置类下拉按触发器宽）。
    pub(crate) fn width(&mut self, width: f32) {
        self.width = Some(width);
    }
}

/// 下拉菜单：点击 `trigger` 打开，锚定在触发器下方/对齐；选中返回 `Some(T)`。
pub(crate) fn dropdown<'c, T>(
    ui: &mut Ui<'_>,
    menus: &mut MenuSystem,
    trigger: &Response,
    align: Align,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    let key = trigger.id();
    if menus.is_open(key) {
        if let Some(open) = menus.open.as_mut() {
            open.anchor = trigger.rect();
            open.align = align;
        }
    } else if menus.open.is_none() && trigger.clicked() {
        menus.open_dropdown(trigger, align);
    } else {
        return None;
    }
    render_open(ui, menus, body)
}

/// 上下文菜单：在 `target` 上按次键打开（位置取指针），或经 [`MenuSystem::open_at`] 预设打开。
pub(crate) fn context<'c, T>(
    ui: &mut Ui<'_>,
    menus: &mut MenuSystem,
    target: &Response,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    let key = target.id();
    if !menus.is_open(key) {
        if menus.open.is_none() && target.secondary_clicked() {
            let rect = target.rect();
            let at = ui
                .pointer()
                .unwrap_or((rect.x + rect.w / 2.0, rect.y + rect.h / 2.0));
            menus.open = Some(OpenMenu {
                key,
                anchor: rect,
                point: Some(at),
                align: Align::Start,
                just_opened: true,
                focus_taken: false,
                return_focus: Some(*target),
                seen: menus.frame,
            });
        } else {
            return None;
        }
    }
    render_open(ui, menus, body)
}

/// 自定义内容中的一行菜单项：与标准项同一绘制/ARIA/键盘激活口径（供菜单内展开分组）。
/// 返回 `true` 表示选中（点击，或聚焦后 Enter/Space）；禁用项恒为 `false`。
pub(crate) fn custom_item(ui: &mut Ui<'_>, item: Item, width: f32, any_icon: bool) -> bool {
    let aria = item.label.clone();
    let disabled = item.disabled;
    let scale = ui.scale_factor();
    let row = ui
        .add(MenuRowWidget {
            spec: item,
            width,
            any_icon,
            scale,
        })
        .aria_role(Role::MenuItem)
        .aria_label(aria.as_str())
        .tab_stop(false)
        .disabled(disabled)
        .response();
    if disabled {
        return false;
    }
    row.clicked()
        || (row.focused()
            && (ui.key_pressed_on(&row, Key::Enter) || ui.key_pressed_on(&row, Key::Space)))
}

fn close_menu(ui: &mut Ui<'_>, menus: &mut MenuSystem) {
    let Some(open) = menus.open.take() else {
        return;
    };
    if open.focus_taken {
        // 关闭前清掉菜单行上的焦点；可聚焦的目标（编辑器/按钮）再接回焦点，
        // 不可聚焦的目标（侧栏行/卡片命中层）只清不挂空焦点。
        ui.clear_focus();
        if let Some(target) = open.return_focus {
            ui.focus(&target);
        }
    }
    ui.request_repaint();
}

fn render_open<'c, T>(
    ui: &mut Ui<'_>,
    menus: &mut MenuSystem,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    // 本帧被声明：刷新 seen，取当前关闭/定位所需状态。
    let open = menus.open.as_mut()?;
    open.seen = menus.frame;
    let anchor = open.anchor;
    let point = open.point;
    let align = open.align;

    if ui.input().keys.contains(&Key::Escape) {
        ui.take_key(Key::Escape);
        close_menu(ui, menus);
        return None;
    }

    // 全屏透明遮罩：接住外部按下并关闭（不触发下层控件）。
    let (win_w, win_h) = ui.window_size();
    let mut outside = false;
    ui.overlay(Place::Fill)
        .style(Style::column().w(win_w).h(win_h))
        .children(|ui| {
            let mask = ui.canvas(Sizing::FILL, Sizing::FILL).paint(|_| {});
            if mask.pressed() || mask.secondary_clicked() {
                outside = true;
            }
        });
    if outside {
        close_menu(ui, menus);
        return None;
    }

    let mut builder = MenuBuilder::new();
    body(&mut builder);
    let MenuBuilder { entries, width } = builder;

    let theme = ui.theme();
    let font = Font::ui(theme.font_size);
    let small = Font::ui(theme.font_size_sm);
    let icon_slot = crate::ui::tokens::nav_icon_slot(&theme);
    let any_icon = entries
        .iter()
        .any(|entry| matches!(entry, Entry::Item(item, _) if item.icon.is_some()));
    let max_row_w = entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Item(item, _) => Some(item),
            _ => None,
        })
        .map(|item| {
            let mut w = ROW_PAD_X * 2.0;
            if any_icon {
                w += icon_slot + ICON_GAP;
            }
            w += ui.font_system().measure(font, &item.label);
            if let Some(hint) = &item.shortcut {
                w += SHORTCUT_GAP + ui.font_system().measure(small, hint);
            }
            w
        })
        .fold(0.0f32, f32::max);
    let panel_w = width.unwrap_or((max_row_w + 2.0 * PANEL_PAD).max(MENU_MIN_WIDTH));
    let inner_w = (panel_w - 2.0 * PANEL_PAD).max(0.0);
    let place = match point {
        Some((x, y)) => Place::At(x, y),
        None => Place::Anchored {
            anchor,
            side: Side::Bottom,
            align,
        },
    };

    let mut state = PanelState {
        chosen: None,
        rows: Vec::new(),
    };
    let widget = MenuPanelWidget {
        place,
        inner_w,
        panel_w,
        entries,
        any_icon,
        state: &mut state,
    };
    let _ = ui.add(widget).aria_role(Role::Menu).response();

    let just_opened = menus.open.as_ref().is_some_and(|open| open.just_opened);
    let focused_pos = state.rows.iter().position(|row| row.focused());
    if let Some(open) = menus.open.as_mut() {
        open.just_opened = false;
        if !state.rows.is_empty() {
            open.focus_taken = true;
        }
    }

    if let Some(value) = state.chosen.take() {
        close_menu(ui, menus);
        return Some(value);
    }

    // 键盘导航（焦点在菜单项行上时；方向键由行画布的 keys 接管）。
    let mut moved = false;
    if let Some(pos) = focused_pos {
        let row = &state.rows[pos];
        let count = state.rows.len();
        let target = if ui.key_pressed_on(row, Key::Down) {
            Some((pos + 1) % count)
        } else if ui.key_pressed_on(row, Key::Up) {
            Some((pos + count - 1) % count)
        } else if ui.key_pressed_on(row, Key::Home) {
            Some(0)
        } else if ui.key_pressed_on(row, Key::End) {
            Some(count - 1)
        } else {
            None
        };
        if let Some(target) = target {
            if target != pos {
                ui.focus(&state.rows[target]);
            }
            moved = true;
        }
    }
    if !moved && !state.rows.is_empty() {
        if just_opened || focused_pos.is_none() {
            let target = state.rows.iter().position(|row| row.hovered()).unwrap_or(0);
            ui.focus(&state.rows[target]);
        } else if let Some(hovered) = state.rows.iter().find(|row| row.hovered())
            && !hovered.focused()
        {
            // 悬停跟随焦点：菜单只保留一行高亮。
            ui.focus(hovered);
        }
    }
    None
}

struct PanelState<T> {
    chosen: Option<T>,
    rows: Vec<Response>,
}

struct MenuPanelWidget<'c, 's, T> {
    place: Place,
    panel_w: f32,
    inner_w: f32,
    entries: Vec<Entry<'c, T>>,
    any_icon: bool,
    state: &'s mut PanelState<T>,
}

impl<T> Widget for MenuPanelWidget<'_, '_, T> {
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let MenuPanelWidget {
            place,
            panel_w,
            inner_w,
            entries,
            any_icon,
            state,
        } = self;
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
                    .rounded(theme.radius_lg)
                    .shadow(16, 4, theme.shadow),
            )
            .children_with_response(|ui| {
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
                            let activated = row.clicked()
                                || (row.focused()
                                    && (ui.key_pressed_on(&row, Key::Enter)
                                        || ui.key_pressed_on(&row, Key::Space)));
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
                        Entry::Custom(f) => {
                            let state = &mut *state;
                            ui.column().w(inner_w).children(|ui| {
                                if let Some(value) = f(ui)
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

#[cfg(test)]
#[path = "menu_system_tests.rs"]
mod tests;
