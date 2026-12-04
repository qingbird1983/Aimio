//! 设置页的六个分区：通用 / 外观 / 翻译 / 文档库 / 快捷键 / 关于。
//!
//! 分区内容在 [`crate::settings_view::render_settings`] 里组装；这里只管每一页放什么。
//! 字段值一律从 [`crate::settings_view::SettingsMirror`] 读（渲染期间不能读 `App` 实体）。

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    kbd::Kbd,
    setting::{SettingField, SettingGroup, SettingItem, SettingPage},
    v_flex,
};
use gpui_kit::gpui::{
    Action, IntoElement, ParentElement as _, SharedString, Styled as _, WeakEntity, div,
};
use loommd_config::{DefaultLayout, DefaultTranslation, Language, Startup, Theme};
use loommd_i18n::{Locale, Text, tr};

use crate::app::App;
use crate::save::Save;
use crate::settings_view::{
    OpenSettings, ProviderField, default_layout_of, default_layout_value, default_translation_of,
    default_translation_value, language_of, language_value, startup_of, startup_value, theme_of,
    theme_value,
};
use crate::sidebar::{AddFolder, ToggleSidebar};

impl App {
    pub(crate) fn general_page(&self, locale: Locale, weak: &WeakEntity<Self>) -> SettingPage {
        let mirror = self.mirror.clone();
        let language_options = vec![
            (
                language_value(Language::ZhCn),
                tr(locale, Text::LanguageZhCn).into(),
            ),
            (
                language_value(Language::EnUs),
                tr(locale, Text::LanguageEnUs).into(),
            ),
        ];
        let startup_options = vec![
            (
                startup_value(Startup::LastDocument),
                tr(locale, Text::StartupLastDocument).into(),
            ),
            (
                startup_value(Startup::LastWorkspace),
                tr(locale, Text::StartupLastWorkspace).into(),
            ),
            (
                startup_value(Startup::Empty),
                tr(locale, Text::StartupEmpty).into(),
            ),
        ];
        SettingPage::new(tr(locale, Text::SettingsGeneral))
            .icon(IconName::Settings)
            .resettable(false)
            .group(
                SettingGroup::new()
                    .title(tr(locale, Text::SettingsGeneral))
                    .item(
                        SettingItem::new(
                            tr(locale, Text::SettingsLanguage),
                            SettingField::dropdown(
                                language_options,
                                {
                                    let cell = mirror.language.clone();
                                    move |_| language_value(cell.get())
                                },
                                {
                                    let weak = weak.clone();
                                    let cell = mirror.language.clone();
                                    move |value, cx| {
                                        let Some(language) = language_of(&value) else {
                                            return;
                                        };
                                        cell.set(language);
                                        weak.update(cx, |this, cx| this.set_language(language, cx))
                                            .ok();
                                    }
                                },
                            ),
                        )
                        .description(tr(locale, Text::SettingsLanguageDesc)),
                    )
                    .item(
                        SettingItem::new(
                            tr(locale, Text::SettingsStartup),
                            SettingField::dropdown(
                                startup_options,
                                {
                                    let cell = mirror.startup.clone();
                                    move |_| startup_value(cell.get())
                                },
                                {
                                    let weak = weak.clone();
                                    let cell = mirror.startup.clone();
                                    move |value, cx| {
                                        let Some(startup) = startup_of(&value) else {
                                            return;
                                        };
                                        cell.set(startup);
                                        weak.update(cx, |this, cx| this.set_startup(startup, cx))
                                            .ok();
                                    }
                                },
                            ),
                        )
                        .description(tr(locale, Text::SettingsStartupDesc)),
                    )
                    .item(
                        SettingItem::new(
                            tr(locale, Text::SettingsFpsHud),
                            SettingField::switch(
                                {
                                    let cell = mirror.show_fps.clone();
                                    move |_| cell.get()
                                },
                                {
                                    let weak = weak.clone();
                                    let cell = mirror.show_fps.clone();
                                    move |on, cx| {
                                        cell.set(on);
                                        weak.update(cx, |this, cx| this.set_show_fps(on, cx)).ok();
                                    }
                                },
                            ),
                        )
                        .description(tr(locale, Text::SettingsFpsHudDesc)),
                    ),
            )
    }

    pub(crate) fn appearance_page(&self, locale: Locale, weak: &WeakEntity<Self>) -> SettingPage {
        let mirror = self.mirror.clone();
        let options = vec![
            (
                theme_value(Theme::Light),
                tr(locale, Text::ThemeOptionLight).into(),
            ),
            (
                theme_value(Theme::Dark),
                tr(locale, Text::ThemeOptionDark).into(),
            ),
        ];
        let layout_options = vec![
            (
                default_layout_value(DefaultLayout::Source),
                tr(locale, Text::LayoutSource).into(),
            ),
            (
                default_layout_value(DefaultLayout::Split),
                tr(locale, Text::LayoutSplit).into(),
            ),
            (
                default_layout_value(DefaultLayout::Preview),
                tr(locale, Text::PanePreview).into(),
            ),
        ];
        let translation_options = vec![
            (
                default_translation_value(DefaultTranslation::Replace),
                tr(locale, Text::TranslationView).into(),
            ),
            (
                default_translation_value(DefaultTranslation::SideBySide),
                tr(locale, Text::TranslationSideBySideShort).into(),
            ),
        ];
        SettingPage::new(tr(locale, Text::SettingsAppearance))
            .icon(IconName::Palette)
            .resettable(false)
            .group(
                SettingGroup::new()
                    .title(tr(locale, Text::SettingsAppearance))
                    .item(
                        SettingItem::new(
                            tr(locale, Text::SettingsTheme),
                            SettingField::dropdown(
                                options,
                                {
                                    let cell = mirror.theme.clone();
                                    move |_| theme_value(cell.get())
                                },
                                {
                                    let weak = weak.clone();
                                    let cell = mirror.theme.clone();
                                    move |value, cx| {
                                        let Some(theme) = theme_of(&value) else {
                                            return;
                                        };
                                        cell.set(theme);
                                        weak.update(cx, |this, cx| this.set_theme(theme, cx)).ok();
                                    }
                                },
                            ),
                        )
                        .description(tr(locale, Text::SettingsThemeDesc)),
                    )
                    .item(
                        SettingItem::new(
                            tr(locale, Text::SettingsDefaultLayout),
                            SettingField::dropdown(
                                layout_options,
                                {
                                    let cell = mirror.default_layout.clone();
                                    move |_| default_layout_value(cell.get())
                                },
                                {
                                    let weak = weak.clone();
                                    let cell = mirror.default_layout.clone();
                                    move |value, cx| {
                                        let Some(layout) = default_layout_of(&value) else {
                                            return;
                                        };
                                        cell.set(layout);
                                        weak.update(cx, |this, cx| {
                                            this.set_default_layout(layout, cx)
                                        })
                                        .ok();
                                    }
                                },
                            ),
                        )
                        .description(tr(locale, Text::SettingsDefaultLayoutDesc)),
                    )
                    .item(
                        SettingItem::new(
                            tr(locale, Text::SettingsDefaultTranslation),
                            SettingField::dropdown(
                                translation_options,
                                {
                                    let cell = mirror.default_translation.clone();
                                    move |_| default_translation_value(cell.get())
                                },
                                {
                                    let weak = weak.clone();
                                    let cell = mirror.default_translation.clone();
                                    move |value, cx| {
                                        let Some(translation) = default_translation_of(&value)
                                        else {
                                            return;
                                        };
                                        cell.set(translation);
                                        weak.update(cx, |this, cx| {
                                            this.set_default_translation(translation, cx)
                                        })
                                        .ok();
                                    }
                                },
                            ),
                        )
                        .description(tr(locale, Text::SettingsDefaultTranslationDesc)),
                    ),
            )
    }

    pub(crate) fn translation_page(&self, locale: Locale, weak: &WeakEntity<Self>) -> SettingPage {
        let mirror = self.mirror.clone();
        let text_item = |title: Text,
                         description: Option<Text>,
                         cell: Rc<RefCell<String>>,
                         field: ProviderField,
                         weak: WeakEntity<Self>| {
            let item = SettingItem::new(
                tr(locale, title),
                SettingField::input(
                    {
                        let cell = cell.clone();
                        move |_| SharedString::from(cell.borrow().clone())
                    },
                    {
                        let weak = weak.clone();
                        let cell = cell.clone();
                        move |value: SharedString, cx| {
                            *cell.borrow_mut() = value.to_string();
                            weak.update(cx, |this, cx| {
                                this.set_provider_text(field, value.to_string(), cx)
                            })
                            .ok();
                        }
                    },
                ),
            );
            match description {
                Some(description) => item.description(tr(locale, description)),
                None => item,
            }
        };
        SettingPage::new(tr(locale, Text::SettingsTranslation))
            .icon(IconName::Globe)
            .resettable(false)
            .group(
                SettingGroup::new()
                    .title(tr(locale, Text::SettingsTranslation))
                    .item(text_item(
                        Text::SettingsBaseUrl,
                        Some(Text::SettingsBaseUrlDesc),
                        mirror.base_url.clone(),
                        ProviderField::BaseUrl,
                        weak.clone(),
                    ))
                    .item(text_item(
                        Text::SettingsModel,
                        None,
                        mirror.model.clone(),
                        ProviderField::Model,
                        weak.clone(),
                    ))
                    .item(
                        SettingItem::new(
                            tr(locale, Text::SettingsApiKey),
                            SettingField::render({
                                let input = self.api_key_input.clone();
                                move |_, _, _| Input::new(&input).mask_toggle().w_64()
                            }),
                        )
                        .description(tr(locale, Text::SettingsApiKeyDesc)),
                    )
                    .item(
                        SettingItem::new(
                            tr(locale, Text::SettingsDisableReasoning),
                            SettingField::switch(
                                {
                                    let cell = mirror.disable_reasoning.clone();
                                    move |_| cell.get()
                                },
                                {
                                    let weak = weak.clone();
                                    let cell = mirror.disable_reasoning.clone();
                                    move |on, cx| {
                                        cell.set(on);
                                        weak.update(cx, |this, cx| {
                                            this.set_disable_reasoning(on, cx)
                                        })
                                        .ok();
                                    }
                                },
                            ),
                        )
                        .description(tr(locale, Text::SettingsDisableReasoningDesc)),
                    ),
            )
    }

    pub(crate) fn library_page(&self, locale: Locale, weak: &WeakEntity<Self>) -> SettingPage {
        let workspaces = self.mirror.workspaces.clone();
        let weak = weak.clone();
        SettingPage::new(tr(locale, Text::SettingsLibrary))
            .icon(IconName::BookOpen)
            .resettable(false)
            .group(
                SettingGroup::new()
                    .title(tr(locale, Text::SettingsLibrary))
                    .description(tr(locale, Text::SettingsLibraryDesc))
                    .item(SettingItem::render(move |_, _, _| {
                        let items = workspaces.borrow().clone();
                        if items.is_empty() {
                            return div()
                                .text_sm()
                                .child(tr(locale, Text::SettingsLibraryEmpty))
                                .into_any_element();
                        }
                        v_flex()
                            .gap_1()
                            .children(items.into_iter().map(|path| {
                                let weak = weak.clone();
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_sm()
                                            .child(path.clone()),
                                    )
                                    .child(
                                        Button::new(format!("remove-{path}"))
                                            .ghost()
                                            .small()
                                            .label(tr(locale, Text::SettingsRemoveFolder))
                                            .on_click(move |_, _, cx| {
                                                weak.update(cx, |this, cx| {
                                                    this.remove_workspace(&path, cx)
                                                })
                                                .ok();
                                            }),
                                    )
                            }))
                            .into_any_element()
                    })),
            )
    }

    pub(crate) fn shortcuts_page(&self, locale: Locale) -> SettingPage {
        let rows: Vec<(SharedString, Box<dyn Action>)> = vec![
            (tr(locale, Text::Save).into(), Box::new(Save)),
            (tr(locale, Text::AddFolder).into(), Box::new(AddFolder)),
            (
                tr(locale, Text::ToggleSidebar).into(),
                Box::new(ToggleSidebar),
            ),
            (tr(locale, Text::Settings).into(), Box::new(OpenSettings)),
        ];
        SettingPage::new(tr(locale, Text::SettingsShortcuts))
            .icon(IconName::SquareTerminal)
            .resettable(false)
            .group(
                SettingGroup::new()
                    .title(tr(locale, Text::SettingsShortcuts))
                    .description(tr(locale, Text::SettingsShortcutsDesc))
                    .items(rows.into_iter().map(|(label, action)| {
                        SettingItem::render(move |_, window, _| {
                            h_flex()
                                .w_full()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(div().text_sm().child(label.clone()))
                                .child(
                                    match Kbd::binding_for_action(action.as_ref(), None, window) {
                                        Some(kbd) => kbd.into_any_element(),
                                        None => div().into_any_element(),
                                    },
                                )
                        })
                    })),
            )
    }

    pub(crate) fn about_page(&self, locale: Locale) -> SettingPage {
        let row = move |title: Text, value: SharedString| {
            SettingItem::render(move |_, _, cx| {
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().text_sm().child(tr(locale, title)))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(value.clone()),
                    )
            })
        };
        SettingPage::new(tr(locale, Text::SettingsAbout))
            .icon(IconName::Info)
            .resettable(false)
            .group(
                SettingGroup::new()
                    .title(tr(locale, Text::SettingsAbout))
                    .description(tr(locale, Text::SettingsAboutDescription))
                    .item(row(
                        Text::SettingsAboutVersion,
                        env!("CARGO_PKG_VERSION").into(),
                    ))
                    .item(row(
                        Text::SettingsAboutLicense,
                        tr(locale, Text::SettingsAboutLicenseValue).into(),
                    )),
            )
    }
}
