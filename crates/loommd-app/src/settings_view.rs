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
use std::time::Duration;

use gpui_kit::AppContext as _;
use gpui_kit::actions;
use gpui_kit::assets::IconName;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Theme as KitTheme, h_flex,
    input::{InputEvent, InputState},
    slider::SliderState,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, WindowControlArea, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::{
    BodyWidth, Config, DefaultLayout, DefaultTranslation, Language, Startup, Theme,
};
use loommd_i18n::{Locale, Text, fill, tr};
use loommd_translate::{OpenAiCompatible, TranslationProvider};

use crate::app::{App, MainView};
use crate::boot::{ui_locale, ui_theme_mode};
use crate::rail::{
    RAIL_PAD, RAIL_TOP_HEIGHT, RailMotion, SIDEBAR_WIDTH, rail_colors, rail_panel, rail_spacer,
};
use crate::settings_widgets::{CONTENT_PAD_BOTTOM, CONTENT_PAD_TOP, CONTENT_PAD_X, CONTENT_WIDTH};
use crate::sidebar::{hover_fills, icon_button, ink2};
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
    BodyWidth,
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
    pub(crate) body_width: Rc<Cell<BodyWidth>>,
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
            body_width: Rc::new(Cell::new(config.body_width)),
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

    /// 正文宽度档位：只作用于单栏视图，立即生效并写回配置。
    pub(crate) fn set_body_width(&mut self, width: BodyWidth, cx: &mut Context<Self>) {
        self.seg_body_width_from = body_width_index(self.config.body_width);
        self.config.body_width = width;
        self.mirror.body_width.set(width);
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

    /// provider 的文本字段变了：更新内存并重建 provider；落盘走防抖
    /// （`Change` 逐键触发，每敲一个字符同步写一次配置文件没有意义）。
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
        self.schedule_settings_save(cx);
    }

    pub(crate) fn set_disable_reasoning(&mut self, on: bool, cx: &mut Context<Self>) {
        self.config.provider.disable_reasoning = Some(on);
        self.mirror.disable_reasoning.set(on);
        self.apply_provider(cx);
        self.schedule_settings_save(cx);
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

    /// 按当前配置重建 provider；失败时保留旧 provider 并在顶栏给原因。
    fn apply_provider(&mut self, cx: &mut Context<Self>) {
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
                // 环境变量优先于配置文件（Q-008 决策）：有覆盖项时「已保存」会误导——
                // 用户以为改好了模型，运行时仍是环境变量的值。
                self.message = Some(match loommd_translate::env_overrides() {
                    Some(names) => fill(
                        tr(self.locale, Text::SettingsProviderEnvOverride),
                        &[("names", &names)],
                    ),
                    None => tr(self.locale, Text::SettingsProviderSaved).to_owned(),
                });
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
        let main_bg = cx.theme().background;
        let glass = self.config.rail_glass;
        // 左栏与主页同一套可见性判定：窄窗口自动收起、拉宽自动展开（不改写 sidebar_open）。
        let nav_open = self.sidebar_visible(window);
        div()
            .relative()
            .size_full()
            .min_h_0()
            // 窗口透明时根不能铺不透明底，否则会盖住合成器给出的模糊；左栏半透明、
            // 主区不透明，正好只让左栏透出窗外（与主页侧栏同构）。
            .when(!glass, move |this| this.bg(main_bg))
            // 正文让位只算一次宽度；左栏面板自己滑动（与主页同一份实现）。
            .child(
                h_flex()
                    .size_full()
                    .min_h_0()
                    // 设置页内容不是 `TextView`，让位一律跟弹簧（Q-020：同步、无空档）。
                    .child(rail_spacer(
                        "rail-spacer-settings",
                        nav_open,
                        RailMotion::Synced,
                        SIDEBAR_WIDTH,
                    ))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .bg(main_bg)
                            .child(self.render_settings_header(nav_open, locale, window, cx))
                            .child(
                                div().flex_1().min_h_0().overflow_y_scrollbar().child(
                                    v_flex().w_full().items_center().child(
                                        div()
                                            // 内容列由骨架统一定宽：页面自身一律 w_full，不再自带宽度。
                                            .w_full()
                                            .max_w(px(CONTENT_WIDTH))
                                            .min_w_0()
                                            .px(px(CONTENT_PAD_X))
                                            .pt(px(CONTENT_PAD_TOP))
                                            .pb(px(CONTENT_PAD_BOTTOM))
                                            .child(content),
                                    ),
                                ),
                            ),
                    ),
            )
            .child(self.render_settings_nav(nav_open, locale, cx))
            .into_any_element()
    }

    /// 左栏与文档侧栏同构：280 宽、`rail_base().alpha(rail_alpha)` 底色、48 顶区；
    /// 导航行直接调 `App::render_row`——30 行容器 + 28 高亮块，相邻高亮恒为 2px。
    fn render_settings_nav(
        &self,
        open: bool,
        locale: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        let alpha = self.config.rail_alpha();
        let (rail_bg, rail_border) = rail_colors(cx, alpha);
        let (hover, _) = hover_fills(cx);
        let title_color = ink2(cx);
        // 逐行借 `cx` 生成（map 惰性迭代会同时多次可变借用，编译不过）。
        let mut rows = Vec::with_capacity(pages.len());
        for (id, label, icon_name) in pages {
            rows.push(self.render_row(
                &format!("settings-nav-{id:?}"),
                icon_name.into(),
                tr(locale, label).into(),
                0,
                self.settings_page == id,
                false,
                cx,
                move |this, _, cx| {
                    this.settings_page = id;
                    cx.notify();
                },
            ));
        }
        rail_panel(
            "settings-rail",
            open,
            RailMotion::Synced,
            SIDEBAR_WIDTH,
            rail_bg,
            rail_border,
            v_flex()
                .w(px(SIDEBAR_WIDTH))
                .min_w(px(SIDEBAR_WIDTH))
                .h_full()
                .relative()
                .child(
                    h_flex()
                        .h(px(RAIL_TOP_HEIGHT))
                        .px(px(RAIL_PAD))
                        .items_center()
                        .justify_end()
                        .gap(px(3.))
                        .child(icon_button(
                            "settings-back-nav",
                            IconName::ArrowLeft,
                            hover,
                            tr(locale, Text::SettingsBack),
                            cx,
                            |this, _, cx| {
                                this.main_view = MainView::Document;
                                cx.notify();
                            },
                        ))
                        .child(icon_button(
                            "settings-toggle-rail",
                            IconName::PanelLeft,
                            hover,
                            tr(locale, Text::ToggleSidebar),
                            cx,
                            |this, _, cx| {
                                this.sidebar_open = false;
                                cx.notify();
                            },
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .px(px(RAIL_PAD))
                        .child(
                            v_flex()
                                .child(
                                    div()
                                        .px(px(4.))
                                        .pb(px(6.))
                                        .text_size(crate::typography::section())
                                        .font_weight(crate::typography::HEADING_WEIGHT)
                                        .text_color(title_color)
                                        .child(tr(locale, Text::Settings)),
                                )
                                .children(rows),
                        ),
                )
                .into_any_element(),
        )
    }

    /// 主区顶栏：只放拖拽区与窗口控制；返回入口在左栏顶部，与主页侧栏一致。
    fn render_settings_header(
        &self,
        nav_visible: bool,
        locale: Locale,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (hover, _) = hover_fills(cx);
        h_flex()
            .h(px(RAIL_TOP_HEIGHT))
            // 与文档页顶栏收起态同一个缩进常量：两页的展开图标同 x。
            .pl(px(crate::rail::RAIL_HEADER_PAD))
            .items_center()
            .gap_2()
            // 左栏不可见（手动收起或窗口太窄）时留出展开入口，始终留在设置页。
            .when(!nav_visible, |this| {
                this.child(icon_button(
                    "settings-show-rail",
                    IconName::PanelLeftOpen,
                    hover,
                    tr(locale, Text::ToggleSidebar),
                    cx,
                    |this, _, cx| {
                        this.sidebar_open = true;
                        cx.notify();
                    },
                ))
            })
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
