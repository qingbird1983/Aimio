//! Q-002 · gpui-kit Windows 风险验证原型（四项必测集成在同一窗口）。
//!
//! 运行：`cargo run -p aimio-app --example q002-probe`（release 观测滚动更准：加 `--release`）。
//!
//! | 测项 | 在哪里 | 判定方式（所有者目测/读数） |
//! |---|---|---|
//! | ① IME 候选窗 | 左 Editor 栏 | 切中文输入法输入拼音，候选窗应贴随光标且不闪烁错位 |
//! | ② 中文标题粗体 | 右 TextView 栏 | `# 中文标题` 与 `**中文粗体**` 应呈现真实粗体（字形加粗非变色） |
//! | ③ 10 万字滚动 | 右 TextView 栏 | 载入 10 万字样例后连续滚动，右下 HUD 帧率/帧耗时/内存记入看板 |
//! | ④ 三栏嵌套分割 | 整窗 | 外层三栏（侧栏/编辑器/预览）+ 侧栏内上下嵌套，拖动手感正常、内容不漏绘 |
//!
//! 结论回填：roadmap 看板 Q-002 备注、standards/02（HTTP 选型）、standards/10（token/按钮变体）。
use gpui_fps::fps_monitor;
use gpui_kit::assets::Assets;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    highlighter::Language,
    input::{Editor, EditorState},
    resizable::{h_resizable, resizable_panel, v_resizable},
    status_bar::StatusBar,
    text::{TextView, TextViewState},
    v_flex,
};
use gpui_kit::gpui::{
    Bounds, Context, Entity, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, WindowBounds, WindowOptions, px,
    relative, size,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AppContext as _, gpui};

/// 小样例：四项测点的观察指引 + 覆盖 GFM 常用块的中文排版样本。
const SMALL_SAMPLE: &str = include_str!("q002-sample.md");

/// 10 万字样例的字符数下限。
const LONG_SAMPLE_CHARS: usize = 100_000;

/// 长文档的重复单元：中文段落 + 粗体 + 行内代码 + 中英混排 + 列表 + 表格 + 代码块，
/// 一单元 ≈ 200 字符，重复到超过 [`LONG_SAMPLE_CHARS`]。
const LONG_UNIT: &str = "\
## 中文小节与 **粗体混排** 段落

这是一段用于滚动性能实测的中文正文，混有 English words 与 `inline_code()`，行宽足够触发多次折行；
后续句子补充长度：排版引擎需要在大文档中保持每帧只布局可视区，这正是本样例要验证的关键行为。

- 列表项甲：包含 **中文粗体** 与 *斜体*
- 列表项乙：`monospace` 片段

| 栏目 | 数值 | 备注 |
|---|---|---|
| 折行 | 中文按字 | 英文按词 |
| 滚动 | 虚拟化 | 只渲染可视行 |

```rust
fn main() {
    println!(\"长文档中的代码块，验证 fence 内外的性能差异\");
}
```

> 引用块：紧跟表格，覆盖相邻块类型的滚动渲染。

";

/// 生成 ≥ [`LONG_SAMPLE_CHARS`] 字符的长文档（含标题/粗体/表格/代码块/GFM 块的重复模式）。
fn long_sample() -> String {
    let header = "# 性能实测：10 万字长文档\n\n本文档由原型程序生成，用于 Q-002 滚动性能实测。\n\n";
    let unit_chars = LONG_UNIT.chars().count();
    let repeats = LONG_SAMPLE_CHARS / unit_chars + 1;
    let mut text = String::with_capacity(header.len() + LONG_UNIT.len() * repeats);
    text.push_str(header);
    for section in 0..repeats {
        text.push_str(&format!("\n### 第 {section} 组\n\n"));
        text.push_str(LONG_UNIT);
    }
    assert!(text.chars().count() >= LONG_SAMPLE_CHARS);
    text
}

/// Q-002 验证窗口：编辑器 + 预览 + 三栏嵌套分割 + FPS HUD。
struct Q002Probe {
    editor_state: Entity<EditorState>,
    text_view: Entity<TextViewState>,
    /// 当前载入文档的字符数（顶栏显示；避免每帧对长文重数一遍）。
    doc_chars: usize,
    show_fps: bool,
}

impl Q002Probe {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor_state = cx.new(|cx| {
            EditorState::new(window, cx)
                .language(Language::Markdown)
                .line_number(true)
                .placeholder("在此输入：切中文输入法验证 IME 候选窗（测项 ①）")
                .default_value(SMALL_SAMPLE)
        });
        // 焦点给编辑器，IME 输入无需先点一下。
        let focus_handle = editor_state.focus_handle(cx);
        window.defer(cx, move |window, cx| {
            focus_handle.focus(window, cx);
        });

        let text_view = cx.new(|cx| TextViewState::markdown(SMALL_SAMPLE, cx));

        Self {
            editor_state,
            text_view,
            doc_chars: SMALL_SAMPLE.chars().count(),
            show_fps: true,
        }
    }

    /// 载入样例文档：同步写编辑器与预览（预览与编辑器共享同一真源字符串）。
    fn load_sample(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.doc_chars = text.chars().count();
        self.editor_state.update(cx, |state, cx| {
            state.set_value(text.clone(), window, cx);
        });
        self.text_view
            .update(cx, |state, cx| state.set_text(&text, cx));
        cx.notify();
    }

    /// 左栏：侧栏内嵌套 v_resizable（上：测项指引 / 下：观察记录区）——测项 ④。
    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let checklist: [(&str, &str); 4] = [
            ("① IME", "左栏输入拼音：候选窗贴光标"),
            ("② 粗体", "右栏看中文标题/粗体字形"),
            ("③ 滚动", "载 10 万字滚右栏，读 HUD"),
            ("④ 分割", "拖外层三栏与侧栏内嵌套线"),
        ];
        let notes = "观察记录（目测后口述，回填看板）……";

        v_resizable("q002-sidebar")
            .child(
                resizable_panel().size(px(280.)).child(
                    v_flex()
                        .size_full()
                        .p_3()
                        .gap_2()
                        .bg(cx.theme().sidebar)
                        .child(
                            h_flex()
                                .gap_2()
                                .text_color(cx.theme().sidebar_foreground)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Q-002 测项清单"),
                        )
                        .children(checklist.map(|(tag, desc)| {
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div_text(tag).text_color(cx.theme().sidebar_accent_foreground),
                                )
                                .child(div_text(desc).text_color(cx.theme().sidebar_foreground))
                        })),
                ),
            )
            .child(
                resizable_panel().child(
                    v_flex()
                        .size_full()
                        .p_3()
                        .gap_2()
                        .bg(cx.theme().sidebar)
                        .child(
                            h_flex()
                                .gap_2()
                                .text_color(cx.theme().sidebar_foreground)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("观察记录"),
                        )
                        .child(div_text(notes).text_color(cx.theme().muted_foreground)),
                ),
            )
    }
}

/// 侧栏小字文本的通用样式（只读说明，不用编辑器）。
fn div_text(text: impl Into<SharedString>) -> gpui::Div {
    gpui::div()
        .text_size(px(12.))
        .line_height(relative(1.5))
        .child(text.into())
}

impl Render for Q002Probe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 编辑器内容即真源：每次渲染同步给预览（与 gpui-kit examples/markdown 相同的模式）。
        let source = self.editor_state.read(cx).value();
        let source_str = source.to_string();
        self.text_view
            .update(cx, |state, cx| state.set_text(&source_str, cx));

        gpui::div()
            .relative()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                v_flex()
                    .size_full()
                    // 顶栏：样例切换 + HUD 开关（按钮变体实测样本）。
                    .child(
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
                                    .child("Aimio · Q-002 Windows 风险验证"),
                            )
                            .child("四项：① IME ② 中文粗体 ③ 10 万字滚动 ④ 三栏嵌套")
                            .child(
                                Button::new("load-small")
                                    .outline()
                                    .small()
                                    .label("载入小样例")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.load_sample(SMALL_SAMPLE.to_string(), window, cx);
                                    })),
                            )
                            .child(
                                Button::new("load-long")
                                    .primary()
                                    .small()
                                    .label(format!(
                                        "载入 10 万字样例（{} 字符）",
                                        LONG_SAMPLE_CHARS
                                    ))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.load_sample(long_sample(), window, cx);
                                    })),
                            )
                            .child(
                                Button::new("toggle-fps")
                                    .ghost()
                                    .small()
                                    .label(if self.show_fps {
                                        "HUD：开"
                                    } else {
                                        "HUD：关"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.show_fps = !this.show_fps;
                                        cx.notify();
                                    })),
                            ),
                    )
                    // 主区：外层 h_resizable 三栏 = 侧栏（内嵌 v_resizable）| Editor | TextView。
                    .child(
                        gpui::div().flex_1().min_h_0().overflow_hidden().child(
                            h_resizable("q002-main")
                                .child(
                                    resizable_panel()
                                        .size(px(240.))
                                        .size_range(px(160.)..px(420.))
                                        .child(self.render_sidebar(cx)),
                                )
                                .child(
                                    resizable_panel().child(
                                        gpui::div()
                                            .id("q002-editor")
                                            .size_full()
                                            .font_family(cx.theme().mono_font_family.clone())
                                            .text_size(cx.theme().mono_font_size)
                                            .child(
                                                Editor::new(&self.editor_state)
                                                    .h(relative(1.))
                                                    .p_0()
                                                    .border_0(),
                                            ),
                                    ),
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
                        ),
                    )
                    // 状态栏：字符数 + 分栏提示。
                    .child(
                        StatusBar::new().left(
                            h_flex()
                                .gap_2()
                                .child(format!("文档 {} 字符", self.doc_chars))
                                .child("①IME 左栏 ②粗体 右栏 ③滚动右栏 ④拖分割线"),
                        ),
                    ),
            )
            // FPS HUD（测项 ③ 的量具）：帧率 / 帧耗时 / GPU / 内存。
            .when(self.show_fps, |this| this.child(fps_monitor(window, cx)))
    }
}

fn main() {
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        cx.activate(true);

        let bounds = Bounds::centered(None, size(px(1500.), px(940.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        // 0.13 起窗口异步打开：探测窗开不出来等同失败，等结果、错即 panic。
        let opened = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| Q002Probe::new(window, cx))
        });
        cx.spawn(async move |_| {
            if opened.await.is_err() {
                panic!("q002-probe: failed to open window");
            }
        })
        .detach();
    });
}
