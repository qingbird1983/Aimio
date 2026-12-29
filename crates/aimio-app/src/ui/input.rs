//! 设计系统输入框（唯一入口）：外框圆角 + 1px 边框，悬停加深，聚焦转 accent 发丝线；
//! 内层用 `text_input().unframed()`，**不带** cpui 原生 3px 焦点环。
//!
//! 页面/浮层一律经 [`TextField`]（或复合输入框经 [`frame`]）构建输入框，禁止直接调用
//! `ui.text_input`——守卫测试 `tests/structure_guard.rs` 卡住回潮。视觉口径见
//! `docs/design/ui/visual-baseline.md` §输入框。

use cpui::{Response, Sizing, Ui, Widget};

/// 复合输入框外壳（左侧输入 + 尾部图标按钮，如 API key 测试按钮、模型手动添加）：
/// 圆角、1px 边框、悬停加深、聚焦 accent 发丝线；内部输入用 [`TextField::frameless`]。
pub(crate) fn frame(ui: &mut Ui<'_>, width: Option<Sizing>, children: impl FnOnce(&mut Ui<'_>)) {
    let theme = ui.theme();
    let (edge, strong, accent, radius, surface, height) = (
        theme.border,
        theme.border_strong,
        theme.accent,
        theme.radius,
        theme.surface,
        theme.control_height,
    );
    let mut row = ui
        .row()
        .h(height)
        .px(8.)
        .gap(4.)
        .items_center()
        .rounded(radius)
        .bg(surface)
        .border(1, edge)
        .hover(move |s| s.border(1, strong))
        .focus_within(move |s| s.border(1, accent));
    row = match width {
        Some(width) => row.w(width),
        None => row.w_fill(),
    };
    row.children(children);
}

/// 标准单行输入框；链式设置后 `ui.add(...)`。`frameless` 仅用于放进 [`frame`] 的复合输入框。
pub(crate) struct TextField<'a> {
    value: &'a mut String,
    placeholder: Option<String>,
    aria_label: Option<String>,
    width: Option<Sizing>,
    autofocus: bool,
    password: bool,
    revealable: bool,
    frameless: bool,
    rows: Option<u32>,
    max_rows: Option<u32>,
}

impl<'a> TextField<'a> {
    pub(crate) fn new(value: &'a mut String) -> Self {
        Self {
            value,
            placeholder: None,
            aria_label: None,
            width: None,
            autofocus: false,
            password: false,
            revealable: false,
            frameless: false,
            rows: None,
            max_rows: None,
        }
    }

    pub(crate) fn placeholder(mut self, text: impl std::fmt::Display) -> Self {
        self.placeholder = Some(text.to_string());
        self
    }

    pub(crate) fn aria_label(mut self, text: impl std::fmt::Display) -> Self {
        self.aria_label = Some(text.to_string());
        self
    }

    pub(crate) fn w(mut self, width: impl Into<Sizing>) -> Self {
        self.width = Some(width.into());
        self
    }

    pub(crate) fn w_fill(mut self) -> Self {
        self.width = None;
        self
    }

    pub(crate) fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }

    pub(crate) fn password(mut self) -> Self {
        self.password = true;
        self
    }

    pub(crate) fn revealable(mut self) -> Self {
        self.revealable = true;
        self
    }

    /// 不画外框，交给外层 [`frame`] 或弹层自带边界（仍无原生焦点环）。
    pub(crate) fn frameless(mut self) -> Self {
        self.frameless = true;
        self
    }

    /// 多行自动换行输入（最少 `rows` 行；Enter 由调用方自行处理）。
    pub(crate) fn multiline(mut self, rows: u32) -> Self {
        self.rows = Some(rows.max(1));
        self
    }

    /// 多行输入随内容增长的上限行数，超过后内部滚动。
    pub(crate) fn max_rows(mut self, rows: u32) -> Self {
        self.max_rows = Some(rows.max(1));
        self
    }
}

impl Widget for TextField<'_> {
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let Self {
            value,
            placeholder,
            aria_label,
            width,
            autofocus,
            password,
            revealable,
            frameless,
            rows,
            max_rows,
        } = self;
        let multiline = rows.is_some();
        let mut rendered: Option<Response> = None;
        let build = |ui: &mut Ui<'_>| {
            let mut input = ui.text_input(value);
            if let Some(rows) = rows {
                input = input.multiline(rows);
            }
            if let Some(rows) = max_rows {
                input = input.max_rows(rows);
            }
            if let Some(text) = placeholder {
                input = input.placeholder(text);
            }
            if let Some(text) = aria_label {
                input = input.aria_label(text);
            }
            if password {
                input = input.password();
            }
            if revealable {
                input = input.revealable();
            }
            if autofocus {
                input = input.autofocus();
            }
            let input = input.unframed().w_fill();
            rendered = Some(input.response());
        };
        if frameless {
            build(ui);
        } else if multiline {
            // 多行输入框高度随内容增长，不能套单行定高 frame（否则内容溢出与下方重叠）。
            let theme = ui.theme();
            let (edge, strong, accent, radius, surface) = (
                theme.border,
                theme.border_strong,
                theme.accent,
                theme.radius,
                theme.surface,
            );
            let mut boxed = ui
                .column()
                .px(8.)
                .py(4.)
                .rounded(radius)
                .bg(surface)
                .border(1, edge)
                .hover(move |s| s.border(1, strong))
                .focus_within(move |s| s.border(1, accent));
            boxed = match width {
                Some(width) => boxed.w(width),
                None => boxed.w_fill(),
            };
            boxed.children(build);
        } else {
            frame(ui, width, build);
        }
        rendered.expect("TextField renders an input")
    }
}
