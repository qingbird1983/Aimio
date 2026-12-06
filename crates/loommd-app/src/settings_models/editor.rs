use gpui_kit::AppContext as _;
use std::collections::HashSet;

use gpui_kit::component::{ActiveTheme as _, WindowExt as _, h_flex, input::InputState, v_flex};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Styled as _, WeakEntity, Window,
    div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::{ModelProfile, Protocol, ProviderKind, ProviderProfile};
use loommd_i18n::{Locale, Text, tr};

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
    pub(crate) key_env: Option<String>,
    pub(crate) id: String,
    pub(crate) name: Entity<InputState>,
    pub(crate) base_url: Entity<InputState>,
    pub(crate) api_key: Entity<InputState>,
    pub(crate) manual_model: Entity<InputState>,
    pub(crate) query: Entity<InputState>,
    pub(crate) models: Vec<ModelProfile>,
    pub(crate) name_error: bool,
    pub(crate) url_error: bool,
    pub(crate) key_error: bool,
    pub(crate) test_result: Option<Result<(usize, u128), String>>,
    pub(crate) fetching: bool,
    pub(crate) fetch_error: Option<String>,
    pub(crate) picker_open: bool,
    pub(crate) fetched: Vec<String>,
    pub(crate) checked: HashSet<String>,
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
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            app,
            locale,
            editing,
            kind,
            protocol,
            enabled,
            key_env,
            id,
            name: Self::input(name, window, cx),
            base_url: Self::input(base_url, window, cx),
            api_key: Self::masked_input(api_key, window, cx),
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
            models,
            name_error: false,
            url_error: false,
            key_error: false,
            test_result: None,
            fetching: false,
            fetch_error: None,
            picker_open: false,
            fetched: Vec::new(),
            checked: HashSet::new(),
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
        let (id, name) = {
            let app = app.read(cx);
            (
                app.config.next_provider_id(kind),
                app.config.unique_provider_name(kind.preset_name()),
            )
        };
        self.id = id;
        self.name
            .update(cx, |state, cx| state.set_value(name, window, cx));
        self.base_url
            .update(cx, |state, cx| state.set_value(preset.base_url, window, cx));
        self.name_error = false;
        self.url_error = false;
        self.key_error = false;
    }

    pub(crate) fn add_manual_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.manual_model.read(cx).value().trim().to_owned();
        if id.is_empty() || self.models.iter().any(|model| model.id == id) {
            return;
        }
        if self.fetched.contains(&id) {
            self.checked.insert(id.clone());
        }
        self.models.push(ModelProfile::new(id));
        self.manual_model
            .update(cx, |state, cx| state.set_value("", window, cx));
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
            key_env: self.key_env.clone(),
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
