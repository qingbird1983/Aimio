//! 设置 › 快捷键（Q-053）：列表、录制与恢复默认。
//!
//! 动作表在 `shortcuts.rs`；这里只管一行的样子与交互，键位读写都走 `App::shortcut`
//! / `App::reset_shortcut`，菜单与气泡显示的是同一份配置。

use aimio_i18n::{Locale, Text, tr};
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _, h_flex, input::Input, kbd::Kbd, tooltip::Tooltip, v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, Keystroke, ParentElement as _,
    SharedString, Styled as _, div, px,
};

use crate::app::App;
use crate::settings_widgets::{card, group_title, muted};

impl App {
    pub(crate) fn shortcuts_page(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        let query = self.shortcut_query.read(cx).value().trim().to_lowercase();
        let matches = |def: &crate::shortcuts::Def| {
            query.is_empty() || tr(locale, def.label).to_lowercase().contains(&query)
        };

        let mut groups: Vec<AnyElement> = Vec::new();
        let mut shown = 0usize;
        for group in [
            crate::shortcuts::Group::App,
            crate::shortcuts::Group::Document,
            crate::shortcuts::Group::View,
            crate::shortcuts::Group::Translation,
        ] {
            let defs: Vec<&'static crate::shortcuts::Def> = crate::shortcuts::DEFS
                .iter()
                .filter(|def| def.group == group && matches(def))
                .collect();
            if defs.is_empty() {
                continue;
            }
            shown += defs.len();
            // 行与行之间一条发丝线（与设置页其它卡片同一条：左右各缩 18，两头不到边）。
            let mut rows: Vec<AnyElement> = Vec::with_capacity(defs.len() * 2);
            for (index, def) in defs.iter().enumerate() {
                if index > 0 {
                    rows.push(crate::settings_pages::divider(cx).into_any_element());
                }
                rows.push(self.shortcut_row(def, locale, cx));
            }
            groups.push(
                v_flex()
                    .w_full()
                    .gap_2()
                    .child(group_title(tr(locale, group.label()), cx))
                    .child(card(cx).children(rows))
                    .into_any_element(),
            );
        }

        if shown == 0 {
            groups.push(
                card(cx)
                    .child(
                        div()
                            .px(px(18.))
                            .py(px(16.))
                            .text_size(px(13.))
                            .text_color(muted(cx))
                            .child(tr(locale, Text::SettingsShortcutsEmpty)),
                    )
                    .into_any_element(),
            );
        }

        v_flex()
            .w_full()
            .gap_2()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(20.))
                            .font_weight(crate::typography::HEADING_WEIGHT)
                            .child(tr(locale, Text::SettingsShortcuts)),
                    )
                    .child(div().w(px(260.)).child(
                        Input::new(&self.shortcut_query).prefix(crate::title_bar::icon(
                            IconName::Search,
                            14.,
                            muted(cx),
                        )),
                    )),
            )
            .children(groups)
            .into_any_element()
    }

    /// 一行快捷键：动作名 +（自定义时）恢复默认 + 键位按钮；点键位进入录制。
    fn shortcut_row(
        &self,
        def: &'static crate::shortcuts::Def,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let captured = self.shortcut_capture == Some(def.id);
        let custom = self.config.shortcuts.contains_key(def.id);
        let weak = cx.weak_entity();
        let (hover, _) = crate::sidebar::hover_fills(cx);
        let subtle = muted(cx);
        let id = def.id;

        let open_weak = weak.clone();
        let mut key_button = div()
            .id(SharedString::from(format!("shortcut-{}", def.id)))
            .h(px(30.))
            .min_w(px(150.))
            .px(px(10.))
            .rounded(px(7.))
            .border_1()
            .border_color(if captured {
                cx.theme().primary
            } else {
                cx.theme().border
            })
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |this| this.bg(hover))
            .on_click(move |_, window, cx| {
                // 焦点落到设置页容器：按键沿焦点链冒泡到根节点。
                if let Some(app) = open_weak.upgrade() {
                    let focus = app.read(cx).shortcut_focus.clone();
                    window.focus(&focus, cx);
                }
                open_weak
                    .update(cx, |this, cx| this.begin_shortcut_capture(id, cx))
                    .ok();
            });
        key_button = if captured {
            key_button.child(
                div()
                    .text_size(px(12.))
                    .text_color(subtle)
                    .child(tr(locale, Text::ShortcutRecording)),
            )
        } else if let Some(stroke) = self.shortcut(def.id) {
            key_button.child(stroke_caps(&stroke))
        } else {
            key_button.child(div().text_size(px(12.)).text_color(subtle).child("—"))
        };

        let mut tail = h_flex().items_center().gap(px(6.));
        if custom {
            let reset_weak = weak.clone();
            let hint = tr(locale, Text::ShortcutReset);
            tail = tail.child(
                div()
                    .id(SharedString::from(format!("shortcut-reset-{}", def.id)))
                    .w(px(24.))
                    .h(px(24.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_color(subtle)
                    .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
                    .hover(move |this| this.bg(hover))
                    .on_click(move |_, _, cx| {
                        reset_weak
                            .update(cx, |this, cx| this.reset_shortcut(def.id, cx))
                            .ok();
                    })
                    .child(crate::title_bar::icon(IconName::Trash, 14., subtle)),
            );
        }

        h_flex()
            .w_full()
            .min_h(px(52.))
            .px(px(18.))
            .items_center()
            .justify_between()
            .child(div().text_size(px(14.)).child(tr(locale, def.label)))
            .child(tail.child(key_button))
            .into_any_element()
    }
}

/// 键位拆成一排小键帽（Ctrl / Shift / K），与参考产品的快捷键页一致。
fn stroke_caps(stroke: &Keystroke) -> AnyElement {
    let mut row = h_flex().items_center().gap(px(4.));
    if stroke.modifiers.control {
        row = row.child(Kbd::label("Ctrl"));
    }
    if stroke.modifiers.alt {
        row = row.child(Kbd::label("Alt"));
    }
    if stroke.modifiers.shift {
        row = row.child(Kbd::label("Shift"));
    }
    if stroke.modifiers.platform {
        row = row.child(Kbd::label("Win"));
    }
    row.child(Kbd::label(stroke.key.to_uppercase()))
        .into_any_element()
}
