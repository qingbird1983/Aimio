//! 「添加服务」弹窗：筛选预设服务的网格（API Key 连接）。

use gpui_kit::AppContext as _;
use gpui_kit::component::{
    ActiveTheme as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};
use loommd_i18n::{Locale, Text, tr};

use crate::app::App;
use crate::provider_logo::logo_from;
use crate::typography;

/// 一个可添加的预设服务；`base_url` 为空表示自定义端点。
struct ServicePreset {
    name: &'static str,
    base_url: &'static str,
}

/// 常用 OpenAI 兼容服务（翻译只支持该协议，所以不列 Anthropic 原生接口）。
const PRESETS: &[ServicePreset] = &[
    ServicePreset {
        name: "DeepSeek",
        base_url: "https://api.deepseek.com",
    },
    ServicePreset {
        name: "OpenCode Go",
        base_url: "https://opencode.ai/zen/go/v1",
    },
    ServicePreset {
        name: "智谱 GLM",
        base_url: "https://open.bigmodel.cn/api/paas/v4",
    },
    ServicePreset {
        name: "OpenAI",
        base_url: "https://api.openai.com/v1",
    },
    ServicePreset {
        name: "Google Gemini",
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
    },
    ServicePreset {
        name: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
    },
    ServicePreset {
        name: "MiniMax",
        base_url: "https://api.minimax.io/v1",
    },
    ServicePreset {
        name: "月之暗面 Kimi",
        base_url: "https://api.moonshot.cn/v1",
    },
    ServicePreset {
        name: "通义千问",
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
    },
    ServicePreset {
        name: "硅基流动",
        base_url: "https://api.siliconflow.cn/v1",
    },
    ServicePreset {
        name: "火山方舟",
        base_url: "https://ark.cn-beijing.volces.com/api/v3",
    },
    ServicePreset {
        name: "小米 MiMo",
        base_url: "https://api.xiaomimimo.com/v1",
    },
    ServicePreset {
        name: "自定义端点",
        base_url: "",
    },
];

/// 添加服务弹窗的独立实体。
pub(crate) struct ServicePicker {
    app: WeakEntity<App>,
    locale: Locale,
    query: gpui_kit::gpui::Entity<InputState>,
}

impl ServicePicker {
    pub(crate) fn new(
        app: WeakEntity<App>,
        locale: Locale,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            app,
            locale,
            query: cx.new(|cx| {
                InputState::new(window, cx).placeholder(tr(locale, Text::SettingsFilterServices))
            }),
        }
    }

    fn select(
        &mut self,
        name: String,
        base_url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        window.close_all_dialogs(cx);
        app.update(cx, |app, cx| {
            app.open_provider_editor_from_preset(name, base_url, window, cx);
        });
    }
}

impl Render for ServicePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locale = self.locale;
        let query = self.query.read(cx).value().to_ascii_lowercase();
        let visible: Vec<&ServicePreset> = PRESETS
            .iter()
            .filter(|preset| {
                query.is_empty()
                    || preset.name.to_ascii_lowercase().contains(&query)
                    || preset.base_url.to_ascii_lowercase().contains(&query)
            })
            .collect();

        let mut rows: Vec<AnyElement> = Vec::new();
        for chunk in visible.chunks(3) {
            let mut cards: Vec<AnyElement> = Vec::with_capacity(3);
            for preset in chunk {
                let name = preset.name.to_owned();
                let base_url = preset.base_url.to_owned();
                let display_url = if base_url.is_empty() {
                    tr(locale, Text::SettingsCustomEndpoint).to_owned()
                } else {
                    base_url
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .to_owned()
                };
                let logo = logo_from(preset.name, preset.base_url, None, 22., cx);
                let click_name = name.clone();
                let click_url = base_url.clone();
                cards.push(
                    div()
                        .id(SharedString::from(format!("service-preset-{name}")))
                        .flex_1()
                        .min_w_0()
                        .min_h(px(58.))
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().background)
                        .cursor_pointer()
                        .hover(|this| this.bg(cx.theme().muted))
                        .child(
                            h_flex().gap(px(10.)).items_center().child(logo).child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(typography::text())
                                            .font_weight(typography::ROW_WEIGHT)
                                            .child(name.clone()),
                                    )
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(typography::small())
                                            .text_color(cx.theme().muted_foreground)
                                            .child(display_url),
                                    ),
                            ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select(click_name.clone(), click_url.clone(), window, cx);
                        }))
                        .into_any_element(),
                );
            }
            while cards.len() < 3 {
                cards.push(div().flex_1().into_any_element());
            }
            rows.push(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .items_stretch()
                    .children(cards)
                    .into_any_element(),
            );
        }

        v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                Input::new(&self.query)
                    .focus_bordered(false)
                    .w_full()
                    .text_size(typography::text()),
            )
            .child(
                div()
                    .text_size(typography::small())
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(locale, Text::SettingsApiKeySection)),
            )
            .child(v_flex().w_full().gap(px(8.)).children(rows))
            .child(
                h_flex().w_full().justify_end().child(
                    Button::new("picker-cancel")
                        .ghost()
                        .label(tr(locale, Text::UnsavedCancel))
                        .on_click(cx.listener(|_, _, window, cx| {
                            window.close_dialog(cx);
                        })),
                ),
            )
            .into_any_element()
    }
}
