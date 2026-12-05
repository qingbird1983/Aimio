//! 设置页的六个分区：通用 / 外观 / 翻译 / 文档库 / 快捷键 / 关于。
//!
//! 弃用 gpui-kit `Settings`（固定布局、无滑动滑块与气泡），全部自绘。字段值一律从
//! [`crate::settings_view::SettingsMirror`] 读——渲染期间不能读 `App` 实体（P-010 坑 2）。

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    kbd::Kbd,
    slider::{Slider, SliderEvent},
    switch::Switch,
    v_flex,
};
use gpui_kit::gpui::{
    Action, AnyElement, App as GpuiApp, Context, IntoElement, ParentElement as _, SharedString,
    Styled as _, WeakEntity, Window, div, px,
};
use loommd_config::{BodyWidth, DefaultLayout, DefaultTranslation, Language, Startup, Theme};
use loommd_i18n::{Locale, Text, tr};

use crate::app::App;
use crate::file_dialog::{OpenFile, SaveAs};
use crate::save::Save;
use crate::segmented::segmented;
use crate::settings_view::{
    ChoiceKey, OpenSettings, body_width_value, default_layout_value, default_translation_value,
    language_value, startup_value, theme_of, theme_value,
};
use crate::settings_widgets::{
    DropdownCurrent, PickHandler, ROW_PAD_X, card, group_title, muted, setting_row, subtle,
};
use crate::sidebar::{AddFolder, ToggleSidebar};

/// 卡片内的行分隔线。
fn divider(cx: &GpuiApp) -> impl IntoElement {
    div().h(px(1.)).w_full().bg(cx.theme().border)
}

/// 当前选中值对应的界面文案（下拉触发器只显示文案，不显示英文枚举值）。
fn current_label(options: &[(SharedString, SharedString)], value: &SharedString) -> SharedString {
    options
        .iter()
        .find(|(candidate, _)| candidate == value)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| value.clone())
}

impl App {
    /// segmented 的写回回调：通用 / 外观两页共用，避免各写一份 `Rc<dyn Fn>`。
    fn choice_seg(&self, key: ChoiceKey, weak: WeakEntity<Self>) -> PickHandler<SharedString> {
        Rc::new(
            move |value: SharedString, _window: &mut Window, app: &mut GpuiApp| {
                weak.update(app, |this, cx| {
                    match key {
                        ChoiceKey::Theme => {
                            if let Some(v) = theme_of(value.as_ref()) {
                                this.set_theme(v, cx);
                            }
                        }
                        ChoiceKey::DefaultLayout => {
                            if let Some(v) = crate::settings_view::default_layout_of(value.as_ref())
                            {
                                this.set_default_layout(v, cx);
                            }
                        }
                        ChoiceKey::DefaultTranslation => {
                            if let Some(v) =
                                crate::settings_view::default_translation_of(value.as_ref())
                            {
                                this.set_default_translation(v, cx);
                            }
                        }
                        ChoiceKey::BodyWidth => {
                            if let Some(v) = crate::settings_view::body_width_of(value.as_ref()) {
                                this.set_body_width(v, cx);
                            }
                        }
                        _ => {}
                    }
                    cx.notify();
                })
                .ok();
            },
        )
    }

    pub(crate) fn general_page(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mirror = &self.mirror;
        let (lang, startup, show_fps, layout, translation, body_width) = (
            mirror.language.get(),
            mirror.startup.get(),
            mirror.show_fps.get(),
            mirror.default_layout.get(),
            mirror.default_translation.get(),
            mirror.body_width.get(),
        );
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
        // 英文枚举值只用于比较；触发器显示的是当前 locale 下的中文/英文文案。
        let language_current = language_value(lang);
        let language = self.setting_dropdown(
            "language",
            DropdownCurrent {
                value: language_current.clone(),
                label: current_label(&language_options, &language_current),
            },
            language_options,
            ChoiceKey::Language,
            weak,
            cx,
        );
        let startup_current = startup_value(startup);
        let startup = self.setting_dropdown(
            "startup",
            DropdownCurrent {
                value: startup_current.clone(),
                label: current_label(&startup_options, &startup_current),
            },
            startup_options,
            ChoiceKey::Startup,
            weak,
            cx,
        );
        // 「文档默认显示 / 翻译默认显示」是行为偏好，不是外观：归通用栏。
        let layout_options: Vec<(SharedString, SharedString)> = vec![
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
        let translation_options: Vec<(SharedString, SharedString)> = vec![
            (
                default_translation_value(DefaultTranslation::Replace),
                tr(locale, Text::TranslationView).into(),
            ),
            (
                default_translation_value(DefaultTranslation::SideBySide),
                tr(locale, Text::TranslationSideBySideShort).into(),
            ),
        ];
        let layout_seg = segmented(
            "layout",
            &layout_options,
            default_layout_value(layout),
            self.seg_layout_from,
            self.choice_seg(ChoiceKey::DefaultLayout, weak.clone()),
            cx,
        );
        let translation_seg = segmented(
            "translation",
            &translation_options,
            default_translation_value(translation),
            self.seg_translation_from,
            self.choice_seg(ChoiceKey::DefaultTranslation, weak.clone()),
            cx,
        );
        // 正文宽度：三档像素照 quiet-md `PageWidth`，只作用于单栏视图（Q-019）。
        let body_width_options: Vec<(SharedString, SharedString)> = vec![
            (
                body_width_value(BodyWidth::Standard),
                tr(locale, Text::BodyWidthStandard).into(),
            ),
            (
                body_width_value(BodyWidth::Wide),
                tr(locale, Text::BodyWidthWide).into(),
            ),
            (
                body_width_value(BodyWidth::Full),
                tr(locale, Text::BodyWidthFull).into(),
            ),
        ];
        let body_width_seg = segmented(
            "body-width",
            &body_width_options,
            body_width_value(body_width),
            self.seg_body_width_from,
            self.choice_seg(ChoiceKey::BodyWidth, weak.clone()),
            cx,
        );
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsGeneral), cx))
            .child(
                card(cx)
                    .child(setting_row(
                        "language-row",
                        tr(locale, Text::SettingsLanguage),
                        tr(locale, Text::SettingsLanguageDesc),
                        language,
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "startup-row",
                        tr(locale, Text::SettingsStartup),
                        tr(locale, Text::SettingsStartupDesc),
                        startup,
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "layout-row",
                        tr(locale, Text::SettingsDefaultLayout),
                        tr(locale, Text::SettingsDefaultLayoutDesc),
                        layout_seg,
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "translation-row",
                        tr(locale, Text::SettingsDefaultTranslation),
                        tr(locale, Text::SettingsDefaultTranslationDesc),
                        translation_seg,
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "body-width-row",
                        tr(locale, Text::SettingsBodyWidth),
                        tr(locale, Text::SettingsBodyWidthDesc),
                        body_width_seg,
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "fps-row",
                        tr(locale, Text::SettingsFpsHud),
                        tr(locale, Text::SettingsFpsHudDesc),
                        Switch::new("settings-fps")
                            .checked(show_fps)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.set_show_fps(*checked, cx);
                            }))
                            .into_any_element(),
                        cx,
                    )),
            )
            .into_any_element()
    }

    pub(crate) fn appearance_page(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mirror = &self.mirror;
        let theme = mirror.theme.get();
        let (glass, opacity) = (mirror.rail_glass.get(), mirror.rail_opacity.get());
        let theme_options: Vec<(SharedString, SharedString)> = vec![
            (
                theme_value(Theme::Light),
                tr(locale, Text::ThemeOptionLight).into(),
            ),
            (
                theme_value(Theme::Dark),
                tr(locale, Text::ThemeOptionDark).into(),
            ),
        ];
        let theme_seg = segmented(
            "theme",
            &theme_options,
            theme_value(theme),
            self.seg_theme_from,
            self.choice_seg(ChoiceKey::Theme, weak.clone()),
            cx,
        );
        let opacity_slider = self.opacity_slider.clone();
        let opacity_label = format!("{opacity}%");
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsAppearance), cx))
            .child(
                card(cx)
                    .child(setting_row(
                        "theme-row",
                        tr(locale, Text::SettingsTheme),
                        tr(locale, Text::SettingsThemeDesc),
                        theme_seg,
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "glass-row",
                        tr(locale, Text::SettingsRailGlass),
                        tr(locale, Text::SettingsRailGlassDesc),
                        Switch::new("settings-glass")
                            .checked(glass)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.set_rail_glass(*checked, cx);
                            }))
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "opacity-row",
                        tr(locale, Text::SettingsRailOpacity),
                        tr(locale, Text::SettingsRailOpacityDesc),
                        v_flex()
                            .w(px(280.))
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(crate::typography::small())
                                    .text_color(muted(cx))
                                    .child(opacity_label),
                            )
                            .child(Slider::new(&opacity_slider).w(px(280.)))
                            .into_any_element(),
                        cx,
                    )),
            )
            .into_any_element()
    }

    pub(crate) fn translation_page(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        let disable_reasoning = self.mirror.disable_reasoning.get();
        let api_key = self.api_key_input.clone();
        let base_url = self.settings_base_url.clone();
        let model = self.settings_model.clone();
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsTranslation), cx))
            .child(
                card(cx)
                    .child(setting_row(
                        "base-url-row",
                        tr(locale, Text::SettingsBaseUrl),
                        tr(locale, Text::SettingsBaseUrlDesc),
                        Input::new(&base_url)
                            .focus_bordered(false)
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "model-row",
                        tr(locale, Text::SettingsModel),
                        SharedString::from(""),
                        Input::new(&model)
                            .focus_bordered(false)
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "api-key-row",
                        tr(locale, Text::SettingsApiKey),
                        tr(locale, Text::SettingsApiKeyDesc),
                        Input::new(&api_key)
                            .focus_bordered(false)
                            .mask_toggle()
                            .w(px(360.))
                            .text_size(crate::typography::text())
                            .into_any_element(),
                        cx,
                    ))
                    .child(divider(cx))
                    .child(setting_row(
                        "reasoning-row",
                        tr(locale, Text::SettingsDisableReasoning),
                        tr(locale, Text::SettingsDisableReasoningDesc),
                        Switch::new("settings-reasoning")
                            .checked(disable_reasoning)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.set_disable_reasoning(*checked, cx);
                            }))
                            .into_any_element(),
                        cx,
                    )),
            )
            .into_any_element()
    }

    pub(crate) fn library_page(
        &self,
        locale: Locale,
        weak: &WeakEntity<Self>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let workspaces = self.mirror.workspaces.borrow().clone();
        let empty = workspaces.is_empty();
        let desc_color = muted(cx);
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsLibrary), cx))
            .child(
                card(cx)
                    .child(
                        div()
                            .px(px(ROW_PAD_X))
                            .py(px(17.))
                            .text_size(crate::typography::text())
                            .text_color(desc_color)
                            .child(tr(locale, Text::SettingsLibraryDesc)),
                    )
                    .children(if empty {
                        Some(
                            div()
                                .px(px(ROW_PAD_X))
                                .py(px(17.))
                                .text_size(crate::typography::text())
                                .text_color(desc_color)
                                .child(tr(locale, Text::SettingsLibraryEmpty)),
                        )
                    } else {
                        None
                    })
                    .children(workspaces.into_iter().map(|path| {
                        let weak = weak.clone();
                        h_flex()
                            .w_full()
                            .min_h(px(52.))
                            .items_center()
                            .justify_between()
                            .px(px(ROW_PAD_X))
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(crate::typography::text())
                                    .child(path.clone()),
                            )
                            .child(
                                Button::new(format!("remove-{path}"))
                                    .ghost()
                                    .small()
                                    .label(tr(locale, Text::SettingsRemoveFolder))
                                    .on_click(move |_, _, app| {
                                        weak.update(app, |this, cx| {
                                            this.remove_workspace(&path, cx)
                                        })
                                        .ok();
                                    }),
                            )
                    })),
            )
            .into_any_element()
    }

    pub(crate) fn shortcuts_page(
        &self,
        locale: Locale,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows: Vec<(SharedString, Box<dyn Action>)> = vec![
            (tr(locale, Text::Save).into(), Box::new(Save)),
            (tr(locale, Text::SaveAs).into(), Box::new(SaveAs)),
            (tr(locale, Text::OpenFile).into(), Box::new(OpenFile)),
            (tr(locale, Text::AddFolder).into(), Box::new(AddFolder)),
            (
                tr(locale, Text::ToggleSidebar).into(),
                Box::new(ToggleSidebar),
            ),
            (tr(locale, Text::Settings).into(), Box::new(OpenSettings)),
        ];
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsShortcuts), cx))
            .child(card(cx).children(rows.into_iter().map(|(label, action)| {
                h_flex()
                    .w_full()
                    .min_h(px(52.))
                    .px(px(18.))
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(14.)).child(label.clone()))
                    .child(
                        match Kbd::binding_for_action(action.as_ref(), None, window) {
                            Some(kbd) => kbd.into_any_element(),
                            None => div().into_any_element(),
                        },
                    )
            })))
            .into_any_element()
    }

    pub(crate) fn about_page(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        let subtle_color = subtle(cx);
        let row = |title: Text, value: SharedString| {
            h_flex()
                .w_full()
                .min_h(px(52.))
                .px(px(18.))
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(crate::typography::title())
                        .font_weight(crate::typography::HEADING_WEIGHT)
                        .child(tr(locale, title)),
                )
                .child(
                    div()
                        .text_size(crate::typography::text())
                        .text_color(subtle_color)
                        .child(value),
                )
        };
        v_flex()
            .w_full()
            .gap_2()
            .child(group_title(tr(locale, Text::SettingsAbout), cx))
            .child(
                card(cx)
                    .child(row(
                        Text::SettingsAboutVersion,
                        env!("CARGO_PKG_VERSION").into(),
                    ))
                    .child(divider(cx))
                    .child(row(
                        Text::SettingsAboutLicense,
                        tr(locale, Text::SettingsAboutLicenseValue).into(),
                    )),
            )
            .into_any_element()
    }

    /// 不透明度滑块的事件订阅（在 `App::new` 里调用一次）。
    pub(crate) fn watch_opacity(&self, cx: &mut Context<Self>) {
        let slider = self.opacity_slider.clone();
        cx.subscribe(&slider, |this, _slider, event: &SliderEvent, cx| {
            match event {
                // 拖动中：只更新内存并实时预览——`Change` 每动一格发一次，
                // 一次手势几十次同步写盘没有意义。
                SliderEvent::Change(value) => {
                    let next = value.end().round() as u8;
                    this.config.set_rail_opacity(next);
                    this.mirror.rail_opacity.set(this.config.rail_opacity);
                    cx.notify();
                }
                // 松手（或键盘 / 辅助技术步进后）：一次动作落盘一次。
                SliderEvent::Release(_) => this.save_config(cx),
            }
        })
        .detach();
    }
}
