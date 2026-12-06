//! 设置页 › 模型：保存 / 删除模型商实例、切换默认模型、重建运行时 provider。
//!
//! 数据模型见 `loommd_config::{ProviderProfile, ModelProfile, ModelRef}`（Q-038）。

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::gpui::Context;
use loommd_config::ProviderProfile;
use loommd_i18n::{Text, fill, tr};
use loommd_translate::{OpenAiCompatible, TranslationProvider};

use crate::app::App;

impl App {
    /// 保存一个实例（新建或编辑）：写配置、必要时设默认模型、重建运行时。
    ///
    /// 唯一一次自动默认：保存前还没有默认模型、且这个实例有模型时，把它的第一个模型设为默认。
    pub(crate) fn save_provider_profile(
        &mut self,
        profile: ProviderProfile,
        cx: &mut Context<Self>,
    ) {
        let had_default = self.config.default_model.is_some();
        let first_model = profile.models.first().map(|model| model.id.clone());
        let provider_id = profile.id.clone();
        self.config.upsert_provider(profile);
        if !had_default && let Some(model_id) = first_model {
            self.config.set_default_model(&provider_id, &model_id);
        }
        self.after_models_changed(cx);
    }

    /// 切换默认模型；实例或模型不存在时什么都不做。
    pub(crate) fn set_default_model(
        &mut self,
        provider_id: &str,
        model_id: &str,
        cx: &mut Context<Self>,
    ) {
        if !self.config.set_default_model(provider_id, model_id) {
            return;
        }
        self.after_models_changed(cx);
    }

    /// 切换默认模型商：默认模型落在该实例的第一个有模型上。
    pub(crate) fn set_default_provider(&mut self, provider_id: &str, cx: &mut Context<Self>) {
        let model_id = self
            .config
            .provider(provider_id)
            .and_then(|provider| provider.models.first())
            .map(|model| model.id.clone());
        if let Some(model_id) = model_id {
            self.set_default_model(provider_id, &model_id, cx);
        }
    }

    /// 删除实例；默认模型回退到其余实例第一个可用模型（没有就清空）。
    pub(crate) fn remove_provider(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.config.remove_provider(id) {
            return;
        }
        self.after_models_changed(cx);
    }

    /// 模型配置变化后的统一收尾：缓存作用域 → 运行时 provider → 防抖落盘。
    fn after_models_changed(&mut self, cx: &mut Context<Self>) {
        self.apply_cache_scope();
        self.apply_provider(cx);
        self.schedule_settings_save(cx);
        cx.notify();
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

    /// 按默认模型重建 provider；失败时保留旧 provider 并在顶栏给原因。
    pub(crate) fn apply_provider(&mut self, cx: &mut Context<Self>) {
        if self.mock {
            self.message = Some(tr(self.locale, Text::SettingsProviderMock).to_owned());
            cx.notify();
            return;
        }
        let built = match self.config.default_selection() {
            Some((provider, model)) => OpenAiCompatible::from_sources(
                Some(&provider.base_url),
                Some(&provider.api_key),
                Some(&model.id),
                model.params.disable_reasoning.unwrap_or(false),
            ),
            // 没有默认模型时仍允许纯环境变量（旧行为）。
            None => OpenAiCompatible::from_sources(None, None, None, false),
        };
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
