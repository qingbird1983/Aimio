//! 顶栏：应用名与文档名、视图切换、翻译 / 保存 / 导出、主题与性能 HUD 开关。
//!
//! 侧栏收起后，顶栏给出唯一的展开入口（收起按钮在侧栏顶部）——同一动作只放一处。

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::Theme;
use loommd_i18n::{Text, tr};
use loommd_translate::ViewMode;

use crate::app::{App, RightPane};
use crate::document::Document;

impl App {
    pub(crate) fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_2()
            .h(px(48.))
            .px_3()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .when(!self.sidebar_open, |this| {
                this.child(
                    Button::new("show-sidebar")
                        .ghost()
                        .small()
                        .icon(IconName::PanelLeft)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.sidebar_open = true;
                            cx.notify();
                        })),
                )
            })
            .child(
                gpui_kit::gpui::div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("LoomMD"),
            )
            .child(
                gpui_kit::gpui::div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.document_name()),
            )
            .child(gpui_kit::gpui::div().flex_1())
            .child(self.render_pane_switch(cx))
            .child(self.render_translate_button(cx))
            .child(
                Button::new("save")
                    .outline()
                    .small()
                    .label(tr(self.locale, Text::Save))
                    .disabled(!self.dirty)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save(cx);
                    })),
            )
            .child(
                Button::new("export")
                    .outline()
                    .small()
                    .label(tr(self.locale, Text::ExportTranslation))
                    .disabled(
                        !matches!(self.document, Document::Loaded { .. }) || !self.units_ready,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.export(cx))),
            )
            .child(
                Button::new("toggle-theme")
                    .ghost()
                    .small()
                    .label(tr(
                        self.locale,
                        if self.config.theme == Theme::Dark {
                            Text::ThemeDark
                        } else {
                            Text::ThemeLight
                        },
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))),
            )
            .child(
                Button::new("toggle-fps")
                    .ghost()
                    .small()
                    .label(tr(
                        self.locale,
                        if self.show_fps {
                            Text::FpsOn
                        } else {
                            Text::FpsOff
                        },
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_fps = !this.show_fps;
                        cx.notify();
                    })),
            )
    }

    fn render_pane_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let options = [
            (Text::PanePreview, RightPane::Preview),
            (Text::PaneBoth, RightPane::View(ViewMode::Both)),
            (
                Text::PaneTranslationOnly,
                RightPane::View(ViewMode::TranslationOnly),
            ),
            (Text::PaneSourceOnly, RightPane::View(ViewMode::SourceOnly)),
        ];
        let locale = self.locale;
        h_flex().gap_1().children(options.map(|(text, pane)| {
            let selected = self.pane == pane;
            Button::new(format!("pane-{text:?}"))
                .small()
                .label(tr(locale, text))
                .ghost()
                .when(selected, |button| button.outline())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.pane = pane;
                    this.sync_visible_pane(cx);
                }))
        }))
    }

    fn render_translate_button(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.running {
            return Button::new("cancel-translate")
                .danger()
                .small()
                .label(tr(self.locale, Text::CancelTranslate))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cancel.cancel();
                    this.message = Some(tr(this.locale, Text::Cancelling).to_owned());
                    cx.notify();
                }))
                .into_any_element();
        }
        Button::new("translate-all")
            .primary()
            .small()
            .label(tr(self.locale, Text::TranslateAll))
            .disabled(
                self.provider.is_none()
                    || !matches!(self.document, Document::Loaded { .. })
                    || !self.units_ready,
            )
            .on_click(cx.listener(|this, _, _, cx| this.start_translation(None, cx)))
            .into_any_element()
    }
}
