//! 设置 › 通用 › 网络代理（Q-064）：全局代理开关、自动识别本地代理 / 手动端口设置。
//!
//! 生效范围：应用更新检查与下载、翻译（免费源与远程大模型）、models.dev 模型目录拉取；
//! 指向本机的模型端点（`localhost` / `127.0.0.1` / `[::1]`，如 Ollama）自动直连。

use aimio_config::{Config, ProxyAddressError, ProxyMode, ProxySettings, normalize_proxy_address};
use aimio_i18n::{Locale, Text, fill, tr};
use aimio_update::{DetectedProxy, ProxySource};
use gpui_kit::AppContext as _;
use gpui_kit::component::{
    ActiveTheme as _, FocusableExt as _,
    button::Button,
    h_flex,
    input::{Input, InputState},
    switch::Switch,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    WeakEntity, Window, div, px,
};

use crate::app::App;
use crate::segmented::segmented;
use crate::settings_pages::divider;
use crate::settings_view::{ChoiceKey, proxy_mode_index, proxy_mode_value};
use crate::settings_widgets::{card, group_title, muted, setting_row};

/// 代理设置的界面状态；收拢在独立结构体以守 `app.rs` 600 行上限。
pub(crate) struct ProxyUi {
    pub(crate) address_input: Entity<InputState>,
    pub(crate) detected: Option<DetectedProxy>,
    pub(crate) detecting: bool,
    pub(crate) seg_mode_from: usize,
}

impl ProxyUi {
    pub(crate) fn new(
        config: &Config,
        locale: Locale,
        window: &mut Window,
        cx: &mut Context<App>,
    ) -> Self {
        let initial = config.proxy.address.clone();
        let address_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(tr(locale, Text::SettingsProxyAddressPlaceholder))
                .default_value(initial)
        });
        Self {
            address_input,
            detected: None,
            detecting: false,
            seg_mode_from: proxy_mode_index(config.proxy.mode),
        }
    }
}

/// 按配置静态解析代理地址（仅用于 `boot.rs` 窗口创建前的手动模式；自动识别放后台不阻塞首帧）。
pub(crate) fn static_proxy_from_config(proxy: &ProxySettings) -> Option<String> {
    if !proxy.enabled || proxy.mode != ProxyMode::Manual {
        return None;
    }
    normalize_proxy_address(&proxy.address).ok()
}

impl App {
    /// 启动时绑定手动代理输入框监听；若开启了自动代理则在后台探测一次本机代理。
    pub(crate) fn init_proxy(&mut self, cx: &mut Context<Self>) {
        let input = self.proxy_ui.address_input.clone();
        cx.observe(&input, |this: &mut Self, input, cx| {
            let value = input.read(cx).value().to_string();
            if value == this.config.proxy.address {
                return;
            }
            this.config.proxy.address = value;
            this.schedule_settings_save(cx);
            if this.config.proxy.enabled && this.config.proxy.mode == ProxyMode::Manual {
                this.refresh_provider_proxy(cx);
            }
            cx.notify();
        })
        .detach();

        if self.config.proxy.enabled && self.config.proxy.mode == ProxyMode::Auto {
            self.refresh_detected_proxy(cx);
        }
    }

    /// 当前生效的全局代理 URL；未启用或无可用地址时返回 `None`（明确直连）。
    pub(crate) fn effective_proxy(&self) -> Option<String> {
        if !self.config.proxy.enabled {
            return None;
        }
        match self.config.proxy.mode {
            ProxyMode::Auto => self.proxy_ui.detected.as_ref().map(|item| item.url.clone()),
            ProxyMode::Manual => normalize_proxy_address(&self.config.proxy.address).ok(),
        }
    }

    /// 后台重新探测本机已开启的代理（系统代理 → 环境变量 → 常见本地端口）。
    pub(crate) fn refresh_detected_proxy(&mut self, cx: &mut Context<Self>) {
        if self.proxy_ui.detecting {
            return;
        }
        self.proxy_ui.detecting = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let detected = cx
                .background_executor()
                .spawn(async move { aimio_update::detect_local_proxy() })
                .await;
            this.update(cx, |this, cx| {
                this.proxy_ui.detecting = false;
                this.proxy_ui.detected = detected;
                if this.config.proxy.enabled && this.config.proxy.mode == ProxyMode::Auto {
                    this.refresh_provider_proxy(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn set_proxy_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.proxy.enabled = on;
        self.save_config(cx);
        if on && self.config.proxy.mode == ProxyMode::Auto {
            self.refresh_detected_proxy(cx);
        } else {
            self.refresh_provider_proxy(cx);
        }
        cx.notify();
    }

    pub(crate) fn set_proxy_mode(&mut self, mode: ProxyMode, cx: &mut Context<Self>) {
        if self.config.proxy.mode == mode {
            return;
        }
        self.proxy_ui.seg_mode_from = proxy_mode_index(self.config.proxy.mode);
        self.config.proxy.mode = mode;
        self.save_config(cx);
        if self.config.proxy.enabled && mode == ProxyMode::Auto && self.proxy_ui.detected.is_none()
        {
            self.refresh_detected_proxy(cx);
        } else {
            self.refresh_provider_proxy(cx);
        }
        cx.notify();
    }

    /// 通用页底部「网络代理」分组（分组标题 + 卡片）。
    pub(crate) fn proxy_section(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let enabled = self.config.proxy.enabled;
        let mode = self.config.proxy.mode;
        let mut content = card(cx).child(setting_row(
            "proxy-enabled-row",
            tr(locale, Text::SettingsProxyEnabled),
            tr(locale, Text::SettingsProxyEnabledDesc),
            Switch::new("settings-proxy-enabled")
                .checked(enabled)
                .focus_ring(false)
                .cursor_pointer()
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.set_proxy_enabled(*checked, cx);
                }))
                .into_any_element(),
            cx,
        ));

        if enabled {
            let mode_options: Vec<(SharedString, SharedString)> = vec![
                (
                    proxy_mode_value(ProxyMode::Auto),
                    tr(locale, Text::SettingsProxyModeAuto).into(),
                ),
                (
                    proxy_mode_value(ProxyMode::Manual),
                    tr(locale, Text::SettingsProxyModeManual).into(),
                ),
            ];
            let mode_seg = segmented(
                "proxy-mode",
                &mode_options,
                proxy_mode_value(mode),
                self.proxy_ui.seg_mode_from,
                self.choice_seg(ChoiceKey::ProxyMode, weak.clone()),
                cx,
            );
            content = content
                .child(divider(cx))
                .child(setting_row(
                    "proxy-mode-row",
                    tr(locale, Text::SettingsProxyMode),
                    tr(locale, Text::SettingsProxyModeDesc),
                    mode_seg,
                    cx,
                ))
                .child(divider(cx))
                .child(match mode {
                    ProxyMode::Auto => self.proxy_auto_row(locale, cx),
                    ProxyMode::Manual => self.proxy_manual_row(locale, cx),
                });
        }

        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsGroupProxy), cx))
            .child(content)
            .into_any_element()
    }

    fn proxy_auto_row(&self, locale: Locale, cx: &Context<Self>) -> AnyElement {
        let status: SharedString = if self.proxy_ui.detecting {
            tr(locale, Text::SettingsProxyDetecting).into()
        } else if let Some(detected) = &self.proxy_ui.detected {
            let source = match detected.source {
                ProxySource::System => tr(locale, Text::SettingsProxySourceSystem),
                ProxySource::Env => tr(locale, Text::SettingsProxySourceEnv),
                ProxySource::LocalPort => tr(locale, Text::SettingsProxySourceLocalPort),
            };
            fill(
                tr(locale, Text::SettingsProxyDetected),
                &[("url", &detected.url), ("source", source)],
            )
            .into()
        } else {
            tr(locale, Text::SettingsProxyNotFound).into()
        };
        let status_color = muted(cx);
        let redetect = (!self.proxy_ui.detecting).then(|| {
            Button::new("settings-proxy-redetect")
                .label(tr(locale, Text::SettingsProxyRedetect))
                .on_click(cx.listener(|this, _, _, cx| this.refresh_detected_proxy(cx)))
                .into_any_element()
        });
        h_flex()
            .w_full()
            .min_h(px(52.))
            .px(px(18.))
            .py(px(10.))
            .gap(px(16.))
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(crate::typography::small())
                    .text_color(status_color)
                    .child(status),
            )
            .children(redetect)
            .into_any_element()
    }

    fn proxy_manual_row(&self, locale: Locale, cx: &Context<Self>) -> AnyElement {
        let (hint, is_error): (SharedString, bool) =
            match normalize_proxy_address(&self.config.proxy.address) {
                Ok(url) => (
                    fill(
                        tr(locale, Text::SettingsProxyAddressResolved),
                        &[("url", &url)],
                    )
                    .into(),
                    false,
                ),
                Err(ProxyAddressError::Empty) => {
                    (tr(locale, Text::SettingsProxyAddressEmpty).into(), false)
                }
                Err(ProxyAddressError::Invalid) => {
                    (tr(locale, Text::SettingsProxyAddressInvalid).into(), true)
                }
            };
        let hint_color = if is_error {
            cx.theme().danger
        } else {
            muted(cx)
        };
        h_flex()
            .w_full()
            .min_h(px(58.))
            .px(px(18.))
            .py(px(10.))
            .gap(px(16.))
            .items_center()
            .justify_between()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(crate::typography::text())
                            .font_weight(crate::typography::ROW_WEIGHT)
                            .child(tr(locale, Text::SettingsProxyAddress)),
                    )
                    .child(
                        div()
                            .text_size(crate::typography::small())
                            .text_color(hint_color)
                            .child(hint),
                    ),
            )
            .child(
                div()
                    .w(px(230.))
                    .child(Input::new(&self.proxy_ui.address_input)),
            )
            .into_any_element()
    }
}
