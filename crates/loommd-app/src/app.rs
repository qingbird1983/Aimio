//! 主窗口（Q-005 预览 + Q-006 编辑器 + Q-007 翻译与对照视图 + Q-008 主题与多语言）。
//!
//! 视觉走 gpui-kit 主题 token（standards/10 §2）；状态按 §4 覆盖正常态、空态（未打开文档）、
//! 错误态（读取失败）与"未配置 provider"（翻译入口禁用并引导）；加载是同步读文件，无加载态。
//! 启动与配置在 `boot.rs`，翻译控制在 `translate.rs`。

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_fps::fps_monitor;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, Theme as KitTheme,
    button::{Button, ButtonVariants as _},
    h_flex,
    highlighter::Language,
    input::{Editor, EditorState},
    resizable::{h_resizable, resizable_panel},
    status_bar::StatusBar,
    text::{TextView, TextViewState},
    v_flex,
};
use gpui_kit::gpui::{
    Anchor, AnyElement, Context, Entity, Focusable as _, FontWeight, InteractiveElement,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Task, Window, px, relative,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AppContext as _, gpui};
use loommd_config::{Config, Theme};
use loommd_i18n::{Locale, Text, fill, tr};
use loommd_translate::{
    CancelToken, TRANSLATE_LINK_PREFIX, TranslationCache, TranslationProvider, TranslationUnit,
    ViewMode,
};

use crate::boot::{ConfigFailure, Document, load, ui_locale, ui_theme_mode, window_title};
use crate::save::{Save, confirm_close};

/// 滚动帧耗预算（Q-002 定案：60FPS 一帧）。HUD 图表按此刻度分级，读数可直接对照预算。
const FRAME_BUDGET: Duration = Duration::from_micros(16_700);

/// 预览同步的防抖窗口：停止输入这么久之后才把整篇文档重新解析进预览。
///
/// 不防抖时每次按键都全量重解析——10 万字文档实测单帧 37ms、P95 91ms，超出 A4 的 33ms 预算。
pub(crate) const PREVIEW_SYNC_DELAY: Duration = Duration::from_millis(200);

/// 右侧栏显示什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RightPane {
    /// 原文预览。
    Preview,
    /// 译文视图（逐段对照 / 仅译文 / 仅原文）。
    View(ViewMode),
}

pub(crate) struct App {
    pub(crate) editor_state: Entity<EditorState>,
    pub(crate) preview_state: Entity<TextViewState>,
    pub(crate) view_state: Entity<TextViewState>,
    pub(crate) document: Document,
    pub(crate) document_path: Option<PathBuf>,
    /// 当前原文（编辑器内容）。
    pub(crate) source: String,
    /// 磁盘基线：上次读入或写出的内容，用来判定有没有未保存改动。
    pub(crate) saved_text: String,
    /// 编辑器内容与磁盘基线不一致。
    pub(crate) dirty: bool,
    /// 上一次设给窗口的标题，避免每帧重复设置。
    last_title: String,
    pub(crate) units: Vec<TranslationUnit>,
    /// `units` 是否与当前 `source` 同步——后台解析完成前为 `false`。
    pub(crate) units_ready: bool,
    /// 每次原文变化自增；后台解析结果回来时序号对不上就丢弃。
    pub(crate) units_generation: u64,
    pub(crate) cache: TranslationCache,
    pub(crate) cache_file: Option<PathBuf>,
    /// 配置与配置文件路径（主题 / 语言 / provider）。
    pub(crate) config: Config,
    pub(crate) config_file: Option<PathBuf>,
    config_error: Option<ConfigFailure>,
    /// 界面文案语言（由 `config.language` 派生）。
    pub(crate) locale: Locale,
    pub(crate) provider: Option<Arc<dyn TranslationProvider>>,
    pub(crate) cancel: CancelToken,
    pub(crate) running: bool,
    pub(crate) progress: Option<(usize, usize)>,
    pub(crate) failures: Vec<(String, String)>,
    pub(crate) message: Option<String>,
    pub(crate) pane: RightPane,
    show_fps: bool,
    /// 尚未同步进预览的最新编辑器内容。
    pub(crate) pending_text: Option<SharedString>,
    /// 待触发的防抖同步任务；被新输入顶掉时 drop 即取消。
    pub(crate) sync_task: Option<Task<()>>,
}

impl App {
    pub(crate) fn new(
        path: Option<PathBuf>,
        config: Config,
        config_file: Option<PathBuf>,
        config_error: Option<ConfigFailure>,
        provider: Option<Arc<dyn TranslationProvider>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let locale = ui_locale(config.language);
        let document = load(path.as_deref());
        let text = match &document {
            Document::Loaded { text, .. } => text.as_str(),
            Document::Failed { .. } | Document::None => "",
        };
        let source = text.to_owned();

        let editor_state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(Language::Markdown)
                .line_number(true)
                .placeholder(tr(locale, Text::EditorPlaceholder))
                .default_value(text)
        });
        let preview_state = cx.new(|cx| TextViewState::markdown(text, cx));
        let view_state = cx.new(|cx| TextViewState::markdown("", cx));

        let (units, cache, cache_file) = match &path {
            Some(document_path) => {
                let units = crate::translate::parse_units(&source);
                let cache_file = loommd_translate::cache_path(document_path);
                let cache = TranslationCache::load(&cache_file).unwrap_or_default();
                (units, cache, Some(cache_file))
            }
            None => (Vec::new(), TranslationCache::new(), None),
        };

        // 编辑器内容变化 → 防抖后同步预览与对照视图（见 PREVIEW_SYNC_DELAY）。
        cx.observe(&editor_state, |this: &mut Self, editor, cx| {
            let text = editor.read(cx).value();
            // 按内容比对而不是按事件计数：observe 也会因选区 / 焦点变化触发（P-004）。
            let dirty = this.save_target().is_some() && text != this.saved_text;
            if dirty != this.dirty {
                this.dirty = dirty;
                cx.notify();
            }
            this.pending_text = Some(text);
            this.sync_task = None;
            this.sync_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PREVIEW_SYNC_DELAY).await;
                this.update(cx, |this, cx| {
                    if let Some(text) = this.pending_text.take() {
                        this.apply_source(text.to_string(), cx);
                    }
                })
                .ok();
            }));
        })
        .detach();

        // 有未保存改动时拦下关闭，交给确认对话框决定去留。
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let Some(app) = weak.upgrade() else {
                return true;
            };
            if !app.read(cx).dirty {
                return true;
            }
            confirm_close(&app.downgrade(), window, cx);
            false
        });

        // 焦点给编辑器：打开即可输入，IME 不用先点一下。
        let focus_handle = editor_state.focus_handle(cx);
        window.defer(cx, move |window, cx| {
            focus_handle.focus(window, cx);
        });

        Self {
            editor_state,
            preview_state,
            view_state,
            document,
            document_path: path,
            source: source.clone(),
            saved_text: source,
            dirty: false,
            last_title: String::new(),
            units,
            units_ready: true,
            units_generation: 0,
            cache,
            cache_file,
            config,
            config_file,
            config_error,
            locale,
            provider,
            cancel: CancelToken::new(),
            running: false,
            progress: None,
            failures: Vec::new(),
            message: None,
            pane: RightPane::Preview,
            show_fps: false,
            pending_text: None,
            sync_task: None,
        }
    }

    pub(crate) fn document_name(&self) -> String {
        match &self.document {
            Document::Loaded { name, .. } | Document::Failed { name, .. } => name.clone(),
            Document::None => tr(self.locale, Text::NoDocumentName).to_owned(),
        }
    }

    /// 窗口标题：文档名 + 应用名；有未保存改动时加 `*` 前缀。
    fn window_title(&self) -> String {
        let title = window_title(&self.document, self.locale);
        if self.dirty {
            format!("*{title}")
        } else {
            title
        }
    }

    /// 明暗主题一键切换：立即生效并写回配置文件。
    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.config.theme = match self.config.theme {
            Theme::Light => Theme::Dark,
            Theme::Dark => Theme::Light,
        };
        KitTheme::change(ui_theme_mode(self.config.theme), None, cx);
        if let Some(path) = &self.config_file {
            if let Err(error) = self.config.save(path) {
                self.message = Some(fill(
                    tr(self.locale, Text::ConfigWriteFailed),
                    &[("error", &error.to_string())],
                ));
            }
        } else {
            self.message = Some(tr(self.locale, Text::ThemeNotSaved).to_owned());
        }
        cx.notify();
    }

    fn status_hint(&self) -> String {
        let locale = self.locale;
        let mut parts = vec![fill(
            tr(locale, Text::CharCount),
            &[("count", &self.source.chars().count().to_string())],
        )];
        match &self.document {
            Document::Loaded { .. } => parts.push(tr(locale, Text::LayoutHint).to_owned()),
            Document::Failed { .. } | Document::None => {}
        }
        if self.dirty {
            parts.push(tr(locale, Text::Unsaved).to_owned());
        }
        if !self.units_ready {
            parts.push(tr(locale, Text::Parsing).to_owned());
        }
        if let Some((done, total)) = self.progress {
            parts.push(fill(
                tr(locale, Text::TranslateProgress),
                &[("done", &done.to_string()), ("total", &total.to_string())],
            ));
        }
        if !self.failures.is_empty() {
            parts.push(fill(
                tr(locale, Text::TranslateFailures),
                &[
                    ("count", &self.failures.len().to_string()),
                    ("reason", &self.failures[0].1),
                ],
            ));
        }
        if let Some(message) = &self.message {
            parts.push(message.clone());
        }
        if let Some(failure) = &self.config_error {
            parts.push(match failure {
                ConfigFailure::DirUnavailable => tr(locale, Text::ConfigDirUnavailable).to_owned(),
                ConfigFailure::Read(error) => {
                    fill(tr(locale, Text::ConfigReadFailed), &[("error", error)])
                }
            });
        }
        if self.provider.is_none() {
            let where_to = match &self.config_file {
                Some(path) => fill(
                    tr(locale, Text::ProviderWhereConfigFile),
                    &[("path", &path.display().to_string())],
                ),
                None => tr(locale, Text::ProviderWhereEnv).to_owned(),
            };
            parts.push(fill(
                tr(locale, Text::ProviderUnconfigured),
                &[("where", &where_to)],
            ));
        }
        parts.join(" · ")
    }

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .child(
                gpui::div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("LoomMD"),
            )
            .child(
                gpui::div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.document_name()),
            )
            .child(gpui::div().flex_1())
            .child(self.render_pane_switch(cx))
            .child(self.render_translate_button(cx))
            .child(
                Button::new("save")
                    .outline()
                    .small()
                    .label(tr(self.locale, Text::Save))
                    .disabled(!self.dirty)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save(cx);
                    })),
            )
            .child(
                Button::new("export")
                    .outline()
                    .small()
                    .label(tr(self.locale, Text::ExportTranslation))
                    .disabled(
                        !matches!(self.document, Document::Loaded { .. }) || !self.units_ready,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.export(cx))),
            )
            .child(
                Button::new("toggle-theme")
                    .ghost()
                    .small()
                    .label(tr(
                        self.locale,
                        if self.config.theme == Theme::Dark {
                            Text::ThemeDark
                        } else {
                            Text::ThemeLight
                        },
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))),
            )
            .child(
                Button::new("toggle-fps")
                    .ghost()
                    .small()
                    .label(tr(
                        self.locale,
                        if self.show_fps {
                            Text::FpsOn
                        } else {
                            Text::FpsOff
                        },
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_fps = !this.show_fps;
                        cx.notify();
                    })),
            )
    }

    fn render_pane_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let options = [
            (Text::PanePreview, RightPane::Preview),
            (Text::PaneBoth, RightPane::View(ViewMode::Both)),
            (
                Text::PaneTranslationOnly,
                RightPane::View(ViewMode::TranslationOnly),
            ),
            (Text::PaneSourceOnly, RightPane::View(ViewMode::SourceOnly)),
        ];
        let locale = self.locale;
        h_flex().gap_1().children(options.map(|(text, pane)| {
            let selected = self.pane == pane;
            Button::new(format!("pane-{text:?}"))
                .small()
                .label(tr(locale, text))
                .ghost()
                .when(selected, |button| button.outline())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.pane = pane;
                    this.sync_visible_pane(cx);
                }))
        }))
    }

    fn render_translate_button(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.running {
            return Button::new("cancel-translate")
                .danger()
                .small()
                .label(tr(self.locale, Text::CancelTranslate))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cancel.cancel();
                    this.message = Some(tr(this.locale, Text::Cancelling).to_owned());
                    cx.notify();
                }))
                .into_any_element();
        }
        Button::new("translate-all")
            .primary()
            .small()
            .label(tr(self.locale, Text::TranslateAll))
            .disabled(
                self.provider.is_none()
                    || !matches!(self.document, Document::Loaded { .. })
                    || !self.units_ready,
            )
            .on_click(cx.listener(|this, _, _, cx| this.start_translation(None, cx)))
            .into_any_element()
    }

    fn render_editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        gpui::div()
            .id("loommd-editor")
            .size_full()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .child(
                Editor::new(&self.editor_state)
                    .h(relative(1.))
                    .p_0()
                    .border_0(),
            )
    }

    fn render_right_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.pane {
            RightPane::Preview => TextView::new(&self.preview_state)
                .scrollable(true)
                .selectable(true)
                .px_5()
                .h(relative(1.))
                .into_any_element(),
            RightPane::View(_) => {
                let weak = cx.weak_entity();
                TextView::new(&self.view_state)
                    .scrollable(true)
                    .selectable(true)
                    .px_5()
                    .h(relative(1.))
                    .on_link_click(move |url, _event, _window, cx| {
                        // 「翻译此段」入口：只拦截本应用自己的链接，其余交给系统处理。
                        if let Some(key) = url.strip_prefix(TRANSLATE_LINK_PREFIX) {
                            let key = key.to_owned();
                            weak.update(cx, |this, cx| this.start_translation(Some(key), cx))
                                .ok();
                        }
                    })
                    .into_any_element()
            }
        }
    }

    fn render_body(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.document {
            Document::Loaded { .. } => gpui::div()
                .flex_1()
                .min_h_0()
                // overflow 包在外层普通 div 上：ResizablePanel 上加会裁掉拖拽手柄（P-001 坑 3）。
                .overflow_hidden()
                .child(
                    h_resizable("loommd-main")
                        .child(
                            resizable_panel()
                                .size(px(620.))
                                .size_range(px(320.)..px(1000.))
                                .child(self.render_editor(cx)),
                        )
                        .child(resizable_panel().child(self.render_right_pane(cx))),
                )
                .into_any_element(),
            Document::Failed { name, error } => {
                let hint = tr(self.locale, Text::ErrorHintEncoding);
                let detail = [name.clone(), error.clone(), String::new(), hint.to_owned()];
                let lines: Vec<&str> = detail.iter().map(String::as_str).collect();
                self.notice(tr(self.locale, Text::ErrorTitle), &lines, cx)
            }
            Document::None => self.notice(
                tr(self.locale, Text::EmptyTitle),
                &[
                    tr(self.locale, Text::EmptyHintOpen),
                    tr(self.locale, Text::EmptyHintSamples),
                ],
                cx,
            ),
        }
    }

    fn notice(&self, title: &str, lines: &[&str], cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .child(
                gpui::div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title.to_owned()),
            )
            .children(lines.iter().map(|line| {
                gpui::div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child((*line).to_owned())
            }))
            .into_any_element()
    }
}

impl Render for App {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = self.window_title();
        if title != self.last_title {
            window.set_window_title(&title);
            self.last_title = title;
        }

        gpui::div()
            .relative()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &Save, _, cx| {
                this.save(cx);
            }))
            .child(
                v_flex()
                    .size_full()
                    .child(self.render_title_bar(cx))
                    .child(self.render_body(cx))
                    .child(StatusBar::new().left(h_flex().gap_2().child(self.status_hint()))),
            )
            // HUD 锚在右下：默认的右上会盖住顶栏的开关按钮。
            .when(self.show_fps, |this| {
                this.child(
                    fps_monitor(window, cx)
                        .anchor(Anchor::BottomRight)
                        .frame_budget(FRAME_BUDGET),
                )
            })
    }
}
