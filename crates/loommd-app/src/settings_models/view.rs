use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::ProviderKind;
use loommd_i18n::{Text, fill, tr};

use super::LABEL_WIDTH;
use super::LOGO_SIZE;
use super::editor::ProviderEditor;
use crate::provider_logo::logo_from;
use crate::settings_pages::divider;
use crate::settings_widgets::muted;
use crate::typography;

impl Render for ProviderEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.locale;
        let (danger, success) = {
            let theme = cx.theme();
            (theme.danger, theme.success)
        };
        let name = self.name.read(cx).value().to_string();
        let base_url = self.base_url.read(cx).value().to_string();
        let logo = logo_from(
            &name,
            &base_url,
            self.models.first().map(|model| model.id.as_str()),
            LOGO_SIZE + 8.,
            cx,
        );

        let mut presets: Vec<AnyElement> = Vec::with_capacity(ProviderKind::ALL.len());
        if !self.editing {
            for kind in ProviderKind::ALL {
                let label = match kind {
                    ProviderKind::DeepSeek => Text::ProviderDeepSeek,
                    ProviderKind::OpenCodeGo => Text::ProviderOpenCodeGo,
                    ProviderKind::ZhipuGlm => Text::ProviderZhipuGlm,
                    ProviderKind::Custom => Text::ProviderCustom,
                };
                let selected = self.kind == kind;
                let button = if selected {
                    Button::new(format!("preset-{kind:?}")).primary()
                } else {
                    Button::new(format!("preset-{kind:?}")).outline()
                };
                presets.push(
                    button
                        .small()
                        .label(tr(locale, label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.kind_changed(kind, window, cx);
                        }))
                        .into_any_element(),
                );
            }
        }

        let name_hint = self
            .name_error
            .then(|| tr(locale, Text::SettingsProviderNameTaken).to_owned());
        let url_hint = self
            .url_error
            .then(|| tr(locale, Text::SettingsProviderUrlInvalid).to_owned());
        let key_hint = self
            .key_error
            .then(|| tr(locale, Text::SettingsProviderKeyMissing).to_owned());

        v_flex()
            .w_full()
            .gap(px(12.))
            // 顶栏：品牌标识 + 名称 / 地址；新建时可换预设。
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(10.))
                    .child(logo)
                    .child(
                        v_flex()
                            .min_w_0()
                            .gap(px(1.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(typography::title())
                                    .font_weight(typography::HEADING_WEIGHT)
                                    .child(if name.is_empty() {
                                        self.kind.preset_name().to_owned()
                                    } else {
                                        name.clone()
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(typography::small())
                                    .text_color(muted(cx))
                                    .child(base_url.clone()),
                            ),
                    )
                    .child(div())
                    .children(presets),
            )
            // API key + 测试连接。
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(LABEL_WIDTH))
                            .flex_shrink_0()
                            .text_size(typography::text())
                            .child(tr(locale, Text::SettingsApiKey)),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.api_key)
                                .focus_bordered(false)
                                .mask_toggle()
                                .w_full()
                                .text_size(typography::text()),
                        ),
                    )
                    .child(
                        Button::new("test-connection")
                            .outline()
                            .small()
                            .label(tr(locale, Text::TestConnection))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.test_connection(cx);
                            })),
                    ),
            )
            .when_some(self.test_result.clone(), |this, result| {
                this.child(
                    div()
                        .pl(px(LABEL_WIDTH + 8.))
                        .text_size(typography::small())
                        .text_color(match &result {
                            Ok(_) => success,
                            Err(_) => danger,
                        })
                        .child(match result {
                            Ok((count, millis)) => fill(
                                tr(locale, Text::TestConnectionOk),
                                &[("count", &count.to_string()), ("ms", &millis.to_string())],
                            ),
                            Err(error) => {
                                fill(tr(locale, Text::TestConnectionFailed), &[("error", &error)])
                            }
                        }),
                )
            })
            // 高级设置：名称 / 地址 / 协议 / 环境变量名。
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Button::new("advanced-toggle")
                            .ghost()
                            .small()
                            .label(tr(locale, Text::SettingsAdvanced))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_advanced = !this.show_advanced;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(typography::small())
                            .text_color(muted(cx))
                            .child(key_hint.unwrap_or_default()),
                    ),
            )
            .when(self.show_advanced, |this| {
                this.child(
                    self.field(
                        Text::SettingsProviderName,
                        Input::new(&self.name)
                            .focus_bordered(false)
                            .w_full()
                            .text_size(typography::text())
                            .into_any_element(),
                        Some(name_hint.unwrap_or_else(|| {
                            tr(locale, Text::SettingsProviderNameDesc).to_owned()
                        })),
                        self.name_error,
                        cx,
                    ),
                )
                .child(
                    self.field(
                        Text::SettingsBaseUrl,
                        Input::new(&self.base_url)
                            .focus_bordered(false)
                            .w_full()
                            .text_size(typography::text())
                            .into_any_element(),
                        Some(
                            url_hint.unwrap_or_else(|| {
                                tr(locale, Text::SettingsBaseUrlDesc).to_owned()
                            }),
                        ),
                        self.url_error,
                        cx,
                    ),
                )
                .child(
                    self.field(
                        Text::SettingsKeyEnv,
                        Input::new(&self.key_env_input)
                            .focus_bordered(false)
                            .w_full()
                            .text_size(typography::text())
                            .into_any_element(),
                        None,
                        false,
                        cx,
                    ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .w(px(LABEL_WIDTH))
                                .flex_shrink_0()
                                .text_size(typography::text())
                                .child(tr(locale, Text::SettingsProtocol)),
                        )
                        .child(
                            v_flex()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(typography::text())
                                        .child(tr(locale, Text::SettingsProtocolOpenAi)),
                                )
                                .child(
                                    div()
                                        .text_size(typography::small())
                                        .text_color(muted(cx))
                                        .child(tr(locale, Text::SettingsProtocolOnly)),
                                ),
                        ),
                )
            })
            .child(divider(cx))
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(16.))
                    .child(self.render_left(cx))
                    .child(self.render_right(cx)),
            )
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(px(8.))
                    .pt(px(2.))
                    .child(
                        Button::new("editor-cancel")
                            .ghost()
                            .label(tr(locale, Text::UnsavedCancel))
                            .on_click(cx.listener(|_, _, window, cx| {
                                window.close_dialog(cx);
                            })),
                    )
                    .child(
                        Button::new("editor-save")
                            .primary()
                            .label(tr(locale, Text::Save))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.save(window, cx);
                            })),
                    ),
            )
    }
}
