use std::cell::Cell;

use gpui_kit::AppContext as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::gpui::{Context, Entity, Focusable as _, ParentElement as _, Window, px};
use loommd_config::{Protocol, ProviderKind};
use loommd_i18n::{Text, fill, tr};

use super::EDITOR_WIDTH;
use super::editor::ProviderEditor;
use super::picker::ServicePicker;
use crate::app::App;
impl App {
    /// 打开新建 / 编辑弹窗。`provider_id` 为 `None` 时是新建。
    pub(crate) fn open_provider_editor(
        &mut self,
        provider_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let editing = provider_id.is_some();
        let (kind, protocol, enabled, key_env, id, name, base_url, api_key, models) =
            match provider_id
                .as_deref()
                .and_then(|id| self.config.provider(id))
            {
                Some(provider) => (
                    provider.kind,
                    provider.protocol,
                    provider.enabled,
                    provider.key_env.clone(),
                    provider.id.clone(),
                    provider.name.clone(),
                    provider.base_url.clone(),
                    provider.api_key.clone(),
                    provider.models.clone(),
                ),
                None => {
                    let kind = ProviderKind::DeepSeek;
                    let preset = kind.preset();
                    (
                        kind,
                        Protocol::default(),
                        None,
                        None,
                        self.config.next_provider_id(kind),
                        self.config.unique_provider_name(kind.preset_name()),
                        preset.base_url.to_owned(),
                        String::new(),
                        Vec::new(),
                    )
                }
            };
        let app_weak = cx.weak_entity();
        let catalog = loommd_translate::catalog_models_for(&self.catalog, &name, &base_url);
        let editor = cx.new(|cx| {
            ProviderEditor::new(
                app_weak, locale, editing, kind, protocol, enabled, key_env, id, name, base_url,
                api_key, models, catalog, window, cx,
            )
        });
        let title = if editing {
            tr(locale, Text::SettingsProviderEditorEdit)
        } else {
            tr(locale, Text::SettingsProviderEditorNew)
        };
        self.present_editor(editor, title, window, cx);
    }

    /// 打开「添加服务」弹窗（筛选预设服务的网格）。
    pub(crate) fn open_service_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let locale = self.locale;
        let app_weak = cx.weak_entity();
        let picker = cx.new(|cx| ServicePicker::new(app_weak, locale, window, cx));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(tr(locale, Text::SettingsAddService))
                .w(px(760.))
                .child(picker.clone())
        });
    }

    /// 从「添加服务」选中一个预设：新建实例并直接进入编辑弹窗。
    pub(crate) fn open_provider_editor_from_preset(
        &mut self,
        name: String,
        base_url: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let kind = match name.as_str() {
            "DeepSeek" => ProviderKind::DeepSeek,
            "OpenCode Go" => ProviderKind::OpenCodeGo,
            "智谱 GLM" => ProviderKind::ZhipuGlm,
            _ => ProviderKind::Custom,
        };
        let id = self.config.next_provider_id(kind);
        let name = self.config.unique_provider_name(&name);
        let catalog = loommd_translate::catalog_models_for(&self.catalog, &name, &base_url);
        let app_weak = cx.weak_entity();
        let editor = cx.new(|cx| {
            ProviderEditor::new(
                app_weak,
                locale,
                false,
                kind,
                Protocol::default(),
                None,
                None,
                id,
                name,
                base_url,
                String::new(),
                Vec::new(),
                catalog,
                window,
                cx,
            )
        });
        self.present_editor(
            editor,
            tr(locale, Text::SettingsProviderEditorNew),
            window,
            cx,
        );
    }

    /// 统一的弹窗呈现：标题、宽度、首帧焦点落在 API key。
    fn present_editor(
        &self,
        editor: Entity<ProviderEditor>,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let first_frame = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first_frame.replace(false) {
                let handle = editor.read(cx).api_key.read(cx).focus_handle(cx);
                handle.focus(window, cx);
            }
            dialog
                .title(title)
                .w(px(EDITOR_WIDTH))
                .overlay_closable(false)
                .child(editor.clone())
        });
    }

    /// 删除确认；默认模型回退由 `Config::remove_provider` 负责。
    pub(crate) fn confirm_remove_provider(
        &mut self,
        id: String,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let locale = self.locale;
        let weak = cx.weak_entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let weak = weak.clone();
            let id = id.clone();
            alert
                .title(tr(locale, Text::SettingsDeleteTitle))
                .description(fill(
                    tr(locale, Text::SettingsDeleteDesc),
                    &[("name", &name)],
                ))
                .show_cancel(true)
                .ok_text(tr(locale, Text::SettingsDeleteConfirm))
                .on_ok({
                    let weak = weak.clone();
                    let id = id.clone();
                    move |_, _, cx| {
                        weak.update(cx, |this, cx| this.remove_provider(&id, cx))
                            .ok();
                        true
                    }
                })
        });
    }
}
