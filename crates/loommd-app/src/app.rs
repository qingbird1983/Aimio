//! 主窗口（Q-005 预览 + Q-006 编辑器 + Q-007 翻译与对照视图）。
//!
//! 视觉走 gpui-kit 主题 token（standards/10 §2）；状态按 §4 覆盖正常态、空态（未打开文档）、
//! 错误态（读取失败）与"未配置 provider"（翻译入口禁用并引导）；加载是同步读文件，无加载态。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_fps::fps_monitor;
use gpui_kit::assets::Assets;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, Theme as KitTheme, ThemeMode,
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
    Anchor, AnyElement, Bounds, Context, Entity, Focusable as _, FontWeight, InteractiveElement,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Task, Window, WindowBounds,
    WindowOptions, px, relative, size,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AppContext as _, gpui};
use loommd_config::{Config, ProviderConfig, Theme};
use loommd_translate::{
    CancelToken, EchoProvider, OpenAiCompatible, TRANSLATE_LINK_PREFIX, TranslationCache,
    TranslationProvider, TranslationUnit, ViewMode,
};

/// 主窗口初始尺寸。
const WINDOW_WIDTH: f32 = 1400.;
const WINDOW_HEIGHT: f32 = 900.;

/// 滚动帧耗预算（Q-002 定案：60FPS 一帧）。HUD 图表按此刻度分级，读数可直接对照预算。
const FRAME_BUDGET: Duration = Duration::from_micros(16_700);

/// 预览同步的防抖窗口：停止输入这么久之后才把整篇文档重新解析进预览。
///
/// 不防抖时每次按键都全量重解析——10 万字文档实测单帧 37ms、P95 91ms，超出 A4 的 33ms 预算。
pub(crate) const PREVIEW_SYNC_DELAY: Duration = Duration::from_millis(200);

/// 命令行参数。
struct Args {
    path: Option<PathBuf>,
    /// 用假 provider 演示翻译闭环（无 API key 时端到端验证用）。
    mock_translator: bool,
}

fn parse_args() -> Args {
    let mut path = None;
    let mut mock_translator = false;
    for arg in std::env::args_os().skip(1) {
        if arg == "--mock-translator" {
            mock_translator = true;
        } else if path.is_none() {
            path = Some(PathBuf::from(arg));
        }
    }
    Args {
        path,
        mock_translator,
    }
}

/// 右侧栏显示什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RightPane {
    /// 原文预览。
    Preview,
    /// 译文视图（逐段对照 / 仅译文 / 仅原文）。
    View(ViewMode),
}

/// 载入的文档。
enum Document {
    Loaded { name: String, text: String },
    Failed { name: String, error: String },
    None,
}

/// 启动主窗口；命令行第一个非开关参数作为要打开的文档路径。
pub fn run() {
    let args = parse_args();
    let (config, config_file, config_error) = load_config();
    let provider = build_provider(args.mock_translator, &config.provider);
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        // gpui-kit 默认亮色；按配置切到暗色（全局切换会自动刷新所有窗口）。
        KitTheme::change(ui_theme_mode(config.theme), None, cx);
        cx.activate(true);

        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        let path = args.path.clone();
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                App::new(
                    path.clone(),
                    config.clone(),
                    config_file.clone(),
                    config_error.clone(),
                    provider.clone(),
                    window,
                    cx,
                )
            })
        })
        .expect("loommd: failed to open window");
    });
}

/// 配置里的主题 → gpui-kit 的主题模式。
fn ui_theme_mode(theme: Theme) -> ThemeMode {
    match theme {
        Theme::Light => ThemeMode::Light,
        Theme::Dark => ThemeMode::Dark,
    }
}

/// 读取配置：配置目录不可用或文件损坏时退回默认值，并把原因交给界面提示。
fn load_config() -> (Config, Option<PathBuf>, Option<String>) {
    let Some(path) = loommd_config::default_path() else {
        return (
            Config::default(),
            None,
            Some("配置目录不可用（缺少 APPDATA / HOME 环境变量），已用内置默认值".to_owned()),
        );
    };
    match Config::load(&path) {
        Ok(config) => (config, Some(path), None),
        Err(error) => (
            Config::default(),
            Some(path),
            Some(format!("配置读取失败（已用内置默认值）：{error}")),
        ),
    }
}

fn build_provider(mock: bool, provider: &ProviderConfig) -> Option<Arc<dyn TranslationProvider>> {
    if mock {
        return Some(Arc::new(EchoProvider::with_delay(Duration::from_millis(
            120,
        ))));
    }
    OpenAiCompatible::from_sources(
        provider.base_url.as_deref(),
        provider.api_key.as_deref(),
        provider.model.as_deref(),
    )
    .ok()
    .map(|provider| Arc::new(provider) as Arc<dyn TranslationProvider>)
}

fn load(path: Option<&Path>) -> Document {
    let Some(path) = path else {
        return Document::None;
    };
    let name = path.display().to_string();
    match std::fs::read_to_string(path) {
        Ok(text) => Document::Loaded { name, text },
        Err(error) => Document::Failed {
            name,
            error: error.to_string(),
        },
    }
}

fn window_title(document: &Document) -> String {
    match document {
        Document::Loaded { name, .. } => format!("{name} — LoomMD"),
        Document::Failed { name, .. } => format!("{name} — LoomMD（读取失败）"),
        Document::None => "LoomMD".to_owned(),
    }
}

pub(crate) struct App {
    pub(crate) editor_state: Entity<EditorState>,
    pub(crate) preview_state: Entity<TextViewState>,
    pub(crate) view_state: Entity<TextViewState>,
    document: Document,
    pub(crate) document_path: Option<PathBuf>,
    /// 当前原文（编辑器内容）。
    pub(crate) source: String,
    pub(crate) units: Vec<TranslationUnit>,
    pub(crate) cache: TranslationCache,
    pub(crate) cache_file: Option<PathBuf>,
    /// 配置与配置文件路径（主题 / 语言 / provider）。
    pub(crate) config: Config,
    pub(crate) config_file: Option<PathBuf>,
    config_error: Option<String>,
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
    fn new(
        path: Option<PathBuf>,
        config: Config,
        config_file: Option<PathBuf>,
        config_error: Option<String>,
        provider: Option<Arc<dyn TranslationProvider>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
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
                .placeholder("在此输入 Markdown…")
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
            this.pending_text = Some(editor.read(cx).value());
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

        // 焦点给编辑器：打开即可输入，IME 不用先点一下。
        let focus_handle = editor_state.focus_handle(cx);
        window.defer(cx, move |window, cx| {
            focus_handle.focus(window, cx);
        });
        window.set_window_title(&window_title(&document));

        let mut app = Self {
            editor_state,
            preview_state,
            view_state,
            document,
            document_path: path,
            source,
            units,
            cache,
            cache_file,
            config,
            config_file,
            config_error,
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
        };
        app.refresh_view(cx);
        app
    }

    fn document_name(&self) -> &str {
        match &self.document {
            Document::Loaded { name, .. } | Document::Failed { name, .. } => name,
            Document::None => "未打开文档",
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
                self.message = Some(format!("配置写入失败：{error}"));
            }
        } else {
            self.message = Some("配置目录不可用，主题切换未保存".to_owned());
        }
        cx.notify();
    }

    fn status_hint(&self) -> String {
        let mut parts = vec![format!("{} 字符", self.source.chars().count())];
        match &self.document {
            Document::Loaded { .. } => parts.push("左栏编辑 · 右栏预览 / 译文".to_owned()),
            Document::Failed { .. } | Document::None => {}
        }
        if let Some((done, total)) = self.progress {
            parts.push(format!("翻译 {done}/{total}"));
        }
        if !self.failures.is_empty() {
            parts.push(format!(
                "{} 段失败：{}",
                self.failures.len(),
                self.failures[0].1
            ));
        }
        if let Some(message) = &self.message {
            parts.push(message.clone());
        }
        if let Some(error) = &self.config_error {
            parts.push(error.clone());
        }
        if self.provider.is_none() {
            let where_to = match &self.config_file {
                Some(path) => format!(
                    "在 {} 填入 provider 的 base_url / model / api_key",
                    path.display()
                ),
                None => "设置 LOOMMD_API_KEY / LOOMMD_BASE_URL / LOOMMD_MODEL".to_owned(),
            };
            parts.push(format!(
                "未配置 provider：{where_to}，或用 --mock-translator 演示"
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
                    .child(self.document_name().to_owned()),
            )
            .child(gpui::div().flex_1())
            .child(self.render_pane_switch(cx))
            .child(self.render_translate_button(cx))
            .child(
                Button::new("export")
                    .outline()
                    .small()
                    .label("导出译文")
                    .disabled(!matches!(self.document, Document::Loaded { .. }))
                    .on_click(cx.listener(|this, _, _, cx| this.export(cx))),
            )
            .child(
                Button::new("toggle-theme")
                    .ghost()
                    .small()
                    .label(if self.config.theme == Theme::Dark {
                        "主题：暗"
                    } else {
                        "主题：亮"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_theme(cx))),
            )
            .child(
                Button::new("toggle-fps")
                    .ghost()
                    .small()
                    .label(if self.show_fps {
                        "性能 HUD：开"
                    } else {
                        "性能 HUD：关"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_fps = !this.show_fps;
                        cx.notify();
                    })),
            )
    }

    fn render_pane_switch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let options = [
            ("预览", RightPane::Preview),
            ("逐段对照", RightPane::View(ViewMode::Both)),
            ("仅译文", RightPane::View(ViewMode::TranslationOnly)),
            ("仅原文", RightPane::View(ViewMode::SourceOnly)),
        ];
        h_flex().gap_1().children(options.map(|(label, pane)| {
            let selected = self.pane == pane;
            Button::new(format!("pane-{label}"))
                .small()
                .label(label)
                .ghost()
                .when(selected, |button| button.outline())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.pane = pane;
                    this.refresh_view(cx);
                }))
        }))
    }

    fn render_translate_button(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.running {
            return Button::new("cancel-translate")
                .danger()
                .small()
                .label("中断翻译")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cancel.cancel();
                    this.message = Some("正在中断…".to_owned());
                    cx.notify();
                }))
                .into_any_element();
        }
        Button::new("translate-all")
            .primary()
            .small()
            .label("翻译全文")
            .disabled(self.provider.is_none() || !matches!(self.document, Document::Loaded { .. }))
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
                let detail = [
                    name.clone(),
                    error.clone(),
                    String::new(),
                    "请确认路径存在，且文件是 UTF-8 编码的文本。".to_owned(),
                ];
                let lines: Vec<&str> = detail.iter().map(String::as_str).collect();
                self.notice("无法读取文档", &lines, cx)
            }
            Document::None => self.notice(
                "尚未打开文档",
                &[
                    "用 `loommd <文档.md>` 打开一个 Markdown 文件。",
                    "没有现成文档时，先运行 `cargo xtask samples` 生成样例。",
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
        gpui::div()
            .relative()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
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
