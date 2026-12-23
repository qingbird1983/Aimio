//! 菜单薄包装：菜单面板、子菜单、键盘、焦点、外部关闭全部由官方
//! `ui.dropdown_menu` / `ui.context_menu` / `ui.menu_item` / `ui.submenu` 实现。
//!
//! 本模块只保留应用层的数据构建器（`Item` / `MenuBuilder`），把菜单项声明喂给官方菜单。

use std::fmt::Display;

use cpui::{Align, IconSource, Shortcut, Side, Ui};

/// 菜单项声明（构建期数据；渲染由官方 `menu_item` 完成）。
#[derive(Clone, Debug)]
pub(crate) struct Item {
    label: String,
    icon: Option<IconSource>,
    shortcut: Option<Shortcut>,
    danger: bool,
    disabled: bool,
    checked: bool,
}

impl Item {
    pub(crate) fn new(label: impl Display) -> Self {
        Self {
            label: label.to_string(),
            icon: None,
            shortcut: None,
            danger: false,
            disabled: false,
            checked: false,
        }
    }

    pub(crate) fn icon(mut self, icon: cpui::IconName) -> Self {
        self.icon = Some(IconSource::Named(icon));
        self
    }

    pub(crate) fn shortcut_if(mut self, hint: Option<Shortcut>) -> Self {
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

    /// 当前项：图标停在墨色（官方菜单项默认样式，保留签名兼容旧调用点）。
    pub(crate) fn icon_lit(self) -> Self {
        self
    }

    /// 勾选态（官方菜单项行尾 ✓）。
    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }
}

type CustomFn<'c, T> = Box<dyn for<'a> FnOnce(&mut Ui<'a>) -> Option<T> + 'c>;

enum Entry<'c, T> {
    Item(Item, T),
    Separator,
    Header(String),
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

    /// 分组标题。
    pub(crate) fn header(&mut self, label: impl Into<String>) {
        self.entries.push(Entry::Header(label.into()));
    }

    /// 二级子菜单（官方 `ui.submenu`）。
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

    /// 自定义一段内容（如顶栏「更多」的页宽分段）；返回 `Some(value)` 视为选中。
    pub(crate) fn custom(&mut self, f: impl for<'a> FnOnce(&mut Ui<'a>) -> Option<T> + 'c) {
        self.entries.push(Entry::Custom(Box::new(f)));
    }

    /// 面板宽度（官方 `dropdown_menu` 无宽度设置，保留签名兼容旧调用点）。
    pub(crate) fn width(&mut self, width: f32) {
        self.width = Some(width);
    }
}

fn render_entries<T>(ui: &mut Ui<'_>, entries: Vec<Entry<'_, T>>, chosen: &mut Option<T>) {
    for entry in entries {
        match entry {
            Entry::Item(item, value) => {
                let mut row = ui.menu_item(item.label);
                if let Some(icon) = item.icon {
                    row = row.icon(icon);
                }
                if let Some(shortcut) = item.shortcut {
                    row = row.shortcut(shortcut);
                }
                if item.checked {
                    row = row.checked(true);
                }
                if item.danger {
                    row = row.danger();
                }
                if item.disabled {
                    row = row.disabled(true);
                }
                if row.clicked() && chosen.is_none() {
                    *chosen = Some(value);
                }
            }
            Entry::Separator => ui.menu_separator(),
            Entry::Header(label) => ui.menu_label(label),
            Entry::Submenu { label, entries } => {
                ui.submenu(label).children(|ui| {
                    render_entries(ui, entries, chosen);
                });
            }
            Entry::Custom(f) => {
                if let Some(value) = f(ui)
                    && chosen.is_none()
                {
                    *chosen = Some(value);
                }
            }
        }
    }
}

/// 下拉菜单：点击 `trigger` 打开（官方 `ui.dropdown_menu`）；选中返回 `Some(T)`。
pub(crate) fn dropdown<'c, T>(
    ui: &mut Ui<'_>,
    trigger: &cpui::Response,
    align: Align,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    let mut chosen = None;
    let mut body = Some(body);
    ui.dropdown_menu(trigger)
        .side(Side::Bottom)
        .align(align)
        .children(|ui| {
            let mut builder = MenuBuilder::new();
            if let Some(body) = body.take() {
                body(&mut builder);
            }
            let MenuBuilder { entries, .. } = builder;
            render_entries(ui, entries, &mut chosen);
        });
    chosen
}

/// 上下文菜单（返回本帧是否仍有绘制，供调用方维护上下文缓存）。
pub(crate) fn context_open<'c, T>(
    ui: &mut Ui<'_>,
    target: &cpui::Response,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> (bool, Option<T>) {
    let mut visible = false;
    let mut chosen = None;
    let mut body = Some(body);
    ui.context_menu(target).children(|ui| {
        visible = true;
        let mut builder = MenuBuilder::new();
        if let Some(body) = body.take() {
            body(&mut builder);
        }
        let MenuBuilder { entries, .. } = builder;
        render_entries(ui, entries, &mut chosen);
    });
    (visible, chosen)
}

/// 上下文菜单：在 `target` 上按次键打开（官方 `ui.context_menu`）；选中返回 `Some(T)`。
pub(crate) fn context<'c, T>(
    ui: &mut Ui<'_>,
    target: &cpui::Response,
    body: impl FnOnce(&mut MenuBuilder<'c, T>),
) -> Option<T> {
    context_open(ui, target, body).1
}
