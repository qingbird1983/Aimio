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
use cpui::{Align, Font, IconName, Id, Key, Place, Rect, Response, Side, Sizing, Style, Ui};

use crate::ui::menu_panel::{MenuPanelWidget, PanelState, panel_width};
use crate::ui::menu_row::MenuRowWidget;
use crate::ui::motion;

pub(super) const MENU_MIN_WIDTH: f32 = 192.0;
pub(super) const PANEL_PAD: f32 = 4.0;
pub(super) const ROW_HEIGHT: f32 = 30.0;
pub(super) const ROW_PAD_X: f32 = 8.0;
pub(super) const ICON_GAP: f32 = 8.0;
pub(super) const SHORTCUT_GAP: f32 = 16.0;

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
    /// 关闭淡出中（Q-204-A）：只绘制不接输入，进度归零后本体才丢弃。
    closing: bool,
    /// 进场动画已启动（Q-204-A）：首帧先以 0 落位，之后才向打开态推进。
    entered: bool,
    focus_taken: bool,
    return_focus: Option<Response>,
    /// 当前展开的子菜单行编号（跨帧保持，指针在二级面板上时不收起）。
    submenu: Option<usize>,
    /// 主菜单活动行的局部纵坐标（Q-204：游走高亮块跨帧保持位置）。
    lit_y: Option<f32>,
    /// 子菜单活动行的局部纵坐标（同上）。
    sub_lit_y: Option<f32>,
    seen: u64,
}

#[path = "menu_system_controls.rs"]
mod controls;

/// 菜单项声明（构建期数据；渲染由菜单系统完成）。
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(super) label: String,
    pub(super) icon: Option<IconName>,
    pub(super) shortcut: Option<String>,
    pub(super) danger: bool,
    pub(super) disabled: bool,
    pub(super) icon_lit: bool,
    /// 行尾勾选标记（当前视图 / 排序字段 / 方向等）。
    pub(super) checked: bool,
    /// 行尾右箭头（子菜单父行）。
    pub(super) submenu: bool,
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
            checked: false,
            submenu: false,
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

    /// 勾选态（行尾 ✓）。
    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// 子菜单父行（行尾右箭头）。
    pub(crate) fn submenu(mut self) -> Self {
        self.submenu = true;
        self
    }
}

type CustomFn<'c, T> = Box<dyn for<'a> FnOnce(&mut Ui<'a>) -> Option<T> + 'c>;

pub(super) enum Entry<'c, T> {
    Item(Item, T),
    Separator,
    /// 分组标题（小字 muted，不可聚焦）。
    Header(String),
    /// 二级子菜单（悬浮或点击父行展开）。
    Submenu {
        label: String,
        entries: Vec<Entry<'c, T>>,
    },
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

    /// 分组标题（不可聚焦、不产生值）。
    pub(crate) fn header(&mut self, label: impl Into<String>) {
        self.entries.push(Entry::Header(label.into()));
    }

    /// 二级子菜单：父行悬停/点击展开，子项选择后关闭整个菜单。
    pub(crate) fn submenu(
        &mut self,
        label: impl Into<String>,
        body: impl FnOnce(&mut MenuBuilder<'c, T>),
    ) {
        let mut builder = MenuBuilder::new();
        body(&mut builder);
        self.entries.push(Entry::Submenu {
            label: label.into(),
            entries: builder.entries,
        });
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
    let ours = menus.open.as_ref().is_some_and(|open| open.key == key);
    if ours {
        if let Some(open) = menus.open.as_mut()
            && !open.closing
        {
            open.anchor = trigger.rect();
            open.align = align;
        }
    } else if menus.open.as_ref().is_none_or(|open| open.closing)
        && crate::ui::components::activated(ui, trigger)
    {
        menus.open_dropdown(trigger, align);
        // 触发器边框在展开态变 accent（对齐原生 select），下一帧才会知道已展开。
        ui.request_repaint();
    } else {
        return None;
    }
    render_open(ui, menus, body)
}

/// 右键菜单此刻是否会打开（供调用方跳过未打开时构建菜单项/文案）。
pub(crate) fn context_would_open(menus: &MenuSystem, target: &Response) -> bool {
    let key = target.id();
    menus.open.as_ref().is_some_and(|open| open.key == key)
        || (menus.open.as_ref().is_none_or(|open| open.closing) && target.secondary_clicked())
}

/// 上下文菜单：在 `target` 上按次键打开（位置取指针），或经 [`MenuSystem::open_at`] 预设打开。
pub(crate) fn context<'c, T>(
    ui: &mut Ui<'_>,
    menus: &mut MenuSystem,
    target: &Response,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    if !context_would_open(menus, target) {
        return None;
    }
    let key = target.id();
    let ours = menus.open.as_ref().is_some_and(|open| open.key == key);
    if !ours {
        if menus.open.as_ref().is_none_or(|open| open.closing) && target.secondary_clicked() {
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
                closing: false,
                entered: false,
                focus_taken: false,
                return_focus: Some(*target),
                submenu: None,
                lit_y: None,
                sub_lit_y: None,
                seen: menus.frame,
            });
        } else {
            return None;
        }
    }
    render_open(ui, menus, body)
}

/// 单行菜单项绘制（菜单面板与锚定预设列表共用）：返回 Response，调用方做聚焦/键盘/选中。
pub(crate) fn menu_item_row(ui: &mut Ui<'_>, item: Item, width: f32, any_icon: bool) -> Response {
    let aria = item.label.clone();
    let disabled = item.disabled;
    let scale = ui.scale_factor();
    ui.add(MenuRowWidget {
        spec: item,
        width,
        any_icon,
        scale,
    })
    .aria_role(Role::MenuItem)
    .aria_label(aria.as_str())
    .tab_stop(false)
    .disabled(disabled)
    .response()
}

/// 自定义内容内的单行菜单项（`MenuBuilder::custom` 展开分组用；与标准项同样聚焦/激活）。
pub(crate) fn custom_item(ui: &mut Ui<'_>, item: Item, width: f32, any_icon: bool) -> bool {
    let disabled = item.disabled;
    let row = menu_item_row(ui, item, width, any_icon);
    if disabled {
        return false;
    }
    row.clicked()
        || (row.focused()
            && (ui.key_pressed_on(&row, Key::Enter) || ui.key_pressed_on(&row, Key::Space)))
}

fn close_menu(ui: &mut Ui<'_>, menus: &mut MenuSystem) {
    let Some(open) = menus.open.as_mut() else {
        return;
    };
    if open.closing {
        return;
    }
    open.closing = true;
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
    let key = open.key;
    let anchor = open.anchor;
    let point = open.point;
    let align = open.align;
    let closing = open.closing;
    let entered = open.entered;
    open.entered = true;

    // Q-204-A：进入/退出进度由统一 panel 预设驱动；关闭进度归零后本体才真正丢弃。
    // cpui 的 `animate_with` 首次见键即落在 target：进场首帧先以 0 落位，再向打开态推进。
    let progress = if entered {
        motion::fold(ui, ("menu-panel", key), !closing)
    } else {
        let _ = motion::fold(ui, ("menu-panel", key), false);
        motion::fold(ui, ("menu-panel", key), !closing)
    };
    if closing && progress <= 0.0 {
        menus.open = None;
        return None;
    }

    if !closing && ui.take_key(Key::Escape) {
        // Windows 菜单惯例（审计 28·18）：子菜单展开时 Esc 先收子菜单，再按才关整个菜单。
        if menus
            .open
            .as_ref()
            .is_some_and(|open| open.submenu.is_some())
        {
            if let Some(open) = menus.open.as_mut() {
                open.submenu = None;
            }
            ui.request_repaint();
            return None;
        }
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
            if !closing && (mask.pressed() || mask.secondary_clicked()) {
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
    let max_row_w = panel_width(ui, &entries, font, small, icon_slot, any_icon);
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

    let prev_submenu = menus.open.as_ref().and_then(|open| open.submenu);
    let mut state = PanelState {
        chosen: None,
        rows: Vec::new(),
        submenus: Vec::new(),
        hovered_submenu: None,
        hovered_item: false,
        active: None,
    };
    let just_opened = menus
        .open
        .as_ref()
        .is_some_and(|open| open.just_opened && !open.closing);
    let widget = MenuPanelWidget {
        place,
        inner_w,
        panel_w,
        entries,
        any_icon,
        progress,
        slide: (0.0, motion::slot(progress, 4.0)),
        interactive: !closing,
        lit_y: menus.open.as_ref().and_then(|open| open.lit_y),
        lit_key: (key, 0),
        state: &mut state,
    };
    let panel_resp = ui.add(widget).aria_role(Role::Menu).response();

    let active_submenu = if closing {
        prev_submenu
    } else {
        match (state.hovered_submenu, state.hovered_item) {
            (Some(index), _) => Some(index),
            (None, true) => None,
            (None, false) => prev_submenu,
        }
    };
    let has_submenu = active_submenu.is_some();
    let focused_pos = if closing {
        None
    } else {
        state.rows.iter().position(|row| row.focused())
    };
    // 活动行局部 y（相对面板内容区）：悬停/焦点行优先；刚打开时以第一行为目标。
    let main_lit = if closing {
        None
    } else {
        let origin = panel_resp.rect().y + PANEL_PAD;
        let active = state
            .active
            .or_else(|| (just_opened && !state.rows.is_empty()).then_some(0));
        active
            .and_then(|index| state.rows.get(index))
            .map(|row| row.rect().y - origin)
    };
    if !closing {
        if let Some(open) = menus.open.as_mut() {
            open.just_opened = false;
            open.submenu = active_submenu;
            open.lit_y = main_lit;
            if !state.rows.is_empty() {
                open.focus_taken = true;
            }
        }
        if just_opened && let Some(y) = main_lit {
            ui.snap_spring(("menu-lit", (key, 0)), y);
        }
        if let Some(value) = state.chosen.take() {
            close_menu(ui, menus);
            return Some(value);
        }
    }

    // 未展开的子菜单同样以 0 预热键：首次展开才能从 0 淡入（cpui 首次见键即落 target）。
    for index in 0..state.submenus.len() {
        if Some(index) != active_submenu {
            let _ = motion::fold(ui, ("menu-sub", key, index as u64), false);
        }
    }
    // 二级浮层（子菜单）：锚定父行右侧；选择后关闭整个菜单。
    let sub_progress = active_submenu
        .map(|index| motion::fold(ui, ("menu-sub", key, index as u64), !closing))
        .unwrap_or(0.0);
    if let Some(prev) = prev_submenu
        && Some(prev) != active_submenu
    {
        // 子菜单收起：进度归零；再次展开从当前值接续。
        let _ = motion::fold(ui, ("menu-sub", key, prev as u64), false);
    }
    if let Some((anchor, entries)) = active_submenu.and_then(|index| {
        state
            .submenus
            .get_mut(index)
            .map(|(anchor, entries)| (*anchor, std::mem::take(entries)))
    }) {
        let sub_any_icon = entries
            .iter()
            .any(|entry| matches!(entry, Entry::Item(item, _) if item.icon.is_some()));
        let sub_w = (panel_width(ui, &entries, font, small, icon_slot, sub_any_icon)
            + 2.0 * PANEL_PAD)
            .max(MENU_MIN_WIDTH);
        let sub_inner_w = (sub_w - 2.0 * PANEL_PAD).max(0.0);
        let mut sub_state = PanelState {
            chosen: None,
            rows: Vec::new(),
            submenus: Vec::new(),
            hovered_submenu: None,
            hovered_item: false,
            active: None,
        };
        let sub_index = active_submenu.unwrap_or(0);
        let sub_widget = MenuPanelWidget {
            place: Place::Anchored {
                anchor,
                side: Side::Right,
                align: Align::Start,
            },
            inner_w: sub_inner_w,
            panel_w: sub_w,
            entries,
            any_icon: sub_any_icon,
            progress: sub_progress,
            slide: (motion::slot(sub_progress, 4.0), 0.0),
            interactive: !closing,
            lit_y: menus.open.as_ref().and_then(|open| open.sub_lit_y),
            lit_key: (key, sub_index + 1),
            state: &mut sub_state,
        };
        let sub_resp = ui.add(sub_widget).aria_role(Role::Menu).response();
        if !closing {
            let origin = sub_resp.rect().y + PANEL_PAD;
            let sub_lit = sub_state
                .active
                .and_then(|index| sub_state.rows.get(index))
                .map(|row| row.rect().y - origin);
            if let Some(open) = menus.open.as_mut() {
                open.sub_lit_y = sub_lit;
            }
        }
        if !closing && let Some(value) = sub_state.chosen.take() {
            close_menu(ui, menus);
            return Some(value);
        }
    }

    // 键盘导航（焦点在菜单项行上时；方向键由行画布的 keys 接管）。
    if !closing {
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
        if !moved && !state.rows.is_empty() && !has_submenu {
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
    }
    None
}

#[cfg(test)]
#[path = "menu_system_tests.rs"]
mod tests;
