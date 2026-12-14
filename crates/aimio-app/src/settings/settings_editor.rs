//! 设置页 · 模型商编辑对话框(原版 `settings_models/{editor,view,fetch,right}.rs`)。
//!
//! cpui 对话框固定宽度,原版左右两栏在这里改为上下两段;操作与源码一致:
//! API key + 测试连接、高级设置(名称 / 地址 / 环境变量名 / 协议)、
//! 「该服务的模型」(勾选 / 拉取 / 手动添加)、「已添加模型」(开关 / 移除 / 参数)、取消 / 保存。

use std::collections::HashSet;

use aimio_config::{
    Attachments, ModelParams, ModelProfile, Protocol, ProviderKind, ProviderProfile,
};
use aimio_i18n::{Text, fill};
use cpui::{IconName, Ui};

use crate::app::App;
use crate::ui::components::row_divider;
use crate::ui::tokens::{SPACE_2, SPACE_3};

/// 编辑草稿:打开对话框时构造,保存或取消即丢弃(原版 `ProviderEditor`)。
pub(crate) struct ProviderEdit {
    /// 已有基座 id;None = 新建。
    pub(crate) id: Option<String>,
    pub(crate) kind: ProviderKind,
    pub(crate) name: String,
    pub(crate) base_url: String,
    pub(crate) api_key: String,
    pub(crate) key_env: String,
    /// 已添加模型(保存时原样写入配置)。
    pub(crate) models: Vec<ModelProfile>,
    /// 左侧可选模型 id(目录 ∪ 已添加 ∪ 服务端拉取)。
    pub(crate) available: Vec<String>,
    pub(crate) query: String,
    pub(crate) search_added: String,
    /// 手动添加模型的输入。
    pub(crate) manual: String,
    /// 右侧展开参数面板的模型 id。
    pub(crate) expanded: HashSet<String>,
    pub(crate) advanced: bool,
    /// 点过保存(错误提示只在保存尝试后出现,原版 save() 口径)。
    pub(crate) attempted: bool,
    /// 拉取 / 最近一次失败文案。
    pub(crate) error: Option<String>,
    /// 拉取 / 测试进行中。
    pub(crate) busy: bool,
}

/// 本帧发出的动作(闭包内只登记,闭包外执行)。
pub(crate) enum Request {
    Test,
    Fetch,
    Save,
    Close,
}

impl ProviderEdit {
    /// 打开已有基座(或新建空草稿)。
    pub(crate) fn open(id: Option<&str>, app: &App) -> Self {
        let mut edit = match id.and_then(|id| app.config.provider(id)) {
            Some(provider) => {
                let mut models = provider.models.clone();
                enrich_from_catalog(&mut models, &app.catalog);
                Self {
                    id: Some(provider.id.clone()),
                    kind: provider.kind,
                    name: provider.name.clone(),
                    base_url: provider.base_url.clone(),
                    api_key: provider.api_key.clone(),
                    key_env: provider.key_env.clone().unwrap_or_default(),
                    models,
                    available: Vec::new(),
                    query: String::new(),
                    search_added: String::new(),
                    manual: String::new(),
                    expanded: HashSet::new(),
                    advanced: false,
                    attempted: false,
                    error: None,
                    busy: false,
                }
            }
            None => Self {
                id: None,
                kind: ProviderKind::Custom,
                name: String::new(),
                base_url: String::new(),
                api_key: String::new(),
                key_env: String::new(),
                models: Vec::new(),
                available: Vec::new(),
                query: String::new(),
                search_added: String::new(),
                manual: String::new(),
                expanded: HashSet::new(),
                advanced: false,
                attempted: false,
                error: None,
                busy: false,
            },
        };
        edit.available = available_for(app, &edit.name, &edit.base_url, &edit.models);
        edit
    }

    /// 添加服务里选中预设后的草稿(原版 `open_provider_editor_from_preset`)。
    pub(crate) fn open_preset(name: &str, base_url: &str, kind: ProviderKind, app: &App) -> Self {
        let mut edit = Self::open(None, app);
        edit.kind = kind;
        edit.name = name.to_owned();
        edit.base_url = base_url.to_owned();
        edit.available = available_for(app, name, base_url, &edit.models);
        edit
    }

    /// 生效的 API key:输入框优先,空则按环境变量名读取。
    fn resolved_key(&self) -> String {
        let direct = self.api_key.trim();
        if !direct.is_empty() {
            return direct.to_owned();
        }
        let env_name = self.key_env.trim();
        if env_name.is_empty() {
            return String::new();
        }
        std::env::var(env_name)
            .ok()
            .map(|value| value.trim().to_owned())
            .unwrap_or_default()
    }

    /// 加入 / 移出已添加模型;加入时按目录回填元数据。
    pub(crate) fn toggle(&mut self, id: &str, checked: bool, catalog: &aimio_translate::Catalog) {
        if checked {
            if !self.models.iter().any(|model| model.id == id) {
                self.models.push(profile_for(id, catalog, &self.models));
            }
        } else {
            self.models.retain(|model| model.id != id);
        }
    }

    /// 左侧展示名:目录名 → 已添加显示名 → ID。
    pub(crate) fn display_name(&self, catalog: &aimio_translate::Catalog, id: &str) -> String {
        catalog
            .models
            .iter()
            .find(|entry| entry.id == id)
            .and_then(|entry| entry.name.clone())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                self.models
                    .iter()
                    .find(|model| model.id == id)
                    .map(|model| model.name.clone())
                    .filter(|name| !name.is_empty())
            })
            .unwrap_or_else(|| id.to_owned())
    }
}

/// 左侧列表:目录里该服务商的模型 ∪ 已添加。
fn available_for(app: &App, name: &str, base_url: &str, models: &[ModelProfile]) -> Vec<String> {
    let mut ids: Vec<String> = aimio_translate::catalog_models_for(&app.catalog, name, base_url)
        .iter()
        .map(|entry| entry.id.clone())
        .collect();
    for model in models {
        if !ids.contains(&model.id) {
            ids.push(model.id.clone());
        }
    }
    ids
}

/// 目录回填旧配置缺的参数(上下文 / 输出 / 显示名 / 推理 / 附件)。
fn enrich_from_catalog(models: &mut [ModelProfile], catalog: &aimio_translate::Catalog) {
    for model in models {
        let Some(entry) = catalog.models.iter().find(|entry| entry.id == model.id) else {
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
}

/// 构造带目录元数据的模型草稿。
fn profile_for(
    id: &str,
    catalog: &aimio_translate::Catalog,
    models: &[ModelProfile],
) -> ModelProfile {
    if let Some(model) = models.iter().find(|model| model.id == id) {
        return model.clone();
    }
    if let Some(entry) = catalog.models.iter().find(|entry| entry.id == id) {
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

/// 编辑对话框(模态;有草稿时每帧声明)。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.settings_edit.take() else {
        return;
    };
    if ui.dialog_dismissed("provider-edit") {
        return;
    }
    if !ui.is_dialog_open("provider-edit") {
        ui.open_dialog("provider-edit");
    }

    let title = if edit.id.is_some() {
        app.tr(Text::SettingsProviderEditorEdit)
    } else {
        app.tr(Text::SettingsProviderEditorNew)
    };
    let test_label = if edit.busy {
        app.tr(Text::SettingsTesting)
    } else {
        app.tr(Text::TestConnection)
    };
    let save_label = app.tr(Text::Save);
    let cancel_label = app.tr(Text::UnsavedCancel);
    let mut request: Option<Request> = None;

    ui.dialog("provider-edit").title(title).children(|ui| {
        // 上楣(标题)固定、页脚(取消/保存)固定,只有内容区滚动;滚动条落在面板内边距里。
        ui.column().w_fill().children(|ui| {
            // 内容区最高 = 窗口高减去面板边距、标题、页脚与内边距;小窗口保底 240。
            let max_content = (ui.window_size().1 - 220.).max(240.);
            ui.scroll().w_fill().max_h(max_content).children(|ui| {
                ui.column().w_fill().gap(SPACE_3).children(|ui| {
                    // 品牌标题:名称(空则预设名)+ 基址,logo 取首个模型 id 辅助识别。
                    let heading = if edit.name.trim().is_empty() {
                        edit.kind.preset_name().to_owned()
                    } else {
                        edit.name.trim().to_owned()
                    };
                    let heading_url = edit.base_url.trim().to_owned();
                    let small = ui.theme().font_size_sm;
                    let title_size = ui.theme().font_size + 2.;
                    let muted = ui.theme().muted_foreground;
                    let logo_hint = edit.models.first().map(|model| model.id.clone());
                    ui.row().w_fill().gap(10.).items_center().children(|ui| {
                        // 品牌标题:彩色 logo 32 + 名称(空则预设名)+ 基址。
                        crate::ui::provider_logo::show(
                            ui,
                            &heading,
                            &heading_url,
                            logo_hint.as_deref(),
                            32.,
                        );
                        ui.column().w_fill().gap(1.).children(|ui| {
                            ui.text(heading.clone()).text_size(title_size).truncate();
                            ui.text(heading_url.clone())
                                .text_size(small)
                                .text_color(muted)
                                .truncate();
                        });
                    });

                    // API key:标签在左上角;测试连接是输入框右侧同高的图标按钮(不并排小按钮)。
                    let key_label = app.tr(Text::SettingsApiKey);
                    ui.column().w_fill().gap(4.).children(|ui| {
                        ui.text(key_label).text_size(small).text_color(muted);
                        ui.row().w_fill().gap(8.).items_center().children(|ui| {
                            ui.text_input(&mut edit.api_key)
                                .password()
                                .revealable()
                                .placeholder(key_label)
                                .w_fill()
                                .h(32.);
                            let busy = edit.busy;
                            if !busy
                                && crate::ui::components::toolbar_button(
                                    ui,
                                    IconName::Play,
                                    test_label,
                                )
                                .clicked()
                            {
                                request = Some(Request::Test);
                            }
                        });
                    });

                    // 高级设置:折叠名称 / 地址 / 环境变量名 / 协议。
                    let advanced_label = app.tr(Text::SettingsAdvanced);
                    let key_error = edit.attempted
                        && edit.resolved_key().is_empty()
                        && !aimio_translate::is_local_endpoint(edit.base_url.trim());
                    let key_hint = key_error.then(|| app.tr(Text::SettingsProviderKeyMissing));
                    ui.row()
                        .w_fill()
                        .items_center()
                        .gap(SPACE_2)
                        .children(|ui| {
                            if ui
                                .button(advanced_label)
                                .ghost()
                                .small()
                                .icon(if edit.advanced {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .clicked()
                            {
                                edit.advanced = !edit.advanced;
                            }
                            if let Some(hint) = key_hint {
                                let danger = ui.theme().danger;
                                ui.text(hint).text_size(small).text_color(danger);
                            }
                        });
                    if edit.advanced {
                        advanced_fields(app, ui, &mut edit);
                    }

                    row_divider(ui);
                    crate::settings::settings_editor_models::available(
                        app,
                        ui,
                        &mut edit,
                        &mut request,
                    );
                    row_divider(ui);
                    crate::settings::settings_editor_models::added(app, ui, &mut edit);
                });
            });
            // 页脚固定在面板底部,不随内容滚动。
            ui.row()
                .w_fill()
                .justify_end()
                .gap(SPACE_2)
                .pt(12.)
                .children(|ui| {
                    if ui.button(cancel_label).ghost().clicked() {
                        request = Some(Request::Close);
                    }
                    if ui.button(save_label).primary().clicked() {
                        request = Some(Request::Save);
                    }
                });
        });
    });

    let save = matches!(request.as_ref(), Some(Request::Save));
    match request {
        Some(Request::Close) => {
            ui.close_dialog("provider-edit");
            return;
        }
        Some(Request::Test) => {
            let base_url = edit.base_url.trim().to_owned();
            let key = edit.resolved_key();
            edit.busy = true;
            crate::settings::settings_probe::test_connection(
                app,
                ui,
                crate::settings::settings_probe::DRAFT,
                base_url,
                key,
            );
        }
        Some(Request::Fetch) => {
            let base_url = edit.base_url.trim().to_owned();
            let key = edit.resolved_key();
            edit.busy = true;
            edit.error = None;
            crate::settings::settings_probe::fetch_models(
                app,
                ui,
                crate::settings::settings_probe::DRAFT,
                base_url,
                key,
            );
        }
        Some(Request::Save) | None => {}
    }

    // 取消:关闭即丢弃;保存:校验通过才 upsert,否则展开高级设置等待修正。
    let valid = !edit.name.trim().is_empty()
        && !app.config.name_taken(edit.name.trim(), edit.id.as_deref())
        && (edit.base_url.trim().starts_with("https://")
            || edit.base_url.trim().starts_with("http://"))
        && (!edit.resolved_key().is_empty()
            || aimio_translate::is_local_endpoint(edit.base_url.trim()));
    if save {
        if valid {
            commit(app, edit);
            ui.close_dialog("provider-edit");
            return;
        }
        edit.advanced = true;
        edit.attempted = true;
    }
    app.settings_edit = Some(edit);
}

/// 高级设置:名称 / 地址 / 环境变量名 / 协议(只读 OpenAI 兼容)。
fn advanced_fields(app: &App, ui: &mut Ui<'_>, edit: &mut ProviderEdit) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let label_size = ui.theme().font_size;
    let (name_label, url_label, env_label, protocol_label, protocol_value, protocol_note) = (
        app.tr(Text::SettingsProviderName),
        app.tr(Text::SettingsBaseUrl),
        app.tr(Text::SettingsKeyEnv),
        app.tr(Text::SettingsProtocol),
        app.tr(Text::SettingsProtocolOpenAi),
        app.tr(Text::SettingsProtocolOnly),
    );
    let name_taken = app.config.name_taken(edit.name.trim(), edit.id.as_deref());
    let name_bad = edit.attempted && (edit.name.trim().is_empty() || name_taken);
    let url_bad = edit.attempted
        && !(edit.base_url.trim().starts_with("https://")
            || edit.base_url.trim().starts_with("http://"));

    let field = |ui: &mut Ui<'_>,
                 label: &str,
                 hint: String,
                 bad: bool,
                 control: &mut dyn FnMut(&mut Ui<'_>)| {
        let danger = ui.theme().danger;
        ui.row().w_fill().items_start().gap(SPACE_3).children(|ui| {
            ui.column().w(92.).children(|ui| {
                ui.text(label).text_size(label_size);
            });
            ui.column().w_fill().gap(4.).children(|ui| {
                control(ui);
                ui.text(hint)
                    .text_size(small)
                    .text_color(if bad { danger } else { muted })
                    .truncate();
            });
        });
    };

    let name_hint = if name_bad {
        app.tr(Text::SettingsProviderNameTaken).to_owned()
    } else {
        app.tr(Text::SettingsProviderNameDesc).to_owned()
    };
    field(ui, name_label, name_hint, name_bad, &mut |ui| {
        ui.text_input(&mut edit.name)
            .placeholder(name_label)
            .w_fill();
    });
    let url_hint = if url_bad {
        app.tr(Text::SettingsProviderUrlInvalid).to_owned()
    } else {
        app.tr(Text::SettingsBaseUrlDesc).to_owned()
    };
    field(ui, url_label, url_hint, url_bad, &mut |ui| {
        ui.text_input(&mut edit.base_url)
            .placeholder(url_label)
            .w_fill();
    });
    field(ui, env_label, String::new(), false, &mut |ui| {
        ui.text_input(&mut edit.key_env)
            .placeholder("DEEPSEEK_API_KEY")
            .w_fill();
    });
    ui.row().w_fill().items_start().gap(SPACE_3).children(|ui| {
        ui.column().w(92.).children(|ui| {
            ui.text(protocol_label).text_size(label_size);
        });
        ui.column().gap(2.).children(|ui| {
            ui.text(protocol_value).text_size(label_size);
            ui.text(protocol_note).text_size(small).text_color(muted);
        });
    });
}

/// 保存:upsert 基座 + 写盘(原版 `ProviderEditor::save`)。
fn commit(app: &mut App, edit: ProviderEdit) {
    let name = edit.name.trim().to_owned();
    let base_url = edit.base_url.trim().trim_end_matches('/').to_owned();
    let name = app.config.resolve_provider_name(&name, edit.id.as_deref());
    let api_key = edit.api_key.trim().to_owned();
    let key_env = (!edit.key_env.trim().is_empty()).then(|| edit.key_env.trim().to_owned());
    let profile = match edit.id.clone() {
        Some(id) => match app.config.provider(&id).cloned() {
            Some(mut existing) => {
                existing.name = name;
                existing.base_url = base_url;
                existing.api_key = api_key;
                existing.key_env = key_env;
                existing.models = edit.models;
                existing
            }
            None => ProviderProfile {
                id,
                name,
                kind: edit.kind,
                base_url,
                protocol: Protocol::OpenAi,
                api_key,
                key_env,
                enabled: Some(true),
                models: edit.models,
            },
        },
        None => ProviderProfile {
            id: app.config.next_provider_id(edit.kind),
            name,
            kind: edit.kind,
            base_url,
            protocol: Protocol::OpenAi,
            api_key,
            key_env,
            enabled: Some(true),
            models: edit.models,
        },
    };
    app.config.upsert_provider(profile);
    app.config.ensure_translation_model();
    crate::settings::config_store::save_config(app);
}

/// 行内提示:拉取失败 / 空结果 + 重试(原版 fetch_error 行)。
pub(crate) fn fetch_hint(
    app: &App,
    ui: &mut Ui<'_>,
    edit: &ProviderEdit,
    request: &mut Option<Request>,
) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    if edit.busy {
        let label = app.tr(Text::SettingsFetchLoading);
        ui.text(label).text_size(small).text_color(muted);
    } else if let Some(error) = edit.error.as_ref() {
        let retry = app.tr(Text::SettingsFetchRetry);
        ui.row()
            .w_fill()
            .items_center()
            .gap(SPACE_2)
            .children(|ui| {
                let danger = ui.theme().danger;
                ui.text(error.clone())
                    .text_size(small)
                    .text_color(danger)
                    .truncate();
                if ui.button(retry).outline().small().clicked() {
                    *request = Some(Request::Fetch);
                }
            });
    }
}

/// 已选计数文案。
pub(crate) fn selected_count(app: &App, edit: &ProviderEdit) -> String {
    fill(
        app.tr(Text::SettingsSelectedCount),
        &[
            ("selected", &edit.models.len().to_string()),
            ("total", &edit.available.len().to_string()),
        ],
    )
}

/// 短 token 数:`1_000_000` → `1M`,`393_216` → `393K`;无值 `—`。
pub(crate) fn tokens(value: Option<u32>) -> String {
    match value {
        Some(value) if value >= 1_000_000 => {
            let scaled = value as f32 / 1_000_000.;
            if scaled.fract() == 0. {
                format!("{}M", scaled as u32)
            } else {
                format!("{scaled:.1}M")
            }
        }
        Some(value) if value >= 1_000 => format!("{}K", value / 1_000),
        Some(value) => value.to_string(),
        None => "—".to_owned(),
    }
}
