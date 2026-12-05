//! 设置页 provider 写回：文本字段、模型商切换、拉取模型、测试连接、重建 provider。

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::gpui::{Context, Window};
use loommd_config::ProviderKind;
use loommd_i18n::{Text, fill, tr};
use loommd_translate::{OpenAiCompatible, TranslationProvider};

use crate::app::App;
use crate::settings_view::ProviderField;

impl App {
    /// provider 的文本字段变了：更新内存并重建 provider；落盘走防抖
    /// （`Change` 逐键触发，每敲一个字符同步写一次配置文件没有意义）。
    pub(crate) fn set_provider_text(
        &mut self,
        field: ProviderField,
        value: String,
        cx: &mut Context<Self>,
    ) {
        let trimmed = value.trim().to_owned();
        let next = (!trimmed.is_empty()).then_some(trimmed);
        let slot = match field {
            ProviderField::BaseUrl => &mut self.config.provider.base_url,
            ProviderField::Model => &mut self.config.provider.model,
            ProviderField::ApiKey => &mut self.config.provider.api_key,
        };
        if *slot == next {
            return;
        }
        *slot = next;
        match field {
            ProviderField::BaseUrl => *self.mirror.base_url.borrow_mut() = value,
            ProviderField::Model => *self.mirror.model.borrow_mut() = value,
            ProviderField::ApiKey => *self.mirror.api_key.borrow_mut() = value,
        }
        self.apply_provider(cx);
        self.schedule_settings_save(cx);
    }

    pub(crate) fn set_disable_reasoning(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.provider.disable_reasoning = Some(on);
        self.mirror.disable_reasoning.set(on);
        self.apply_provider(cx);
        self.schedule_settings_save(cx);
    }

    /// 切换内置模型商：写入预设 base_url / 模型，仍允许用户随后手改。
    pub(crate) fn set_provider_kind(
        &mut self,
        kind: ProviderKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.config.provider.kind = kind;
        self.fetched_models.clear();
        let preset = kind.preset();
        if !preset.base_url.is_empty() {
            self.config.provider.base_url = Some(preset.base_url.to_owned());
            self.settings_base_url
                .update(cx, |state, cx| state.set_value(preset.base_url, window, cx));
        }
        if !preset.model.is_empty() {
            self.config.provider.model = Some(preset.model.to_owned());
            self.settings_model
                .update(cx, |state, cx| state.set_value(preset.model, window, cx));
        }
        self.apply_provider(cx);
        self.schedule_settings_save(cx);
    }

    /// 「拉取模型」：后台请求 `GET /models`，成功后把第一个模型填进模型框。
    pub(crate) fn fetch_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(provider) = self.provider.clone() else {
            self.message = Some(tr(self.locale, Text::SettingsProviderInvalid).to_owned());
            cx.notify();
            return;
        };
        let entity = cx.entity();
        let task = cx
            .background_executor()
            .spawn(async move { provider.list_models() });
        cx.spawn_in(window, async move |_, window| {
            let result = task.await;
            window
                .update(|window, cx| {
                    entity.update(cx, |this, cx| this.apply_models_result(result, window, cx));
                })
                .ok();
        })
        .detach();
    }

    fn apply_models_result(
        &mut self,
        result: Result<Vec<String>, loommd_translate::ProviderError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(models) if !models.is_empty() => {
                let first = models[0].clone();
                self.fetched_models = models.clone();
                self.config.provider.model = Some(first.clone());
                self.settings_model
                    .update(cx, |state, cx| state.set_value(first.clone(), window, cx));
                self.apply_provider(cx);
                self.schedule_settings_save(cx);
                self.message = Some(fill(
                    tr(self.locale, Text::FetchModelsDone),
                    &[("count", &models.len().to_string()), ("model", &first)],
                ));
            }
            Ok(_) => {
                self.message = Some(tr(self.locale, Text::FetchModelsEmpty).to_owned());
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(self.locale, Text::FetchModelsFailed),
                    &[("error", &error.message(self.locale))],
                ));
            }
        }
        cx.notify();
    }

    /// 「测试连接」：后台请求 `GET /models`，显示延迟与模型数（或失败原因）。
    pub(crate) fn test_connection(&mut self, cx: &mut Context<Self>) {
        let Some(provider) = self.provider.clone() else {
            self.message = Some(tr(self.locale, Text::SettingsProviderInvalid).to_owned());
            cx.notify();
            return;
        };
        let locale = self.locale;
        let task = cx.background_executor().spawn(async move {
            let started = std::time::Instant::now();
            let result = provider.list_models();
            (result, started.elapsed().as_millis())
        });
        cx.spawn(async move |this, cx| {
            let (result, millis) = task.await;
            this.update(cx, |this, cx| {
                this.message = Some(match result {
                    Ok(models) => fill(
                        tr(locale, Text::TestConnectionOk),
                        &[
                            ("count", &models.len().to_string()),
                            ("ms", &millis.to_string()),
                        ],
                    ),
                    Err(error) => fill(
                        tr(locale, Text::TestConnectionFailed),
                        &[("error", &error.message(locale))],
                    ),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// provider 改动的防抖落盘：停止改动 300ms 后才写配置文件，期间再改就重置计时。
    pub(crate) fn schedule_settings_save(&mut self, cx: &mut Context<Self>) {
        const SETTINGS_SAVE_IDLE: Duration = Duration::from_millis(300);
        self.settings_save_task = None;
        self.settings_save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTINGS_SAVE_IDLE).await;
            this.update(cx, |this, cx| this.save_config(cx)).ok();
        }));
    }

    /// 按当前配置重建 provider；失败时保留旧 provider 并在顶栏给原因。
    fn apply_provider(&mut self, cx: &mut Context<Self>) {
        if self.mock {
            self.message = Some(tr(self.locale, Text::SettingsProviderMock).to_owned());
            cx.notify();
            return;
        }
        let provider = &self.config.provider;
        let built = OpenAiCompatible::from_sources(
            provider.base_url.as_deref(),
            provider.api_key.as_deref(),
            provider.model.as_deref(),
            provider.disable_reasoning.unwrap_or(false),
        );
        match built {
            Ok(provider) => {
                self.provider = Some(Arc::new(provider) as Arc<dyn TranslationProvider>);
                // 环境变量优先于配置文件（Q-008 决策）：有覆盖项时「已保存」会误导——
                // 用户以为改好了模型，运行时仍是环境变量的值。
                self.message = Some(match loommd_translate::env_overrides() {
                    Some(names) => fill(
                        tr(self.locale, Text::SettingsProviderEnvOverride),
                        &[("names", &names)],
                    ),
                    None => tr(self.locale, Text::SettingsProviderSaved).to_owned(),
                });
            }
            Err(error) => {
                self.message = Some(fill(
                    tr(self.locale, Text::SettingsProviderInvalid),
                    &[("error", &error.message(self.locale))],
                ));
            }
        }
        cx.notify();
    }
}
