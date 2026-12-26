//! 设置页 · 模型页的数据与列表(原版 `settings_models.rs`)。
//!
//! 提示、服务列表、models.dev 目录状态、添加服务与编辑对话框。

use aimio_config::{ProviderKind, ProviderProfile};
use aimio_i18n::t;
use cpui::{IconName, Key, Sizing, Ui, accesskit::Role};

use crate::app::App;
use crate::settings::config_store::save_config;
use crate::ui::components::card;
use crate::ui::tokens::{SETTINGS_ROW_MIN_H, SETTINGS_ROW_PAD_X, SPACE_3};

/// 模型分区:提示行 + 服务列表 + 目录状态(标题行的添加服务由页面层给)。
pub(crate) fn render_models(app: &mut App, ui: &mut Ui<'_>) {
    // Q-158：目录懒加载——进入模型页才在后台读本地缓存，离开设置即释放。
    crate::settings::settings_probe::ensure_catalog_loaded(app, ui);
    let hint = t!("settings-models-hint");
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    // 副标题:与原版一样左右内距 16、下留 4(列表间距由外层 8 给)。
    ui.row().w_fill().px(16.).pb(4.).children(|ui| {
        ui.text(hint).text_size(small).text_color(muted);
    });
    render_providers(app, ui);
    catalog_card(app, ui);
    crate::settings::settings_editor::render(app, ui);
    render_add_dialog(app, ui);
}

/// 服务列表:每服务一张卡(原版 models_page),卡间 8。
fn render_providers(app: &mut App, ui: &mut Ui<'_>) {
    let mut remove: Option<String> = None;
    let mut edit: Option<String> = None;
    let mut toggle: Option<(String, bool)> = None;
    // (id, base_url, effective key) —— 与源码菜单里的「测试连接」对应。
    let mut test: Option<(String, String, String)> = None;
    if app.config.providers.is_empty() {
        let empty = t!("settings-no-providers");
        let empty_desc = t!("settings-no-providers-desc");
        let small = ui.theme().font_size_sm;
        let muted = ui.theme().muted_foreground;
        let title_size = ui.theme().font_size + 2.;
        card(ui, |ui| {
            ui.column()
                .w_fill()
                .items_center()
                .gap(6.)
                .px(18.)
                .py(28.)
                .children(|ui| {
                    ui.text(empty).text_size(title_size);
                    ui.text(empty_desc).text_size(small).text_color(muted);
                });
        });
    } else {
        // 直接借用配置渲染,不再每帧深拷贝全部服务商(含所有模型表)。
        let providers = &app.config.providers;
        ui.column().w_fill().gap(8.).children(|ui| {
            for provider in providers {
                card(ui, |ui| {
                    row(
                        ui,
                        &mut app.menu,
                        provider,
                        &mut edit,
                        &mut remove,
                        &mut toggle,
                        &mut test,
                    );
                });
            }
        });
    }
    if let Some((id, enabled)) = toggle
        && let Some(slot) = app.config.providers.iter_mut().find(|slot| slot.id == id)
    {
        slot.enabled = Some(enabled);
        save_config(app);
    }
    if let Some(id) = edit {
        app.settings_edit = Some(crate::settings::settings_editor::ProviderEdit::open(
            Some(&id),
            app,
        ));
    }
    if let Some(id) = remove {
        let _ = app.config.remove_provider(&id);
        // 被删基座若是默认模型来源,清掉引用。
        app.config.ensure_translation_model();
        save_config(app);
    }
    if let Some((id, base_url, key)) = test {
        crate::settings::settings_probe::test_connection(app, ui, &id, base_url, key);
    }
}

/// 一个服务卡:logo 24 / 名称 + 摘要 / 开关 / ⋯(原版 h_flex:min_h 62、gap 12、px 16)。
fn row(
    ui: &mut Ui<'_>,
    menus: &mut crate::ui::menu_system::MenuSystem,
    provider: &ProviderProfile,
    edit: &mut Option<String>,
    remove: &mut Option<String>,
    toggle: &mut Option<(String, bool)>,
    test: &mut Option<(String, String, String)>,
) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let size = ui.theme().font_size;
    let summary = format!(
        "{} · {}",
        provider_host(provider),
        t!(
            "settings-provider-models-count",
            count = provider.models.len()
        )
    );
    let title = provider.name.clone();
    let enabled = provider.is_enabled();
    let id = provider.id.clone();
    let test_target = (
        id.clone(),
        provider.base_url.clone(),
        provider.effective_api_key(),
    );
    ui.row()
        .w_fill()
        .min_h(SETTINGS_ROW_MIN_H)
        .items_center()
        .gap(SPACE_3)
        .px(16.)
        .children(|ui| {
            // 提供商彩色 logo(无图时品牌色首字):24,与名称两行垂直居中。
            crate::ui::provider_logo::show(
                ui,
                &provider.name,
                &provider.base_url,
                provider.models.first().map(|model| model.id.as_str()),
                24.,
            );
            // 名称 + 摘要:整块可点,进编辑对话框(原版 identity 块)。
            let identity_label = title.clone();
            let (identity, _) = ui.column().w_fill().gap(2.).children_with_response(|ui| {
                ui.text(title.clone())
                    .text_size(size)
                    .truncate()
                    .tooltip(title.clone());
                ui.text(summary.clone())
                    .text_size(small)
                    .text_color(muted)
                    .truncate()
                    .tooltip(summary.clone());
                ui.column()
                    .absolute()
                    .left(0.)
                    .top(0.)
                    .w_fill()
                    .h_fill()
                    .children_with_response(|ui| {
                        ui.canvas(Sizing::FILL, Sizing::FILL)
                            .rounded(crate::ui::tokens::RADIUS_ROW)
                            .focusable()
                            .keys(&[Key::Enter, Key::Space])
                            .aria_role(Role::Button)
                            .aria_label(identity_label)
                            .paint(|_| {})
                    })
                    .0
            });
            if crate::ui::components::activated(ui, &identity) {
                *edit = Some(id.clone());
            }
            let mut checked = enabled;
            if ui
                .switch(&mut checked, "")
                .aria_label(title.clone())
                .changed()
            {
                *toggle = Some((id.clone(), checked));
            }
            // ⋯ 菜单:编辑 / 测试连接 / 删除。
            let more = t!("menu-more");
            let trigger = crate::ui::components::icon_button(ui, IconName::More, more);
            let edit_label = t!("settings-provider-edit");
            let test_label = t!("settings-test-connection");
            let delete = t!("settings-remove-folder");
            enum ProviderMenu {
                Edit,
                Test,
                Delete,
            }
            let chosen =
                crate::ui::menu_system::dropdown(ui, menus, &trigger, cpui::Align::Start, |m| {
                    use crate::ui::menu_system::Item;
                    m.item(
                        Item::new(edit_label).icon(IconName::Edit),
                        ProviderMenu::Edit,
                    );
                    m.item(
                        Item::new(test_label).icon(IconName::Play),
                        ProviderMenu::Test,
                    );
                    m.item(
                        Item::new(delete).icon(IconName::Trash).danger(),
                        ProviderMenu::Delete,
                    );
                });
            match chosen {
                Some(ProviderMenu::Edit) => *edit = Some(id.clone()),
                Some(ProviderMenu::Test) => *test = Some(test_target.clone()),
                Some(ProviderMenu::Delete) => *remove = Some(id.clone()),
                None => {}
            }
        });
}

/// 基座 host(去协议与末尾斜杠),用于行摘要。
fn provider_host(provider: &ProviderProfile) -> String {
    provider
        .base_url
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .split('/')
        .next()
        .unwrap_or("")
        .to_owned()
}

/// 模型商种类的界面文案（`Provider*` 4 key 的唯一消费点；显示随语言，配置里的
/// 建议默认名仍走 `ProviderKind::preset_name` 的数据口径）。
pub(crate) fn kind_text(kind: ProviderKind) -> &'static str {
    match kind {
        ProviderKind::DeepSeek => "settings-provider-deep-seek",
        ProviderKind::OpenCodeGo => "settings-provider-open-code-go",
        ProviderKind::ZhipuGlm => "settings-provider-zhipu-glm",
        ProviderKind::Custom => "settings-provider-custom",
    }
}

/// 预设服务的显示名:四个内置种类走 i18n(`Provider*`),其余品牌名原样显示。
enum PresetLabel {
    Text(&'static str),
    Literal(&'static str),
}

impl PresetLabel {
    fn resolve(&self) -> String {
        match self {
            Self::Text(text) => aimio_i18n::tr(text).to_string(),
            Self::Literal(text) => (*text).to_owned(),
        }
    }
}

/// 预设服务(原版 settings_models/picker.rs 的顺序与基址;空基址 = 自定义端点)。
/// 种类随条目携带,不再从显示名反推(显示名随语言变化)。
struct Preset {
    label: PresetLabel,
    base_url: &'static str,
    kind: ProviderKind,
}

const PRESETS: &[Preset] = &[
    Preset {
        label: PresetLabel::Text("settings-provider-deep-seek"),
        base_url: "https://api.deepseek.com",
        kind: ProviderKind::DeepSeek,
    },
    Preset {
        label: PresetLabel::Text("settings-provider-open-code-go"),
        base_url: "https://opencode.ai/zen/go/v1",
        kind: ProviderKind::OpenCodeGo,
    },
    Preset {
        label: PresetLabel::Text("settings-provider-zhipu-glm"),
        base_url: "https://open.bigmodel.cn/api/paas/v4",
        kind: ProviderKind::ZhipuGlm,
    },
    Preset {
        label: PresetLabel::Literal("OpenAI"),
        base_url: "https://api.openai.com/v1",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Literal("Google Gemini"),
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Literal("OpenRouter"),
        base_url: "https://openrouter.ai/api/v1",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Literal("MiniMax"),
        base_url: "https://api.minimax.io/v1",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Literal("月之暗面 Kimi"),
        base_url: "https://api.moonshot.cn/v1",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Literal("通义千问"),
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Literal("硅基流动"),
        base_url: "https://api.siliconflow.cn/v1",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Literal("火山方舟"),
        base_url: "https://ark.cn-beijing.volces.com/api/v3",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Literal("小米 MiMo"),
        base_url: "https://api.xiaomimimo.com/v1",
        kind: ProviderKind::Custom,
    },
    Preset {
        label: PresetLabel::Text("settings-provider-custom"),
        base_url: "",
        kind: ProviderKind::Custom,
    },
];

/// 「添加服务」对话框:筛选 + 预设网格(原版 picker:3 列,名称 + 基址)。
fn render_add_dialog(app: &mut App, ui: &mut Ui<'_>) {
    if !app.settings_add_open {
        return;
    }
    if !ui.is_dialog_open("provider-add") {
        ui.open_dialog("provider-add");
    }
    let (title, hint, cancel) = (
        t!("settings-add-service"),
        t!("settings-filter-services"),
        t!("common-unsaved-cancel"),
    );
    let filter = app.settings_add_filter.to_lowercase();
    let edge = ui.theme().border;
    let muted = ui.theme().muted_foreground;
    let small = ui.theme().font_size_sm;
    let size = ui.theme().font_size;
    let section_label = t!("settings-api-key-section");
    let custom = t!("settings-custom-endpoint");
    let mut chosen: Option<(String, &'static str, ProviderKind)> = None;
    let mut cancelled = false;
    ui.dialog("provider-add").children(|ui| {
        // 与编辑模型商同一套:自绘上楣、内容区滚动、页脚固定、左右边距 24(pl4/pr20)。
        ui.column().w_fill().children(|ui| {
            ui.row().w_fill().px(4.).pb(8.).children(|ui| {
                let heading_size = ui.theme().font_size_heading;
                ui.text(title).text_size(heading_size);
            });
            let max_content = (ui.window_size().1 - 220.).max(240.);
            ui.scroll()
                .w_fill()
                .mr(-16.)
                .max_h(max_content)
                .children(|ui| {
                    ui.column().w_fill().pl(4.).pr(20.).gap(10.).children(|ui| {
                        let mut input = app.settings_add_filter.clone();
                        if ui
                            .add(
                                crate::ui::input::TextField::new(&mut input)
                                    .placeholder(hint)
                                    .w_fill(),
                            )
                            .changed()
                        {
                            app.settings_add_filter = input;
                        }
                        ui.text(section_label).text_size(small).text_color(muted);
                        // 两列网格:每卡 logo + 名称 + 基址;不足两列补等宽空位,行内卡片永远同宽。
                        let visible: Vec<(String, &'static str, ProviderKind)> = PRESETS
                            .iter()
                            .map(|preset| (preset.label.resolve(), preset.base_url, preset.kind))
                            .filter(|(name, base_url, _)| {
                                filter.is_empty()
                                    || name.to_lowercase().contains(&filter)
                                    || base_url.to_lowercase().contains(&filter)
                            })
                            .collect();
                        for chunk in visible.chunks(2) {
                            ui.row().w_fill().gap(8.).items_stretch().children(|ui| {
                                for (name, base_url, kind) in chunk {
                                    let kind = *kind;
                                    let display_url = if base_url.is_empty() {
                                        custom.to_string()
                                    } else {
                                        base_url
                                            .trim_start_matches("https://")
                                            .trim_start_matches("http://")
                                            .to_owned()
                                    };
                                    let label = name.clone();
                                    let (response, _) = ui
                                        .column()
                                        .w_fill()
                                        .min_h(58.)
                                        .px(10.)
                                        .py(8.)
                                        .rounded(10.)
                                        .border(1, edge)
                                        .children_with_response(|ui| {
                                            ui.row().w_fill().gap(10.).items_center().children(
                                                |ui| {
                                                    crate::ui::provider_logo::show(
                                                        ui, name, base_url, None, 22.,
                                                    );
                                                    ui.column().w_fill().gap(2.).children(|ui| {
                                                        ui.text(name)
                                                            .text_size(size)
                                                            .truncate()
                                                            .tooltip(name);
                                                        ui.text(display_url.clone())
                                                            .text_size(small)
                                                            .text_color(muted)
                                                            .truncate()
                                                            .tooltip(display_url.clone());
                                                    });
                                                },
                                            );
                                            ui.column()
                                                .absolute()
                                                .left(0.)
                                                .top(0.)
                                                .w_fill()
                                                .h_fill()
                                                .children_with_response(|ui| {
                                                    ui.canvas(Sizing::FILL, Sizing::FILL)
                                                        .rounded(10.)
                                                        .focusable()
                                                        .keys(&[Key::Enter, Key::Space])
                                                        .aria_role(Role::Button)
                                                        .aria_label(label)
                                                        .paint(|_| {})
                                                })
                                                .0
                                        });
                                    if crate::ui::components::activated(ui, &response) {
                                        chosen = Some((name.clone(), base_url, kind));
                                    }
                                }
                                if chunk.len() < 2 {
                                    ui.column().w_fill().min_h(58.).children(|_| {});
                                }
                            });
                        }
                    });
                });
            ui.row()
                .w_fill()
                .justify_end()
                .px(4.)
                .pt(12.)
                .children(|ui| {
                    if ui.button(cancel).ghost().clicked() {
                        cancelled = true;
                    }
                });
        });
    });
    // 点面板外(scrim)或 Esc:关闭并丢弃筛选(cpui 要求声明之后再问)。
    if ui.dialog_dismissed("provider-add") {
        app.settings_add_open = false;
        return;
    }
    if let Some((name, base_url, kind)) = chosen {
        ui.close_dialog("provider-add");
        app.settings_add_open = false;
        app.settings_edit = Some(crate::settings::settings_editor::ProviderEdit::open_preset(
            &name, base_url, kind, app,
        ));
    }
    if cancelled {
        ui.close_dialog("provider-add");
        app.settings_add_open = false;
    }
}

/// models.dev 目录状态 + 手动更新(原版模型页底部卡片)。
fn catalog_card(app: &mut App, ui: &mut Ui<'_>) {
    let small = ui.theme().font_size_sm;
    let muted = ui.theme().muted_foreground;
    let danger = ui.theme().danger;
    let line = if app.catalog.is_empty() {
        t!("settings-catalog-empty").to_string()
    } else {
        let base = t!(
            "settings-catalog-line",
            count = app.catalog.len().to_string()
        )
        .to_string();
        match crate::settings::settings_probe::catalog_age_days(&app.catalog) {
            Some(0) => format!("{base} · {}", t!("settings-catalog-today")),
            Some(days) => format!("{base} · {}", t!("settings-catalog-updated", days = days)),
            None => base,
        }
    };
    let update = if app.catalog_loading {
        t!("settings-catalog-updating")
    } else {
        t!("settings-catalog-update")
    };
    let error = app.catalog_error.clone();
    let mut refresh = false;
    card(ui, |ui| {
        ui.row()
            .w_fill()
            .min_h(54.)
            .items_center()
            .gap(SPACE_3)
            .px(SETTINGS_ROW_PAD_X)
            .children(|ui| {
                ui.text(line.clone())
                    .text_size(small)
                    .text_color(muted)
                    .truncate()
                    .tooltip(line);
                ui.spacer();
                if ui
                    .button(update)
                    .outline()
                    .small()
                    .disabled(app.catalog_loading)
                    .clicked()
                {
                    refresh = true;
                }
            });
        if let Some(error) = error {
            ui.row()
                .w_fill()
                .px(SETTINGS_ROW_PAD_X)
                .pb(10.)
                .children(|ui| {
                    ui.text(t!("settings-catalog-failed", error = error.to_string()).to_string())
                        .text_size(small)
                        .text_color(danger);
                });
        }
    });
    if refresh {
        crate::settings::settings_probe::refresh_catalog(app, ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_kind_text_maps_all_four_kinds_to_i18n() {
        assert_eq!(
            kind_text(ProviderKind::DeepSeek),
            "settings-provider-deep-seek"
        );
        assert_eq!(
            kind_text(ProviderKind::OpenCodeGo),
            "settings-provider-open-code-go"
        );
        assert_eq!(
            kind_text(ProviderKind::ZhipuGlm),
            "settings-provider-zhipu-glm"
        );
        assert_eq!(kind_text(ProviderKind::Custom), "settings-provider-custom");
    }

    #[test]
    fn provider_presets_carry_their_kind_instead_of_parsing_labels() {
        let kinds: Vec<ProviderKind> = PRESETS.iter().map(|preset| preset.kind).collect();
        assert!(kinds.contains(&ProviderKind::DeepSeek));
        assert!(kinds.contains(&ProviderKind::OpenCodeGo));
        assert!(kinds.contains(&ProviderKind::ZhipuGlm));
        let custom = PRESETS.last().unwrap();
        assert_eq!(custom.kind, ProviderKind::Custom);
        assert!(custom.base_url.is_empty());
    }
}
