//! 设置页 › 模型：保存 / 删除模型商实例、切换默认模型、重建运行时 provider。
//!
//! 数据模型见 `loommd_config::{ProviderProfile, ModelProfile, ModelRef}`（Q-038）。

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::gpui::Context;
use loommd_config::{ProviderProfile, TranslationEngine};
use loommd_i18n::{Text, fill, tr};
use loommd_translate::{
    CancelToken, FreeSource, OpenAiCompatible, TranslationProvider, TranslationRequest,
};

use crate::app::App;

/// 翻译页「测试连接」的当前状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum EngineTest {
    Running,
    Done { ok: bool, message: String },
}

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

    /// 当前生效的引擎。
    pub(crate) fn engine_kind(&self) -> TranslationEngine {
        self.config.translation_engine
    }

    /// 当前选中的免费翻译源；只有引擎 = 免费时才返回（未显式选择时回退第一个内置源）。
    pub(crate) fn free_source(&self) -> Option<FreeSource> {
        if self.config.translation_engine != TranslationEngine::Free {
            return None;
        }
        Some(
            self.config
                .free_translation
                .as_deref()
                .and_then(FreeSource::from_id)
                .unwrap_or(FreeSource::ALL[0]),
        )
    }

    /// 翻译服务类型开关：`free` / `model`。两类选择各自保留，不清空。
    pub(crate) fn set_engine_kind(&mut self, kind: &str, cx: &mut Context<Self>) {
        self.seg_engine_from = crate::settings_view::engine_index(self.config.translation_engine);
        match kind {
            "free" => self.config.translation_engine = TranslationEngine::Free,
            "model" => self.config.translation_engine = TranslationEngine::Model,
            _ => return,
        }
        self.engine_test = None;
        self.after_models_changed(cx);
    }

    /// 选择免费翻译源（同时把引擎切到免费）。
    pub(crate) fn set_free_source(&mut self, source: FreeSource, cx: &mut Context<Self>) {
        self.config.free_translation = Some(source.id().to_owned());
        self.config.translation_engine = TranslationEngine::Free;
        self.engine_test = None;
        self.after_models_changed(cx);
    }

    /// 切换默认模型的模型商：落到该实例第一个启用的模型，同时把引擎切到模型。
    pub(crate) fn set_default_provider(&mut self, provider_id: &str, cx: &mut Context<Self>) {
        let model_id = self
            .config
            .provider(provider_id)
            .and_then(|provider| provider.models.iter().find(|model| model.is_enabled()))
            .map(|model| model.id.clone());
        if let Some(model_id) = model_id {
            self.set_default_model(provider_id, &model_id, cx);
        }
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
        self.config.translation_engine = TranslationEngine::Model;
        self.engine_test = None;
        self.after_models_changed(cx);
    }

    /// 当前默认模型是否关闭思考模式（翻译不需要思考；默认关闭该开关）。
    pub(crate) fn disable_reasoning(&self) -> bool {
        self.config
            .default_selection()
            .is_some_and(|(_, model)| model.params.disable_reasoning.unwrap_or(false))
    }

    /// 设置当前默认模型是否请求关闭思考模式。
    pub(crate) fn set_disable_reasoning(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some((provider_id, model_id)) = self
            .config
            .default_selection()
            .map(|(provider, model)| (provider.id.clone(), model.id.clone()))
        else {
            return;
        };
        let Some(model) = self
            .config
            .providers
            .iter_mut()
            .find(|provider| provider.id == provider_id)
            .and_then(|provider| {
                provider
                    .models
                    .iter_mut()
                    .find(|model| model.id == model_id)
            })
        else {
            return;
        };
        model.params.disable_reasoning = Some(on);
        self.after_models_changed(cx);
    }

    /// 删除实例；默认模型回退到其余实例第一个可用模型（没有就清空）。
    pub(crate) fn remove_provider(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.config.remove_provider(id) {
            return;
        }
        self.after_models_changed(cx);
    }

    /// 模型配置变化后的统一收尾：默认模型有效性 → 缓存作用域 → 运行时 provider → 防抖落盘。
    fn after_models_changed(&mut self, cx: &mut Context<Self>) {
        self.config.ensure_default_model();
        self.apply_cache_scope();
        self.apply_provider(cx);
        self.schedule_settings_save(cx);
        cx.notify();
    }

    /// 启用 / 停用整个模型商；停用默认承载商会让默认模型回退到其余可用项。
    pub(crate) fn set_provider_enabled(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        let Some(provider) = self
            .config
            .providers
            .iter_mut()
            .find(|provider| provider.id == id)
        else {
            return;
        };
        provider.enabled = Some(on);
        self.after_models_changed(cx);
    }

    /// 启用 / 停用单个模型（默认模型下拉只列启用的模型）。
    /// 列表页暂不展开模型；编辑弹窗的逐模型设置下一轮接入。
    #[allow(dead_code)]
    pub(crate) fn set_model_enabled(
        &mut self,
        provider_id: &str,
        model_id: &str,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(model) = self
            .config
            .providers
            .iter_mut()
            .find(|provider| provider.id == provider_id)
            .and_then(|provider| {
                provider
                    .models
                    .iter_mut()
                    .find(|model| model.id == model_id)
            })
        else {
            return;
        };
        model.enabled = Some(on);
        self.after_models_changed(cx);
    }

    /// 从实例里移除一个模型；默认模型落在它身上时回退。
    /// 列表页暂不展开模型；下一轮接入编辑弹窗的模型管理。
    #[allow(dead_code)]
    pub(crate) fn remove_model(
        &mut self,
        provider_id: &str,
        model_id: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(provider) = self
            .config
            .providers
            .iter_mut()
            .find(|provider| provider.id == provider_id)
        else {
            return;
        };
        let before = provider.models.len();
        provider.models.retain(|model| model.id != model_id);
        if provider.models.len() == before {
            return;
        }
        self.config.ensure_default_model();
        self.after_models_changed(cx);
    }

    /// 测试免费源：发一句短翻译，结果写进行内测试状态（不写译文缓存）。
    pub(crate) fn test_free_source(&mut self, source: FreeSource, cx: &mut Context<Self>) {
        let provider = loommd_translate::build_free(source);
        let locale = self.locale;
        self.engine_test = Some(EngineTest::Running);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    provider.translate(
                        &TranslationRequest::to_chinese("Hello, world."),
                        &CancelToken::new(),
                        &mut |_| {},
                    )
                })
                .await;
            this.update(cx, |this, cx| {
                this.engine_test = Some(match result {
                    Ok(text) => EngineTest::Done {
                        ok: true,
                        message: fill(tr(locale, Text::TestFreeOk), &[("text", text.trim())]),
                    },
                    Err(error) => EngineTest::Done {
                        ok: false,
                        message: fill(
                            tr(locale, Text::TestConnectionFailed),
                            &[("error", &error.message(locale))],
                        ),
                    },
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 测试当前默认模型商：复用模型页的 `GET /models`，结果写进行内测试状态。
    pub(crate) fn test_current_model(&mut self, cx: &mut Context<Self>) {
        let target = self.config.default_selection().map(|(provider, model)| {
            (
                provider.base_url.clone(),
                provider.api_key.clone(),
                model.id.clone(),
            )
        });
        let Some((base_url, api_key, model)) = target else {
            self.engine_test = Some(EngineTest::Done {
                ok: false,
                message: tr(self.locale, Text::SettingsNoProviders).to_owned(),
            });
            cx.notify();
            return;
        };
        let client = Arc::new(OpenAiCompatible::new(base_url, api_key, model));
        let locale = self.locale;
        let started = std::time::Instant::now();
        self.engine_test = Some(EngineTest::Running);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.list_models() })
                .await;
            this.update(cx, |this, cx| {
                this.engine_test = Some(match result {
                    Ok(models) => EngineTest::Done {
                        ok: true,
                        message: fill(
                            tr(locale, Text::TestConnectionOk),
                            &[
                                ("count", &models.len().to_string()),
                                ("ms", &started.elapsed().as_millis().to_string()),
                            ],
                        ),
                    },
                    Err(error) => EngineTest::Done {
                        ok: false,
                        message: fill(
                            tr(locale, Text::TestConnectionFailed),
                            &[("error", &error.message(locale))],
                        ),
                    },
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 测试某个实例的连接（不影响默认模型）：后台 `GET /models`。
    pub(crate) fn test_provider(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(provider) = self.config.provider(id) else {
            return;
        };
        let base_url = provider.base_url.clone();
        let api_key = provider.api_key.clone();
        let model = provider
            .models
            .first()
            .map(|model| model.id.clone())
            .unwrap_or_else(|| "test".to_owned());
        let client = Arc::new(OpenAiCompatible::new(base_url, api_key, model));
        let locale = self.locale;
        let started = std::time::Instant::now();
        cx.spawn(async move |this, cx| {
            let task = cx
                .background_executor()
                .spawn(async move { client.list_models() });
            let result = task.await;
            this.update(cx, |this, cx| {
                this.message = Some(match result {
                    Ok(models) => fill(
                        tr(locale, Text::TestConnectionOk),
                        &[
                            ("count", &models.len().to_string()),
                            ("ms", &started.elapsed().as_millis().to_string()),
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

    /// 手动更新 models.dev 目录（拉取 → 解析 → 写用户目录缓存）。
    pub(crate) fn refresh_catalog(&mut self, cx: &mut Context<Self>) {
        if self.catalog_loading {
            return;
        }
        self.catalog_loading = true;
        self.catalog_error = None;
        cx.notify();
        let path = self.catalog_path.clone();
        cx.spawn(async move |this, cx| {
            let task = cx
                .background_executor()
                .spawn(async { loommd_translate::fetch_catalog() });
            let result = task.await;
            this.update(cx, |this, cx| {
                this.catalog_loading = false;
                match result {
                    Ok((catalog, raw, _)) => {
                        if let Some(path) = path.as_deref() {
                            let _ = loommd_translate::save_catalog_cache(path, &catalog, &raw);
                        }
                        this.catalog = catalog;
                        this.catalog_error = None;
                    }
                    Err(error) => this.catalog_error = Some(error.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 目录距今多少天；没有缓存时为 `None`。
    pub(crate) fn catalog_age_days(&self) -> Option<u64> {
        let fetched = self.catalog.fetched_at?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs();
        Some(now.saturating_sub(fetched) / 86_400)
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

    /// 按当前翻译服务重建 provider；失败时保留旧 provider 并在顶栏给原因。
    pub(crate) fn apply_provider(&mut self, cx: &mut Context<Self>) {
        if self.mock {
            self.message = Some(tr(self.locale, Text::SettingsProviderMock).to_owned());
            cx.notify();
            return;
        }
        let locale = self.locale;
        let free_source = self.free_source();
        let model_missing = self.config.translation_engine == TranslationEngine::Model
            && self.config.default_selection().is_none();
        let built: Result<Arc<dyn TranslationProvider>, loommd_translate::ProviderError> =
            if let Some(source) = free_source {
                Ok(Arc::from(loommd_translate::build_free(source)))
            } else {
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
                built.map(|provider| Arc::new(provider) as Arc<dyn TranslationProvider>)
            };
        match built {
            Ok(provider) => {
                self.provider = Some(provider);
                let service_name = free_source.map(|source| source.label(locale).to_owned());
                self.message = Some(match service_name {
                    Some(name) => {
                        fill(tr(locale, Text::SettingsEngineSwitched), &[("name", &name)])
                    }
                    None => match loommd_translate::env_overrides() {
                        Some(names) => fill(
                            tr(locale, Text::SettingsProviderEnvOverride),
                            &[("names", &names)],
                        ),
                        None => tr(locale, Text::SettingsProviderSaved).to_owned(),
                    },
                });
            }
            Err(error) => {
                if model_missing {
                    // 页面已经显示「还没有可用的模型商」空态并给出入口，不重复弹错误。
                    self.provider = None;
                } else {
                    self.message = Some(fill(
                        tr(locale, Text::SettingsProviderInvalid),
                        &[("error", &error.message(locale))],
                    ));
                }
            }
        }
        cx.notify();
    }
}
