//! 顶栏的翻译分组：进度、「翻译」开关、译文显示方式下拉。
//!
//! 布局与翻译是两组互不隶属的状态（布局管「谁在场」，翻译管「右栏显示原文还是译文」），
//! 所以这里只有两样东西：**「翻译」开关**与**显示方式下拉**（译文 / 对照）。
//!
//! 开关三态：
//! - 未开启：点它 = 翻译全文并进入译文；
//! - 翻译中：换成停止按钮，随时可停；
//! - 已开启（含翻译完成、也含中途停止）：再点一次 = 回到原文预览。
//!
//! 源码布局下整组冻结：翻译只对右栏有意义，编辑页不翻译（未来的所见即所得模式同理）。
//! 进度放在这组最左边，**平时不渲染**（不占位），翻译中才出现。

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, h_flex, tooltip::Tooltip, v_flex};
use gpui_kit::gpui::{
    Anchor, AnyElement, App as GpuiApp, ClickEvent, Context, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_i18n::{Text, fill, tr};

use crate::app::{App, Layout, TranslationMode};
use crate::document::Document;
use crate::sidebar::{hover_fills, ink, ink2, muted};
use crate::title_bar::{Hint, ICON_BUTTON, ICON_BUTTON_RADIUS, NOTICE_TEXT, icon, icon_button};

/// 下拉菜单：面板最小宽、条目高、条目圆角、勾选位宽。
pub(crate) const MENU_WIDTH: f32 = 200.;
pub(crate) const MENU_ITEM_HEIGHT: f32 = 30.;
pub(crate) const MENU_ITEM_RADIUS: f32 = 7.;
pub(crate) const MENU_CHECK_WIDTH: f32 = 16.;
pub(crate) const MENU_TEXT: f32 = crate::typography::TEXT;

impl App {
    /// 翻译分组：进度（翻译中才出现）+「翻译」开关 + 显示方式下拉。
    pub(crate) fn render_translate_group(&self, hover: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let frozen = self.layout == Layout::Source;
        h_flex()
            .items_center()
            .gap(px(2.))
            .children(self.progress.map(|(done, total)| {
                div()
                    .mr(px(4.))
                    .text_size(px(NOTICE_TEXT))
                    .text_color(muted(cx))
                    .child(fill(
                        tr(locale, Text::TranslateProgress),
                        &[("done", &done.to_string()), ("total", &total.to_string())],
                    ))
            }))
            .child(self.render_translate_button(hover, frozen, cx))
            .child(self.render_translation_menu(hover, frozen, cx))
            .into_any_element()
    }

    /// 「翻译」开关：未开启时点它开始翻译，翻译中换成停止按钮，已开启时再点回原文。
    fn render_translate_button(
        &self,
        hover: Hsla,
        frozen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let locale = self.locale;
        if self.running {
            return icon_button(
                "cancel-translate",
                IconName::Square,
                cx.theme().semantic_tokens().colors.destructive,
                hover,
                false,
                Hint::new(tr(locale, Text::CancelTranslate)),
                cx,
                |this, _, cx| {
                    this.cancel.cancel();
                    this.message = Some(tr(this.locale, Text::Cancelling).to_owned());
                    cx.notify();
                },
            );
        }
        let on = self.translation_on;
        let hint = if on {
            Text::TranslationOff
        } else {
            Text::TranslateAll
        };
        let disabled = frozen
            || (!on
                && (self.provider.is_none()
                    || !matches!(self.document, Document::Loaded { .. })
                    || !self.units_ready));
        let color = if on { ink(cx) } else { ink2(cx) };
        let tone = if disabled {
            cx.theme().foreground.alpha(0.3)
        } else {
            color
        };
        div()
            .id("translate-toggle")
            .w(px(ICON_BUTTON))
            .h(px(ICON_BUTTON))
            .rounded(px(ICON_BUTTON_RADIUS))
            .flex()
            .items_center()
            .justify_center()
            .text_color(tone)
            .when(on && !frozen, |this| this.bg(hover))
            .when(!disabled, |this| {
                this.hover(move |this| this.bg(hover))
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_translation(cx)))
                    .tooltip(move |window, cx| Tooltip::new(tr(locale, hint)).build(window, cx))
            })
            .child(icon(IconName::Languages, 18., tone))
            .into_any_element()
    }

    /// 显示方式下拉：译文 / 对照。点已勾选的那项 = 回到原文预览。
    ///
    /// 用 `base::Popover` 的 `trigger_with` 而不是组件版 `Popover::trigger`——后者要求 trigger
    /// 实现 `Selectable`，自绘按钮做不到，绕过去就得换成组件 `Button`（丢掉 Quiet 几何）。
    fn render_translation_menu(
        &self,
        hover: Hsla,
        frozen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let weak = cx.weak_entity();
        let locale = self.locale;
        let mode = self.translation_mode;
        let on = self.translation_on;
        let open = self.translation_menu_open;
        let items = [
            (
                TranslationMode::Replace,
                IconName::Languages,
                Text::TranslationView,
            ),
            (
                TranslationMode::SideBySide,
                IconName::Columns2,
                Text::TranslationSideBySideShort,
            ),
        ];
        if frozen {
            // 源码布局下整组冻结：下拉画成灰的静态图标，不可点。
            let dim = cx.theme().foreground.alpha(0.3);
            return div()
                .w(px(ICON_BUTTON))
                .h(px(ICON_BUTTON))
                .flex()
                .items_center()
                .justify_center()
                .text_color(dim)
                .child(icon(IconName::ChevronDown, 14., dim))
                .into_any_element();
        }
        let on_open_change = {
            let weak = weak.clone();
            move |open: &bool, _window: &mut Window, cx: &mut GpuiApp| {
                weak.update(cx, |this, cx| {
                    this.translation_menu_open = *open;
                    cx.notify();
                })
                .ok();
            }
        };
        let trigger_weak = weak.clone();
        gpui_kit::base::Popover::new("translation-menu")
            .anchor(Anchor::TopRight)
            .open(open)
            .on_open_change(on_open_change)
            .trigger_with(move |is_open, _window, cx| {
                let hint = tr(locale, Text::TranslationViewMode);
                div()
                    .id("translation-menu-trigger")
                    .w(px(ICON_BUTTON))
                    .h(px(ICON_BUTTON))
                    .rounded(px(ICON_BUTTON_RADIUS))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(ink2(cx))
                    .when(is_open, |this| this.bg(hover))
                    .hover(move |this| this.bg(hover))
                    .when(!is_open, |this| {
                        this.tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
                    })
                    .child(icon(IconName::ChevronDown, 14., ink2(cx)))
                    .into_any_element()
            })
            .content(move |_state, _window, cx| {
                let hover = hover_fills(cx).0;
                let normal = ink2(cx);
                v_flex()
                    .min_w(px(MENU_WIDTH))
                    .p(px(4.))
                    .rounded(px(10.))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .children(items.into_iter().map(|(item_mode, item_icon, label)| {
                        let checked = on && mode == item_mode;
                        let weak = trigger_weak.clone();
                        menu_item(
                            &format!("menu-{label:?}"),
                            Some(item_icon),
                            tr(locale, label).into(),
                            checked,
                            hover,
                            normal,
                            move |_, _window, cx| {
                                weak.update(cx, |this, cx| {
                                    this.translation_menu_open = false;
                                    // 点已勾选的那项 = 关掉译文回到原文。
                                    if this.translation_on && this.translation_mode == item_mode {
                                        this.translation_on = false;
                                    } else {
                                        this.translation_mode = item_mode;
                                        this.translation_on = true;
                                    }
                                    this.sync_visible_pane(cx);
                                })
                                .ok();
                            },
                        )
                    }))
            })
            .into_any_element()
    }
}

/// 下拉菜单条目：左图标 + 文字，右侧勾选位；30 高、圆角 7、悬停换底色。
///
/// 未选中时勾选位留空，文字左边缘仍然对齐。
pub(crate) fn menu_item(
    id: &str,
    name: Option<IconName>,
    label: SharedString,
    checked: bool,
    hover: Hsla,
    color: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut GpuiApp) + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(id.to_owned()))
        .h(px(MENU_ITEM_HEIGHT))
        .px(px(8.))
        .rounded(px(MENU_ITEM_RADIUS))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(MENU_TEXT))
        .text_color(color)
        .hover(move |this| this.bg(hover))
        .when_some(name, |this, n| this.child(icon(n, 14., color)))
        .child(div().flex_1().child(label))
        .child(
            div()
                .w(px(MENU_CHECK_WIDTH))
                .flex()
                .items_center()
                .justify_center()
                .when(checked, |this| {
                    this.child(icon(IconName::Check, 14., color))
                }),
        )
        .on_click(on_click)
        .into_any_element()
}
