//! 设置页：入口、字段镜像与写回（六个分区的内容在 `settings_pages.rs`）。
//!
//! gpui-kit 的 `Settings` 字段是**受控**的：`value` 闭包在渲染期间被调用，那一刻不能再读
//! `App` 实体（gpui 双重租借，P-010 坑 2）。所以每个字段的值另存一份镜像 [`SettingsMirror`]，
//! 写回时才经 `WeakEntity<App>` 落到配置并重建 provider。
//!
//! 设置页整页替换主区（文档侧栏与顶栏都不画），左上角返回；分区导航宽度沿用文档侧栏。

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::AppContext as _;
use gpui_kit::actions;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _, Theme as KitTheme,
    button::{Button, ButtonVariants as _},
    group_box::GroupBoxVariant,
    h_flex,
    input::{InputEvent, InputState},
    setting::Settings,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, WindowControlArea, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::{Config, DefaultLayout, DefaultTranslation, Language, Startup, Theme};
use loommd_i18n::{Locale, Text, fill, tr};
use loommd_translate::{OpenAiCompatible, TranslationProvider};

use crate::app::{App, MainView};
use crate::boot::{ui_locale, ui_theme_mode};
use crate::sidebar::SIDEBAR_WIDTH;
use crate::title_bar::window_controls;

actions!([OpenSettings]);

/// 下拉项的值：与 `config.json` 里写入的字面量一致，改动时两处一起改。
pub(crate) const LANGUAGE_ZH: &str = "zh-CN";
pub(crate) const LANGUAGE_EN: &str = "en-US";
pub(crate) const THEME_LIGHT: &str = "light";
pub(crate) const THEME_DARK: &str = "dark";
pub(crate) const STARTUP_LAST_DOCUMENT: &str = "last_document";
pub(crate) const STARTUP_LAST_WORKSPACE: &str = "last_workspace";
pub(crate) const STARTUP_EMPTY: &str = "empty";
pub(crate) const LAYOUT_SOURCE: &str = "source";
pub(crate) const LAYOUT_SPLIT: &str = "split";
pub(crate) const LAYOUT_PREVIEW: &str = "preview";
pub(crate) const TRANSLATION_REPLACE: &str = "replace";
pub(crate) const TRANSLATION_SIDE_BY_SIDE: &str = "side_by_side";

/// provider 的文本字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProviderField {
    BaseUrl,
    Model,
    ApiKey,
}

/// 字段值的镜像：渲染期间可读，且不碰 `App` 实体。
#[derive(Clone)]
pub(crate) struct SettingsMirror {
    pub(crate) theme: Rc<Cell<Theme>>,
    pub(crate) language: Rc<Cell<Language>>,
    pub(crate) startup: Rc<Cell<Startup>>,
    pub(crate) default_layout: Rc<Cell<DefaultLayout>>,
    pub(crate) default_translation: Rc<Cell<DefaultTranslation>>,
    pub(crate) show_fps: Rc<Cell<bool>>,
    pub(crate) disable_reasoning: Rc<Cell<bool>>,
    pub(crate) base_url: Rc<RefCell<String>>,
    pub(crate) model: Rc<RefCell<String>>,
    pub(crate) api_key: Rc<RefCell<String>>,
    pub(crate) workspaces: Rc<RefCell<Vec<String>>>,
}

impl SettingsMirror {
    pub(crate) fn new(config: &Config, show_fps: bool) -> Self {
        let provider = &config.provider;
        Self {
            theme: Rc::new(Cell::new(config.theme)),
            language: Rc::new(Cell::new(config.language)),
            startup: Rc::new(Cell::new(config.startup)),
            default_layout: Rc::new(Cell::new(config.default_layout)),
            default_translation: Rc::new(Cell::new(config.default_translation)),
            show_fps: Rc::new(Cell::new(show_fps)),
            disable_reasoning: Rc::new(Cell::new(provider.disable_reasoning.unwrap_or(false))),
            base_url: Rc::new(RefCell::new(text_of(&provider.base_url))),
            model: Rc::new(RefCell::new(text_of(&provider.model))),
            api_key: Rc::new(RefCell::new(text_of(&provider.api_key))),
            workspaces: Rc::new(RefCell::new(config.workspaces.clone())),
        }
    }
}

fn text_of(value: &Option<String>) -> String {
    value.clone().unwrap_or_default()
}

pub(crate) fn language_value(language: Language) -> SharedString {
    match language {
        Language::ZhCn => LANGUAGE_ZH,
        Language::EnUs => LANGUAGE_EN,
    }
    .into()
}

pub(crate) fn language_of(value: &str) -> Option<Language> {
    match value {
        LANGUAGE_ZH => Some(Language::ZhCn),
        LANGUAGE_EN => Some(Language::EnUs),
        _ => None,
    }
}

pub(crate) fn theme_value(theme: Theme) -> SharedString {
    match theme {
        Theme::Light => THEME_LIGHT,
        Theme::Dark => THEME_DARK,
    }
    .into()
}

pub(crate) fn theme_of(value: &str) -> Option<Theme> {
    match value {
        THEME_LIGHT => Some(Theme::Light),
        THEME_DARK => Some(Theme::Dark),
        _ => None,
    }
}

pub(crate) fn startup_value(startup: Startup) -> SharedString {
    match startup {
        Startup::LastDocument => STARTUP_LAST_DOCUMENT,
        Startup::LastWorkspace => STARTUP_LAST_WORKSPACE,
        Startup::Empty => STARTUP_EMPTY,
    }
    .into()
}

pub(crate) fn startup_of(value: &str) -> Option<Startup> {
    match value {
        STARTUP_LAST_DOCUMENT => Some(Startup::LastDocument),
        STARTUP_LAST_WORKSPACE => Some(Startup::LastWorkspace),
        STARTUP_EMPTY => Some(Startup::Empty),
        _ => None,
    }
}

pub(crate) fn default_layout_value(layout: DefaultLayout) -> SharedString {
    match layout {
        DefaultLayout::Source => LAYOUT_SOURCE,
        DefaultLayout::Split => LAYOUT_SPLIT,
        DefaultLayout::Preview => LAYOUT_PREVIEW,
    }
    .into()
}

pub(crate) fn default_layout_of(value: &str) -> Option<DefaultLayout> {
    match value {
        LAYOUT_SOURCE => Some(DefaultLayout::Source),
        LAYOUT_SPLIT => Some(DefaultLayout::Split),
        LAYOUT_PREVIEW => Some(DefaultLayout::Preview),
        _ => None,
    }
}

pub(crate) fn default_translation_value(translation: DefaultTranslation) -> SharedString {
    match translation {
        DefaultTranslation::Replace => TRANSLATION_REPLACE,
        DefaultTranslation::SideBySide => TRANSLATION_SIDE_BY_SIDE,
    }
    .into()
}

pub(crate) fn default_translation_of(value: &str) -> Option<DefaultTranslation> {
    match value {
        TRANSLATION_REPLACE => Some(DefaultTranslation::Replace),
        TRANSLATION_SIDE_BY_SIDE => Some(DefaultTranslation::SideBySide),
        _ => None,
    }
}

/// 配置语言 → gpui-kit 自己的文案语言（它的键是 `zh-CN` / `en`）。
pub(crate) fn kit_locale(language: Language) -> &'static str {
    match language {
        Language::ZhCn => "zh-CN",
        Language::EnUs => "en",
    }
}

impl App {
    /// 新建 API key 输入框：遮罩显示，右侧带「显示 / 隐藏」按钮。
    pub(crate) fn new_api_key_input(
        key: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .default_value(text_of(&key))
        });
        cx.subscribe(&input, |this: &mut Self, input, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Change) {
                return;
            }
            let value = input.read(cx).value().to_string();
            this.set_provider_text(ProviderField::ApiKey, value, cx);
        })
        .detach();
        input
    }

    pub(crate) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.config.theme = theme;
        self.mirror.theme.set(theme);
        KitTheme::change(ui_theme_mode(theme), None, cx);
        self.save_config(cx);
        cx.notify();
    }

    pub(crate) fn set_language(&mut self, language: Language, cx: &mut Context<Self>) {
        self.config.language = language;
        self.mirror.language.set(language);
        self.locale = ui_locale(language);
        gpui_kit::component::set_locale(kit_locale(language));
        self.save_config(cx);
        cx.notify();
    }

    pub(crate) fn set_startup(&mut self, startup: Startup, cx: &mut Context<Self>) {
        self.config.startup = startup;
        self.mirror.startup.set(startup);
        self.save_config(cx);
        cx.notify();
    }

    /// 文档默认布局：只在下次打开文档时生效，不动当前窗口的布局。
    pub(crate) fn set_default_layout(&mut self, layout: DefaultLayout, cx: &mut Context<Self>) {
        self.config.default_layout = layout;
        self.mirror.default_layout.set(layout);
        self.save_config(cx);
        cx.notify();
    }

    /// 译文默认呈现方式：只在下次打开文档时生效，不动当前窗口的译文视图。
    pub(crate) fn set_default_translation(
        &mut self,
        translation: DefaultTranslation,
        cx: &mut Context<Self>,
    ) {
        self.config.default_translation = translation;
        self.mirror.default_translation.set(translation);
        self.save_config(cx);
        cx.notify();
    }

    pub(crate) fn set_show_fps(&mut self, on: bool, cx: &mut Context<Self>) {
        self.show_fps = on;
        self.mirror.show_fps.set(on);
        cx.notify();
    }

    /// provider 的文本字段变了：写回配置并重建 provider。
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
    }

    pub(crate) fn set_disable_reasoning(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.provider.disable_reasoning = Some(on);
        self.mirror.disable_reasoning.set(on);
        self.apply_provider(cx);
    }

    /// 按当前配置重建 provider；失败时保留旧 provider 并在状态栏给原因。
    fn apply_provider(&mut self, cx: &mut Context<Self>) {
        self.save_config(cx);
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
                self.message = Some(tr(self.locale, Text::SettingsProviderSaved).to_owned());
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

    /// 从文档库移除一个文件夹；侧栏同步重扫。
    pub(crate) fn remove_workspace(&mut self, path: &str, cx: &mut Context<Self>) {
        if !self.config.remove_workspace(path) {
            return;
        }
        self.mirror
            .workspaces
            .borrow_mut()
            .retain(|item| item != path);
        self.workspaces = self
            .config
            .workspaces
            .iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        self.save_config(cx);
        self.rescan_workspaces(cx);
        cx.notify();
    }

    /// 侧栏新增文件夹后同步镜像（设置页的文档库分区读它）。
    pub(crate) fn sync_workspace_mirror(&self) {
        *self.mirror.workspaces.borrow_mut() = self.config.workspaces.clone();
    }

    pub(crate) fn render_settings(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let weak = cx.weak_entity();
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_settings_header(locale, window, cx))
            .child(
                Settings::new("loommd-settings")
                    .sidebar_width(px(SIDEBAR_WIDTH))
                    .with_group_variant(GroupBoxVariant::Outline)
                    .pages(vec![
                        self.general_page(locale, &weak),
                        self.appearance_page(locale, &weak),
                        self.translation_page(locale, &weak),
                        self.library_page(locale, &weak),
                        self.shortcuts_page(locale),
                        self.about_page(locale),
                    ]),
            )
            .into_any_element()
    }

    fn render_settings_header(
        &self,
        locale: Locale,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        h_flex()
            .h(px(48.))
            .pl_3()
            .items_center()
            .gap_2()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .child(
                Button::new("settings-back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .label(tr(locale, Text::SettingsBack))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.main_view = MainView::Document;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr(locale, Text::Settings)),
            )
            // 系统标题栏已隐藏：设置页没有文档顶栏，拖拽区与窗口控制按钮要在这里补上。
            .child(
                div()
                    .id("settings-drag")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .when(cfg!(target_os = "macos"), |this| {
                        this.on_double_click(|_, window, _| window.titlebar_double_click())
                    }),
            )
            .child(window_controls(window, locale, cx))
    }
}
