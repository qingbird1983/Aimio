use std::collections::HashSet;

use gpui_kit::AppContext as _;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, input::InputState, v_flex};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Styled as _, WeakEntity, Window,
    div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::{
    Attachments, ModelParams, ModelProfile, Protocol, ProviderKind, ProviderProfile,
};
use loommd_i18n::{Locale, Text, tr};
use loommd_translate::CatalogModel;

use super::LABEL_WIDTH;
use crate::app::App;
use crate::settings_widgets::muted;
use crate::typography;

/// 新建 / 编辑弹窗的独立实体；关闭弹窗即丢弃。
pub(crate) struct ProviderEditor {
    pub(crate) app: WeakEntity<App>,
    pub(crate) locale: Locale,
    pub(crate) editing: bool,
    pub(crate) kind: ProviderKind,
    /// 编辑已有实例时保留的字段；新建时取默认值。
    pub(crate) protocol: Protocol,
    pub(crate) enabled: Option<bool>,
    pub(crate) id: String,
    pub(crate) name: Entity<InputState>,
    pub(crate) base_url: Entity<InputState>,
    pub(crate) api_key: Entity<InputState>,
    pub(crate) key_env_input: Entity<InputState>,
    pub(crate) manual_model: Entity<InputState>,
    /// 左侧“该服务的模型”搜索。
    pub(crate) query: Entity<InputState>,
    /// 右侧“已添加模型”搜索。
    pub(crate) search_added: Entity<InputState>,
    /// 已添加的模型（右侧草稿，保存时原样写入配置）。
    pub(crate) models: Vec<ModelProfile>,
    /// 当前服务商在 models.dev 目录里的模型（左侧可用列表 + 参数回填）。
    pub(crate) catalog: Vec<CatalogModel>,
    /// 左侧列表的模型 ID（目录 ∪ 已添加 ∪ 服务端拉取）。
    pub(crate) available: Vec<String>,
    /// 右侧展开参数面板的模型 ID。
    pub(crate) expanded: HashSet<String>,
    pub(crate) show_advanced: bool,
    pub(crate) name_error: bool,
    pub(crate) url_error: bool,
    pub(crate) key_error: bool,
    pub(crate) test_result: Option<Result<(usize, u128), String>>,
    pub(crate) fetching: bool,
    pub(crate) fetch_error: Option<String>,
}

impl ProviderEditor {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        app: WeakEntity<App>,
        locale: Locale,
        editing: bool,
        kind: ProviderKind,
        protocol: Protocol,
        enabled: Option<bool>,
        key_env: Option<String>,
        id: String,
        name: String,
        base_url: String,
        api_key: String,
        models: Vec<ModelProfile>,
        catalog: Vec<CatalogModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut available: Vec<String> = catalog.iter().map(|entry| entry.id.clone()).collect();
        let mut models = models;
        // 用目录补全旧配置里缺的参数（上下文 / 输出 / 显示名 / 推理 / 附件）。
        for model in &mut models {
            let Some(entry) = catalog.iter().find(|entry| entry.id == model.id) else {
                continue;
            };
            if model.context_window.is_none() {
                model.context_window = entry.context_window;
            }
            if model.max_output.is_none() {
                model.max_output = entry.max_output;
            }
            if model.name == model.id
                && let Some(name) = &entry.name
                && !name.is_empty()
            {
                model.name = name.clone();
            }
            if model.reasoning.is_empty() {
                model.reasoning = entry.reasoning.clone();
            }
            if model.attachments == Attachments::default() {
                model.attachments = Attachments {
                    image: entry.supports_image(),
                    pdf: entry.supports_pdf(),
                    ..Attachments::default()
                };
            }
        }
        for model in &models {
            if !available.contains(&model.id) {
                available.push(model.id.clone());
            }
        }
        Self {
            app,
            locale,
            editing,
            kind,
            protocol,
            enabled,
            id,
            name: Self::input(name, window, cx),
            base_url: Self::input(base_url, window, cx),
            api_key: Self::masked_input(api_key, window, cx),
            key_env_input: Self::input_with_placeholder(
                key_env.unwrap_or_default(),
                "DEEPSEEK_API_KEY",
                window,
                cx,
            ),
            manual_model: Self::input_with_placeholder(
                String::new(),
                tr(locale, Text::SettingsAddModelPlaceholder),
                window,
                cx,
            ),
            query: Self::input_with_placeholder(
                String::new(),
                tr(locale, Text::SettingsSearchModels),
                window,
                cx,
            ),
            search_added: Self::input_with_placeholder(
                String::new(),
                tr(locale, Text::SettingsSearchAdded),
                window,
                cx,
            ),
            models,
            catalog,
            available,
            expanded: HashSet::new(),
            show_advanced: false,
            name_error: false,
            url_error: false,
            key_error: false,
            test_result: None,
            fetching: false,
            fetch_error: None,
        }
    }

    fn input(value: String, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        cx.new(|cx| InputState::new(window, cx).default_value(value))
    }

    fn input_with_placeholder(
        value: String,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(value)
        })
    }

    fn masked_input(
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .default_value(value)
        })
    }

    /// 左侧展示名：目录名优先，其次已添加模型的显示名，最后是 ID。
    pub(crate) fn model_name(&self, id: &str) -> String {
        if let Some(entry) = self.catalog.iter().find(|entry| entry.id == id)
            && let Some(name) = &entry.name
            && !name.is_empty()
        {
            return name.clone();
        }
        if let Some(model) = self.models.iter().find(|model| model.id == id)
            && !model.name.is_empty()
        {
            return model.name.clone();
        }
        id.to_owned()
    }

    /// 左侧勾选：把模型加入 / 移出右侧草稿，并从目录回填元数据。
    pub(crate) fn toggle_model(&mut self, id: &str, checked: bool, cx: &mut Context<Self>) {
        if checked {
            if !self.models.iter().any(|model| model.id == id) {
                self.models.push(self.profile_for(id));
            }
        } else {
            self.models.retain(|model| model.id != id);
        }
        cx.notify();
    }

    /// 已添加模型：构造带目录元数据的草稿。
    fn profile_for(&self, id: &str) -> ModelProfile {
        if let Some(model) = self.models.iter().find(|model| model.id == id) {
            return model.clone();
        }
        if let Some(entry) = self.catalog.iter().find(|entry| entry.id == id) {
            return ModelProfile {
                id: entry.id.clone(),
                name: entry
                    .name
                    .clone()
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| entry.id.clone()),
                enabled: Some(true),
                context_window: entry.context_window,
                max_output: entry.max_output,
                reasoning: entry.reasoning.clone(),
                attachments: Attachments {
                    image: entry.supports_image(),
                    pdf: entry.supports_pdf(),
                    ..Attachments::default()
                },
                params: ModelParams::default(),
            };
        }
        ModelProfile::new(id)
    }

    pub(crate) fn update_model(&mut self, id: &str, update: impl FnOnce(&mut ModelProfile)) {
        if let Some(model) = self.models.iter_mut().find(|model| model.id == id) {
            update(model);
        }
    }

    pub(crate) fn set_all_visible(&mut self, checked: bool, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value().to_ascii_lowercase();
        let visible: Vec<String> = self
            .available
            .iter()
            .filter(|id| id.to_ascii_lowercase().contains(&query))
            .cloned()
            .collect();
        for id in visible {
            self.toggle_model(&id, checked, cx);
        }
    }

    pub(crate) fn add_manual_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.manual_model.read(cx).value().trim().to_owned();
        if id.is_empty() {
            return;
        }
        if !self.available.contains(&id) {
            self.available.push(id.clone());
        }
        if !self.models.iter().any(|model| model.id == id) {
            self.models.push(self.profile_for(&id));
        }
        self.manual_model
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    pub(crate) fn kind_changed(
        &mut self,
        kind: ProviderKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editing || self.kind == kind {
            return;
        }
        self.kind = kind;
        let preset = kind.preset();
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let (id, name, catalog) = {
            let app = app.read(cx);
            (
                app.config.next_provider_id(kind),
                app.config.unique_provider_name(kind.preset_name()),
                loommd_translate::catalog_models_for(
                    &app.catalog,
                    kind.preset_name(),
                    preset.base_url,
                ),
            )
        };
        self.id = id;
        self.catalog = catalog;
        self.name
            .update(cx, |state, cx| state.set_value(name, window, cx));
        self.base_url
            .update(cx, |state, cx| state.set_value(preset.base_url, window, cx));
        self.available = self
            .catalog
            .iter()
            .map(|entry| entry.id.clone())
            .chain(self.models.iter().map(|model| model.id.clone()))
            .fold(Vec::new(), |mut list, id| {
                if !list.contains(&id) {
                    list.push(id);
                }
                list
            });
        self.name_error = false;
        self.url_error = false;
        self.key_error = false;
        cx.notify();
    }

    pub(crate) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        let base_url = self
            .base_url
            .read(cx)
            .value()
            .trim()
            .trim_end_matches('/')
            .to_owned();
        let api_key = self.api_key.read(cx).value().trim().to_owned();
        let key_env = self.key_env_input.read(cx).value().trim().to_owned();
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let name_taken = {
            let app = app.read(cx);
            app.config.name_taken(&name, Some(&self.id))
        };
        self.name_error = name.is_empty() || name_taken;
        self.url_error = !(base_url.starts_with("https://") || base_url.starts_with("http://"));
        self.key_error = api_key.is_empty();
        if self.name_error || self.url_error || self.key_error {
            cx.notify();
            return;
        }
        let profile = ProviderProfile {
            id: self.id.clone(),
            name,
            kind: self.kind,
            protocol: self.protocol,
            enabled: self.enabled,
            key_env: (!key_env.is_empty()).then_some(key_env),
            base_url,
            api_key,
            models: self.models.clone(),
        };
        app.update(cx, |app, cx| app.save_provider_profile(profile, cx));
        window.close_dialog(cx);
    }

    pub(crate) fn field(
        &self,
        label: Text,
        control: AnyElement,
        hint: Option<String>,
        bad: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
                    .child(tr(self.locale, label)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(control)
                    .when_some(hint, |this, hint| {
                        this.child(
                            div()
                                .text_size(typography::small())
                                .text_color(if bad { cx.theme().danger } else { muted(cx) })
                                .child(hint),
                        )
                    }),
            )
            .into_any_element()
    }
}
