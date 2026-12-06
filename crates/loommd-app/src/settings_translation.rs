//! 设置页 › 翻译：译文行为与缓存。
//!
//! 模型商与默认模型的配置在「模型」页（Q-038），这里不再放 provider 输入框。

use gpui_kit::component::{button::Button, v_flex};
use gpui_kit::gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div, px};
use loommd_i18n::{Locale, Text, tr};

use crate::app::App;
use crate::settings_pages::divider;
use crate::settings_widgets::{ROW_PAD_X, card, group_title, muted, setting_row};
use crate::typography;

impl App {
    pub(crate) fn translation_page(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsTranslation), cx))
            .child(
                card(cx)
                    .child(
                        div()
                            .px(px(ROW_PAD_X))
                            .py(px(17.))
                            .text_size(typography::small())
                            .text_color(muted(cx))
                            .child(tr(locale, Text::SettingsTranslationModelsHint)),
                    )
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
