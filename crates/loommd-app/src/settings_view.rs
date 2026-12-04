//! 设置页：入口、自绘导航、字段镜像与写回（六个分区的内容在 `settings_pages.rs`）。
//!
//! 弃用 gpui-kit `Settings`：字段 `value` 闭包在渲染期间被调用，读 `App` 实体会双重租借
//! panic（P-010 坑 2）。每个字段的值另存一份镜像 [`SettingsMirror`]，写回时才经
//! `WeakEntity<App>::update` 落配置并重建 provider。
//!
//! 设置页整页替换主区（文档侧栏与顶栏都不画），左上返回；导航沿用文档侧栏宽度。

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::AppContext as _;
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::actions;
use gpui_kit::assets::IconName;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, Theme as KitTheme,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, InputState},
    slider::SliderState,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, Window, WindowControlArea, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::{Config, DefaultLayout, DefaultTranslation, Language, Startup, Theme};
use loommd_i18n::{Locale, Text, fill, tr};
use loommd_translate::{OpenAiCompatible, TranslationProvider};

use crate::app::{App, MainView};
use crate::boot::{ui_locale, ui_theme_mode};
use crate::settings_widgets::{CONTENT_WIDTH, ink, ink2, muted, subtle};
use crate::sidebar::SIDEBAR_WIDTH;
use crate::title_bar::window_controls;

actions!([OpenSettings]);

/// 下拉 / segmented 选项写回哪一类配置。集中在这里避免把闭包类型透传到控件里。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChoiceKey {
    Language,
    Startup,
    Theme,
    DefaultLayout,
    DefaultTranslation,
}

/// 设置页当前分区。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsPageId {
    General,
    Appearance,
    Translation,
    Library,
    Shortcuts,
    About,
}

/// 需要实时写回的文本输入框。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InputKey {
    Search,
    BaseUrl,
    Model,
}

/// provider 的文本字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProviderField {
    BaseUrl,
    Model,
    ApiKey,
}

pub(crate) use crate::settings_values::*;

/// 字段值的镜像：渲染期间可读，且不碰 `App` 实体。
#[derive(Clone)]
pub(crate) struct SettingsMirror {
    pub(crate) theme: Rc<Cell<Theme>>,
    pub(crate) language: Rc<Cell<Language>>,
    pub(crate) startup: Rc<Cell<Startup>>,
    pub(crate) default_layout: Rc<Cell<DefaultLayout>>,
    pub(crate) default_translation: Rc<Cell<DefaultTranslation>>,
    pub(crate) show_fps: Rc<Cell<bool>>,
    pub(crate) rail_glass: Rc<Cell<bool>>,
    pub(crate) rail_opacity: Rc<Cell<u8>>,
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
            rail_glass: Rc::new(Cell::new(config.rail_glass)),
            rail_opacity: Rc::new(Cell::new(config.rail_opacity)),
            disable_reasoning: Rc::new(Cell::new(provider.disable_reasoning.unwrap_or(false))),
            base_url: Rc::new(RefCell::new(text_of(&provider.base_url))),
            model: Rc::new(RefCell::new(text_of(&provider.model))),
            api_key: Rc::new(RefCell::new(text_of(&provider.api_key))),
            workspaces: Rc::new(RefCell::new(config.workspaces.clone())),
        }
    }
}

impl App {
    /// 新建需要实时写回的输入框：API key 遮罩版单独走 `new_api_key_input`。
    pub(crate) fn new_setting_input(
        key: InputKey,
        value: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(text_of(&value)));
        cx.subscribe(&input, move |this, input, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Change) {
                return;
            }
            let value = input.read(cx).value().to_string();
            match key {
                InputKey::Search => *this.settings_query.borrow_mut() = value,
                InputKey::BaseUrl => this.set_provider_text(ProviderField::BaseUrl, value, cx),
                InputKey::Model => this.set_provider_text(ProviderField::Model, value, cx),
            }
            cx.notify();
        })
        .detach();
        input
    }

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

    /// 不透明度滑块：40~100 整步，初值取配置。
    pub(crate) fn new_opacity_slider(value: u8, cx: &mut Context<Self>) -> Entity<SliderState> {
        cx.new(|_| {
            SliderState::new()
                .min(40.)
                .max(100.)
                .step(1.)
                .default_value(f32::from(value))
        })
    }

    pub(crate) fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.seg_theme_from = theme_index(self.config.theme);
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
        self.seg_layout_from = layout_index(self.config.default_layout);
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
        self.seg_translation_from = translation_index(self.config.default_translation);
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

    /// 侧栏毛玻璃开关：写回配置后侧栏下一次渲染即按新 alpha 绘制。
    pub(crate) fn set_rail_glass(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.rail_glass = on;
        self.mirror.rail_glass.set(on);
        self.save_config(cx);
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

    /// 按当前配置重建 provider；失败时保留旧 provider 并在顶栏给原因。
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
        let content = match self.settings_page {
            SettingsPageId::General => self.general_page(locale, &weak, cx),
            SettingsPageId::Appearance => self.appearance_page(locale, &weak, cx),
            SettingsPageId::Translation => self.translation_page(locale, cx),
            SettingsPageId::Library => self.library_page(locale, &weak, cx),
            SettingsPageId::Shortcuts => self.shortcuts_page(locale, window, cx),
            SettingsPageId::About => self.about_page(locale, cx),
        };
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.render_settings_header(locale, window, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.render_settings_nav(locale, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scrollbar()
                            .child(
                                v_flex().w_full().items_center().child(
                                    div()
                                        .w(px(CONTENT_WIDTH))
                                        .pt(px(40.))
                                        .pb(px(60.))
                                        .child(content),
                                ),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// 左侧分区导航：含「设置」标题与六个分区图标，选中用圆角高亮块。
    fn render_settings_nav(&self, locale: Locale, cx: &mut Context<Self>) -> AnyElement {
        let pages = [
            (
                SettingsPageId::General,
                Text::SettingsGeneral,
                IconName::Settings,
            ),
            (
                SettingsPageId::Appearance,
                Text::SettingsAppearance,
                IconName::Palette,
            ),
            (
                SettingsPageId::Translation,
                Text::SettingsTranslation,
                IconName::Globe,
            ),
            (
                SettingsPageId::Library,
                Text::SettingsLibrary,
                IconName::BookOpen,
            ),
            (
                SettingsPageId::Shortcuts,
                Text::SettingsShortcuts,
                IconName::SquareTerminal,
            ),
            (SettingsPageId::About, Text::SettingsAbout, IconName::Info),
        ];
        let active_bg = cx.theme().muted.alpha(0.72);
        let hover_bg = cx.theme().muted.alpha(0.4);
        let text_color = ink2(cx);
        v_flex()
            .w(px(SIDEBAR_WIDTH))
            .min_w(px(SIDEBAR_WIDTH))
            .h_full()
            .bg(cx.theme().sidebar)
            .border_r_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .h(px(72.))
                    .px(px(20.))
                    .flex()
                    .items_center()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink(cx))
                    .child(tr(locale, Text::Settings)),
            )
            .children(pages.into_iter().map(|(id, label, icon_name)| {
                let selected = self.settings_page == id;
                let icon_color = if selected { ink(cx) } else { muted(cx) };
                h_flex()
                    .id(format!("settings-nav-{id:?}"))
                    .h(px(30.))
                    .mx(px(14.))
                    .px(px(10.))
                    .rounded(px(9.))
                    .items_center()
                    .gap(px(10.))
                    .when(selected, |this| this.bg(active_bg))
                    .hover(move |this| this.bg(hover_bg))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_page = id;
                        cx.notify();
                    }))
                    .child(
                        gpui_kit::component::Icon::new(icon_name)
                            .size(px(18.))
                            .text_color(icon_color),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(if selected {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if selected { ink(cx) } else { text_color })
                            .child(tr(locale, label)),
                    )
            }))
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
                    .text_color(subtle(cx))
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
