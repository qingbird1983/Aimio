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
use cpui::{Align, Color, Font, IconName, Id, Key, Place, Rect, Response, Side, Sizing, Style, Ui};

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
    /// 由 [`dropdown`] 打开（区分同一触发器上的右键菜单，两者共用 trigger id 作 key）。
    dropdown: bool,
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
#[path = "menu_system_render.rs"]
mod render;

/// 菜单项图标槽里的彩色标识（Q-233：工作区切换面板的小圆点）。
#[derive(Clone, Debug)]
pub(crate) enum MenuBadge {
    Dot(Color),
}

/// 菜单项声明（构建期数据；渲染由菜单系统完成）。
#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(super) label: String,
    pub(super) icon: Option<IconName>,
    pub(super) badge: Option<MenuBadge>,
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
            badge: None,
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

    /// 图标槽里的彩色圆点（优先于 `icon`）。
    pub(crate) fn dot(mut self, color: Color) -> Self {
        self.badge = Some(MenuBadge::Dot(color));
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
    dropdown_with_anchor(ui, menus, trigger, trigger.rect(), align, body)
}

/// 同 [`dropdown`]，但浮层锚定在 `anchor` 下方/对齐（如工作区名胶囊左缘，Q-234）。
pub(crate) fn dropdown_anchored<'c, T>(
    ui: &mut Ui<'_>,
    menus: &mut MenuSystem,
    trigger: &Response,
    anchor: Rect,
    align: Align,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    dropdown_with_anchor(ui, menus, trigger, anchor, align, body)
}

fn dropdown_with_anchor<'c, T>(
    ui: &mut Ui<'_>,
    menus: &mut MenuSystem,
    trigger: &Response,
    anchor: Rect,
    align: Align,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    let key = trigger.id();
    let ours = menus
        .open
        .as_ref()
        .is_some_and(|open| open.key == key && open.dropdown);
    if ours {
        if let Some(open) = menus.open.as_mut()
            && !open.closing
        {
            open.anchor = anchor;
            open.align = align;
        }
    } else if menus.open.as_ref().is_none_or(|open| open.closing)
        && crate::ui::components::activated(ui, trigger)
    {
        menus.open_dropdown(trigger, anchor, align);
        // 触发器边框在展开态变 accent（对齐原生 select），下一帧才会知道已展开。
        ui.request_repaint();
    } else {
        return None;
    }
    render::render_open(ui, menus, body)
}

/// 右键菜单此刻是否会打开（供调用方跳过未打开时构建菜单项/文案）。
pub(crate) fn context_would_open(menus: &MenuSystem, target: &Response) -> bool {
    let key = target.id();
    menus
        .open
        .as_ref()
        .is_some_and(|open| open.key == key && !open.dropdown)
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
    let ours = menus
        .open
        .as_ref()
        .is_some_and(|open| open.key == key && !open.dropdown);
    if !ours {
        if menus.open.as_ref().is_none_or(|open| open.closing) && target.secondary_clicked() {
            let rect = target.rect();
            let at = ui
                .pointer()
                .unwrap_or((rect.x + rect.w / 2.0, rect.y + rect.h / 2.0));
            menus.open = Some(OpenMenu {
                key,
                dropdown: false,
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
    render::render_open(ui, menus, body)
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

#[cfg(test)]
#[path = "menu_system_tests.rs"]
mod tests;
