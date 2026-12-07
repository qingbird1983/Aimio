//! 侧栏行：行容器、行尾「…」与文件夹行的「+」（Q-051 / Q-052）。
//!
//! 两个按钮都只做视觉；点击判定在行级按指针横坐标做（行尾两段 22px）——子元素的
//! hitbox 会被行的点击覆盖，挂在按钮上收不到事件（实测）。行尾点击、右键与「+」
//! 都走 `open_menu_at` / `open_new_menu_at`，菜单从指针处展开。

use aimio_i18n::{Text, tr};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, tooltip::Tooltip};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::App;
use crate::file_icons::RowIcon;
use crate::menu::MenuTarget;
use crate::sidebar::{
    HIGHLIGHT_HEIGHT, INDENT, RAIL_INSET, ROW_HEIGHT, ROW_ICON, ROW_RADIUS, ROW_TEXT, hover_fills,
    ink, ink2, muted,
};
use crate::title_bar::icon;

/// 行尾按钮宽 22 + 右侧内边距，留一点余量。
const BUTTON_WIDTH: f32 = 34.;

impl App {
    /// 一行：30px 行容器 + 28px 高亮块（相邻高亮之间正好 2px）。
    ///
    /// `menu` 有值时行尾 hover 出现「…」；文件夹 / 工作区再加一个「+」（新建文档 / 文件夹）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_row(
        &self,
        id: &str,
        icon: RowIcon,
        label: SharedString,
        depth: usize,
        selected: bool,
        bold: bool,
        menu: Option<MenuTarget>,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let (hover, active) = hover_fills(cx);
        let text_color = if selected { ink(cx) } else { ink2(cx) };
        let hover_text = ink2(cx);
        let icon_color = icon
            .tint
            .unwrap_or(if selected { ink(cx) } else { muted(cx) });
        let row_id = SharedString::from(id.to_owned());
        let hover_id = id.to_owned();
        let menu_key = SharedString::from(id.to_owned());
        let new_key = SharedString::from(format!("{id}-new"));
        let can_create = matches!(
            &menu,
            Some(MenuTarget::Folder(_)) | Some(MenuTarget::Workspace(_))
        );
        let rail = self.rail_width();
        let plus_edge = rail - BUTTON_WIDTH;
        let dots_edge = if can_create {
            rail - 2. * BUTTON_WIDTH
        } else {
            rail - BUTTON_WIDTH
        };
        let right_target = menu.clone();
        let new_target = menu.clone();
        let dots = menu.is_some().then(|| self.menu_dots(id, cx));
        let plus = can_create.then(|| self.menu_plus(id, &format!("{id}-new"), cx));
        div()
            .h(px(ROW_HEIGHT))
            .child(
                div()
                    .id(row_id)
                    .h(px(HIGHLIGHT_HEIGHT))
                    .rounded(px(ROW_RADIUS))
                    .pl(px(RAIL_INSET + INDENT * depth as f32))
                    .pr(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .text_size(px(ROW_TEXT))
                    .text_color(text_color)
                    .cursor_pointer()
                    .when(selected, |this| {
                        this.bg(active).font_weight(FontWeight::MEDIUM)
                    })
                    .when(bold, |this| this.font_weight(FontWeight::MEDIUM))
                    // 悬停记录在 App 上：行尾两个按钮按它显示（与目录三角同一模式）。
                    .on_hover(cx.listener(move |this, on, _, cx| {
                        this.hover_row(&hover_id, *on, cx);
                    }))
                    .hover(move |this| {
                        if selected {
                            this
                        } else {
                            this.bg(hover).text_color(hover_text)
                        }
                    })
                    .when_some(right_target, |this, target| {
                        let right = target.clone();
                        this.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                this.open_menu_at(right.clone(), event.position, None, window, cx);
                                cx.stop_propagation();
                            }),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                let x = f32::from(event.position.x);
                                if can_create && x >= plus_edge {
                                    let Some(target) = new_target.clone() else {
                                        return;
                                    };
                                    this.open_new_menu_at(
                                        target,
                                        event.position,
                                        Some(new_key.clone()),
                                        window,
                                        cx,
                                    );
                                } else if x >= dots_edge {
                                    this.open_menu_at(
                                        target.clone(),
                                        event.position,
                                        Some(menu_key.clone()),
                                        window,
                                        cx,
                                    );
                                } else {
                                    return;
                                }
                                cx.stop_propagation();
                            }),
                        )
                    })
                    .child(
                        Icon::default()
                            .path(icon.path)
                            .size(px(ROW_ICON))
                            .text_color(icon_color),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .children(dots)
                    .children(plus)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        // 点行尾按钮打开菜单的那一次 click 不再触发打开文档 / 目录。
                        if this.menu_just_opened() {
                            return;
                        }
                        on_click(this, window, cx);
                    })),
            )
            .into_any_element()
    }

    /// 行尾的「…」：平时隐藏，鼠标进入该行（或按钮本身）时显示。
    pub(crate) fn menu_dots(&self, key: &str, cx: &mut Context<Self>) -> AnyElement {
        let open = self.menu_open_from(key);
        let strong = open || self.row_menu_visible(key);
        div()
            .flex_none()
            .w(px(22.))
            .h(px(22.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .when(open, |this| this.bg(hover_fills(cx).0))
            .opacity(if strong { 1. } else { 0. })
            // 行 hover 没赶上（鼠标直接落在按钮上）时，按钮自己把显示补上。
            .hover(|this| this.opacity(1.))
            .child(icon(IconName::Ellipsis, 14., muted(cx)))
            .into_any_element()
    }

    /// 文件夹行尾的「+」：与「…」同一套显隐；点开只有「新建文档 / 新建文件夹」。
    pub(crate) fn menu_plus(&self, row_id: &str, key: &str, cx: &mut Context<Self>) -> AnyElement {
        let open = self.menu_open_from(key);
        let strong = open || self.row_menu_visible(row_id);
        let hint = tr(self.locale, Text::MenuNew);
        div()
            .id(SharedString::from(key))
            .flex_none()
            .w(px(22.))
            .h(px(22.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .justify_center()
            .when(open, |this| this.bg(hover_fills(cx).0))
            .opacity(if strong { 1. } else { 0. })
            .hover(|this| this.opacity(1.))
            .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
            .child(icon(IconName::Plus, 14., muted(cx)))
            .into_any_element()
    }
}
