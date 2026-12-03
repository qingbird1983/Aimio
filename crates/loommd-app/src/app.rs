//! 主窗口（Q-005 预览 + Q-006 编辑器）：打开文档 → 左栏源码编辑、右栏预览。
//!
//! 视觉走 gpui-kit 主题 token（standards/10 §2）；状态按 §4 覆盖正常态、空态（未打开文档）
//! 与错误态（读取失败）；加载是同步读文件，无加载态。

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_fps::fps_monitor;
use gpui_kit::assets::Assets;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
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

/// 主窗口初始尺寸。
const WINDOW_WIDTH: f32 = 1400.;
const WINDOW_HEIGHT: f32 = 900.;

/// 滚动帧耗预算（Q-002 定案：60FPS 一帧）。HUD 图表按此刻度分级，读数可直接对照预算。
const FRAME_BUDGET: Duration = Duration::from_micros(16_700);

/// 预览同步的防抖窗口：停止输入这么久之后才把整篇文档重新解析进预览。
///
/// 不防抖时每次按键都全量重解析——10 万字文档实测单帧 37ms、P95 91ms，超出 A4 的 33ms 预算。
const PREVIEW_SYNC_DELAY: Duration = Duration::from_millis(200);

/// 载入的文档。
enum Document {
    Loaded { name: String, text: String },
    Failed { name: String, error: String },
    None,
}

/// 启动主窗口；命令行第一个参数作为要打开的文档路径。
pub fn run() {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        cx.activate(true);

        let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| App::new(path.clone(), window, cx))
        })
        .expect("loommd: failed to open window");
    });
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

struct App {
    editor_state: Entity<EditorState>,
    text_view: Entity<TextViewState>,
    document: Document,
    chars: usize,
    show_fps: bool,
    /// 尚未同步进预览的最新编辑器内容。
    pending_text: Option<SharedString>,
    /// 待触发的防抖同步任务；被新输入顶掉时 drop 即取消。
    sync_task: Option<Task<()>>,
}

impl App {
    fn new(path: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let document = load(path.as_deref());
        let text = match &document {
            Document::Loaded { text, .. } => text.as_str(),
            Document::Failed { .. } | Document::None => "",
        };
        let chars = text.chars().count();

        let editor_state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(Language::Markdown)
                .line_number(true)
                .placeholder("在此输入 Markdown…")
                .default_value(text)
        });
        let text_view = cx.new(|cx| TextViewState::markdown(text, cx));

        // 编辑器内容变化 → 防抖后同步预览：打字期间不重解析整篇文档（见 PREVIEW_SYNC_DELAY）。
        cx.observe(&editor_state, |this: &mut Self, editor, cx| {
            this.pending_text = Some(editor.read(cx).value());
            this.sync_task = None;
            this.sync_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PREVIEW_SYNC_DELAY).await;
                this.update(cx, |this, cx| {
                    if let Some(text) = this.pending_text.take() {
                        this.chars = text.chars().count();
                        this.text_view
                            .update(cx, |state, cx| state.set_text(&text, cx));
                        cx.notify();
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

        Self {
            editor_state,
            text_view,
            document,
            chars,
            show_fps: false,
            pending_text: None,
            sync_task: None,
        }
    }

    fn document_name(&self) -> &str {
        match &self.document {
            Document::Loaded { name, .. } | Document::Failed { name, .. } => name,
            Document::None => "未打开文档",
        }
    }

    fn status_hint(&self) -> &'static str {
        match &self.document {
            Document::Loaded { .. } => "左栏编辑 · 右栏预览 · 拖动中缝调整宽度",
            Document::Failed { .. } | Document::None => "",
        }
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
                        .child(
                            resizable_panel().child(
                                TextView::new(&self.text_view)
                                    .scrollable(true)
                                    .selectable(true)
                                    .px_5()
                                    .h(relative(1.)),
                            ),
                        ),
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
                    .child(
                        StatusBar::new().left(
                            h_flex()
                                .gap_2()
                                .child(format!("{} 字符", self.chars))
                                .child(self.status_hint()),
                        ),
                    ),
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
