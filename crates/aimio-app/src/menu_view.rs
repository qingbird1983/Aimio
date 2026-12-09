//! 菜单浮层：`deferred(anchored())` 面板（Q-051 的渲染部分，拆出以守住 600 行上限）。

use aimio_i18n::tr;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, anchored, deferred, px,
};

use crate::app::App;
use crate::menu::{DismissMenu, menu_items};
use crate::more_menu::{MENU_WIDTH, Tone, hairline, row};
use crate::sidebar::{hover_fills, ink2};

impl App {
    /// 菜单浮层：`App::render` 根节点的最后一个孩子（deferred，优先级同「更多」面板）。
    pub(crate) fn render_menu_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu_ui.menu.clone()?;
        let state = self.menu_state();
        let entries = menu_items(&menu.target, &state, menu.new_only);
        if entries.is_empty() {
            return None;
        }
        let locale = self.locale;
        let weak = cx.weak_entity();
        let (hover, _) = hover_fills(cx);
        let base = Tone::new(hover, ink2(cx), cx.theme().foreground.alpha(0.3));
        let danger = cx.theme().danger;
        let mut panel = v_flex()
            .id("row-menu")
            // 组件版 Popover 的 content 也这么挂（gpui-kit popover.rs）：浮层必须遮挡下层
            // hitbox，否则点菜单项的这一次 click 会同时命中被压住的行 / 卡，触发「复制路径
            // 却打开文档」「点刷新乱跳」「新建文件夹后视图跳走找不到结果」。
            .occlude()
            .w(px(MENU_WIDTH))
            .p(px(4.))
            .rounded(px(10.))
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_lg()
            .track_focus(&self.menu_ui.focus)
            .key_context("aimio-menu")
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_menu(window, cx)))
            .on_action(
                cx.listener(|this, _: &DismissMenu, window, cx| this.close_menu(window, cx)),
            );
        for (index, entry) in entries.iter().enumerate() {
            let action = entry.action.clone();
            let tone = if entry.danger {
                Tone::new(base.hover, danger, base.dim)
            } else {
                base
            };
            let item_weak = weak.clone();
            let trailing = entry.shortcut.and_then(|id| self.shortcut_cap(id));
            panel = panel.child(row(
                SharedString::from(format!("menu-item-{index}")),
                Some(entry.icon),
                tr(locale, entry.label).into(),
                trailing,
                !entry.enabled,
                tone,
                move |_, window, cx| {
                    let action = action.clone();
                    item_weak
                        .update(cx, |this, cx| {
                            // 先关菜单并把焦点还给编辑器，再执行（对话框会自己夺焦）。
                            this.close_menu(window, cx);
                            this.menu_action(action, window, cx);
                        })
                        .ok();
                },
            ));
            if entry.divider_after {
                panel = panel.child(hairline(cx));
            }
        }
        Some(
            deferred(
                anchored()
                    .anchor(menu.corner)
                    .position(menu.origin)
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}
