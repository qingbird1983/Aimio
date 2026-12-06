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

use super::{LABEL_WIDTH, ProviderEditor};
use crate::settings_pages::divider;
use crate::settings_widgets::muted;
use crate::typography;
impl Render for ProviderEditor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.locale;
        let (danger, success, muted_bg) = {
            let theme = cx.theme();
            (theme.danger, theme.success, theme.muted)
        };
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
                            cx.notify();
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

        let mut form = v_flex().w_full().gap(px(16.));
        if !self.editing {
            form = form.child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .w(px(LABEL_WIDTH))
                            .flex_shrink_0()
                            .text_size(typography::text())
                            .child(tr(locale, Text::SettingsProvider)),
                    )
                    .children(presets),
            );
        }
        form = form
            .child(
                self.field(
                    Text::SettingsProviderName,
                    Input::new(&self.name)
                        .focus_bordered(false)
                        .w_full()
                        .text_size(typography::text())
                        .into_any_element(),
                    Some(
                        name_hint.unwrap_or_else(|| {
                            tr(locale, Text::SettingsProviderNameDesc).to_owned()
                        }),
                    ),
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
                        url_hint
                            .unwrap_or_else(|| tr(locale, Text::SettingsBaseUrlDesc).to_owned()),
                    ),
                    self.url_error,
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
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(12.))
                    .child(
                        div()
                            .w(px(LABEL_WIDTH))
                            .flex_shrink_0()
                            .pt(px(8.))
                            .text_size(typography::text())
                            .child(tr(locale, Text::SettingsApiKey)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(4.))
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap(px(8.))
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
                                        .text_size(typography::small())
                                        .text_color(match &result {
                                            Ok(_) => success,
                                            Err(_) => danger,
                                        })
                                        .child(match result {
                                            Ok((count, millis)) => fill(
                                                tr(locale, Text::TestConnectionOk),
                                                &[
                                                    ("count", &count.to_string()),
                                                    ("ms", &millis.to_string()),
                                                ],
                                            ),
                                            Err(error) => fill(
                                                tr(locale, Text::TestConnectionFailed),
                                                &[("error", &error)],
                                            ),
                                        }),
                                )
                            })
                            .child(
                                div()
                                    .text_size(typography::small())
                                    .text_color(if self.key_error { danger } else { muted(cx) })
                                    .child(key_hint.unwrap_or_else(|| {
                                        tr(locale, Text::SettingsApiKeyDesc).to_owned()
                                    })),
                            ),
                    ),
            )
            .child(divider(cx))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(typography::text())
                            .font_weight(typography::ROW_WEIGHT)
                            .child(tr(locale, Text::SettingsProviderModels)),
                    )
                    .child(
                        Button::new("fetch-models")
                            .outline()
                            .small()
                            .label(tr(locale, Text::FetchModels))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.fetch_models(cx);
                            })),
                    ),
            );

        if self.picker_open {
            form = form.child(self.render_picker(cx));
        } else {
            let mut rows: Vec<AnyElement> = Vec::with_capacity(self.models.len());
            for model in &self.models {
                let id = model.id.clone();
                rows.push(
                    h_flex()
                        .w_full()
                        .min_h(px(38.))
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .bg(muted_bg)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(typography::text())
                                .child(model.id.clone()),
                        )
                        .child(
                            Button::new(format!("remove-model-{id}"))
                                .ghost()
                                .small()
                                .label(tr(locale, Text::SettingsRemoveModel))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.models.retain(|model| model.id != id);
                                    cx.notify();
                                })),
                        )
                        .into_any_element(),
                );
            }
            if rows.is_empty() {
                form = form.child(
                    div()
                        .text_size(typography::small())
                        .text_color(muted(cx))
                        .child(tr(locale, Text::SettingsProviderNoModels)),
                );
            } else {
                form = form.child(v_flex().w_full().gap(px(6.)).children(rows));
            }
            form = form.child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.manual_model)
                                .focus_bordered(false)
                                .w_full()
                                .text_size(typography::text()),
                        ),
                    )
                    .child(
                        Button::new("add-model")
                            .outline()
                            .small()
                            .label(tr(locale, Text::SettingsAddModel))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_manual_model(window, cx);
                                cx.notify();
                            })),
                    ),
            );
        }

        if self.fetching {
            form = form.child(
                div()
                    .text_size(typography::small())
                    .text_color(muted(cx))
                    .child(tr(locale, Text::SettingsFetchLoading)),
            );
        } else if let Some(error) = &self.fetch_error {
            form = form.child(
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .text_size(typography::small())
                            .text_color(danger)
                            .child(error.clone()),
                    )
                    .child(
                        Button::new("retry-fetch")
                            .outline()
                            .small()
                            .label(tr(locale, Text::SettingsFetchRetry))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.fetch_models(cx);
                            })),
                    ),
            );
        }

        form.child(
            h_flex()
                .w_full()
                .justify_end()
                .gap(px(8.))
                .pt(px(4.))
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
