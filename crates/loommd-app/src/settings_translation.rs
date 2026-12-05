//! 设置页 › 翻译：provider 地址 / 模型 / key / 思考模式 / 清除缓存。

use gpui_kit::component::{button::Button, input::Input, switch::Switch, v_flex};
use gpui_kit::gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, px,
};
use loommd_i18n::{Locale, Text, tr};

use crate::app::App;
use crate::settings_pages::divider;
use crate::settings_widgets::{card, group_title, setting_row};

impl App {
    pub(crate) fn translation_page(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        let disable_reasoning = self.mirror.disable_reasoning.get();
        let api_key = self.api_key_input.clone();
        let base_url = self.settings_base_url.clone();
        let model = self.settings_model.clone();
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsTranslation), cx))
            .child(
                card(cx)
                    .child(setting_row(
                        "base-url-row",
                        tr(locale, Text::SettingsBaseUrl),
                        tr(locale, Text::SettingsBaseUrlDesc),
                        Input::new(&base_url)
                            .focus_bordered(false)
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "model-row",
                        tr(locale, Text::SettingsModel),
                        SharedString::from(""),
                        Input::new(&model)
                            .focus_bordered(false)
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "api-key-row",
                        tr(locale, Text::SettingsApiKey),
                        tr(locale, Text::SettingsApiKeyDesc),
                        Input::new(&api_key)
                            .focus_bordered(false)
                            .mask_toggle()
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "reasoning-row",
                        tr(locale, Text::SettingsDisableReasoning),
                        tr(locale, Text::SettingsDisableReasoningDesc),
                        Switch::new("settings-reasoning")
                            .checked(disable_reasoning)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.set_disable_reasoning(*checked, cx);
                            }))
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "clear-cache-row",
                        tr(locale, Text::ClearCache),
                        tr(locale, Text::ClearCacheRowDesc),
                        Button::new("clear-cache")
                            .outline()
                            .label(tr(locale, Text::ClearCacheButton))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.confirm_clear_cache(window, cx);
                            }))
                            .into_any_element(),
                        cx,
                    )),
            )
            .into_any_element()
    }
}
