//! 应用层自研行内富文本段落（Q-161 P4）：替代 cpui `ui.rich_text`。
//!
//! - 输入：`InlineUi` 逐 run 声明（`text`/`bold`/`italic`/`code`/`link` + `InlineRun` 样式方法，
//!   与 cpui `TextRun` 同名同参），支持字重/斜体/等宽/字号缩放/基线偏移/背景圆角与内边距/边框/
//!   文字色/下划线/删除线/链接键。
//! - 排版与绘制在 [`layout`] / [`paint`]：段落按给定宽度折行（Unicode UAX#14，与 cpui 同口径），
//!   以 `canvas` 自绘（背景/边框/选区/字形/下划线/省略号）；链接以透明热点叠加在行片段上，
//!   保留鼠标点击、中键、Tab 聚焦与 Enter/Space 激活及 `Role::Link`。
//! - 可选文本：拖选 / 双击选词 / 三击或 Ctrl+A 全选 / Ctrl+C 复制（[`state`]）。

mod layout;
mod paint;
mod state;
#[cfg(test)]
mod tests;
mod wrap;

pub(crate) use wrap::wrap_styled;

use std::fmt::Display;

use cpui::accesskit::Role;
use cpui::{Align, Color, CursorIcon, FontWeight, Key, Sizing, Ui};

/// run 的类型（决定默认字色/背景/交互）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RunKind {
    Text,
    Code,
    Link,
}

/// 构建期收集的一个 run。
pub(super) struct RunData {
    pub(super) text: String,
    pub(super) kind: RunKind,
    pub(super) weight: Option<FontWeight>,
    pub(super) italic: Option<bool>,
    pub(super) mono: bool,
    pub(super) color: Option<Color>,
    pub(super) background: Option<Color>,
    pub(super) line_through: bool,
    pub(super) font_scale: f32,
    pub(super) baseline_shift: f32,
    pub(super) bg_radius: Option<f32>,
    pub(super) pad: Option<f32>,
    pub(super) border: Option<(Color, f32)>,
    pub(super) link: Option<String>,
}

impl RunData {
    fn new(text: impl Display, kind: RunKind) -> Self {
        Self {
            text: text.to_string(),
            kind,
            weight: None,
            italic: None,
            mono: false,
            color: None,
            background: None,
            line_through: false,
            font_scale: 1.0,
            baseline_shift: 0.0,
            bg_radius: None,
            pad: None,
            border: None,
            link: None,
        }
    }
}

/// 段落构建器（`rich_text` 闭包参数）。
pub(crate) struct InlineUi<'r> {
    runs: &'r mut Vec<RunData>,
}

/// 单个 run 的样式设置句柄（链式，消耗并返回自身）。
pub(crate) struct InlineRun<'r> {
    data: &'r mut RunData,
}

impl InlineUi<'_> {
    fn push(&mut self, text: impl Display, kind: RunKind) -> InlineRun<'_> {
        self.runs.push(RunData::new(text, kind));
        InlineRun {
            data: self.runs.last_mut().expect("just pushed"),
        }
    }

    /// 段落样式文本。
    pub(crate) fn text(&mut self, text: impl Display) -> InlineRun<'_> {
        self.push(text, RunKind::Text)
    }

    /// 行内代码：等宽 + `theme.muted` 背景 + 两侧 4px 内边距。
    pub(crate) fn code(&mut self, text: impl Display) -> InlineRun<'_> {
        self.push(text, RunKind::Code)
    }

    /// 链接：默认 `theme.accent` 色，点击/Enter/Space 返回 `key`。
    pub(crate) fn link(&mut self, text: impl Display, key: String) -> InlineRun<'_> {
        let run = self.push(text, RunKind::Link);
        run.data.link = Some(key);
        run
    }
}

impl<'r> InlineRun<'r> {
    pub(crate) fn font_weight(self, weight: FontWeight) -> Self {
        self.data.weight = Some(weight);
        self
    }

    pub(crate) fn font_bold(self) -> Self {
        self.font_weight(FontWeight::BOLD)
    }

    pub(crate) fn italic(self) -> Self {
        self.data.italic = Some(true);
        self
    }

    pub(crate) fn mono(self) -> Self {
        self.data.mono = true;
        self
    }

    pub(crate) fn text_color(self, color: Color) -> Self {
        self.data.color = Some(color);
        self
    }

    pub(crate) fn line_through(self) -> Self {
        self.data.line_through = true;
        self
    }

    pub(crate) fn bg(self, color: Color) -> Self {
        self.data.background = Some(color);
        self
    }

    pub(crate) fn font_scale(self, scale: f32) -> Self {
        self.data.font_scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        self
    }

    pub(crate) fn baseline_shift(self, em: f32) -> Self {
        self.data.baseline_shift = if em.is_finite() { em } else { 0.0 };
        self
    }

    pub(crate) fn bg_radius(self, radius: f32) -> Self {
        self.data.bg_radius = Some(radius.max(0.0));
        self
    }

    pub(crate) fn pad_x(self, pad: f32) -> Self {
        self.data.pad = Some(pad.max(0.0));
        self
    }

    pub(crate) fn border(self, color: Color, width: f32) -> Self {
        if width > 0.0 {
            self.data.border = Some((color, width));
        }
        self
    }
}

enum Width {
    Fill,
    Fixed(f32),
}

/// 未放置的段落；链式设置后由 `clicked_key()` 或离开作用域（`Drop`）放置。
pub(crate) struct InlineParagraph<'u, 'a> {
    ui: Option<&'u mut Ui<'a>>,
    runs: Vec<RunData>,
    size: f32,
    color: Color,
    line_height: Option<f32>,
    align: Align,
    width: Width,
    wrap: bool,
    selectable: bool,
    clicked: Option<String>,
}

/// 在 `ui` 上开始一个行内富文本段落。
pub(crate) fn rich_text<'u, 'a>(
    ui: &'u mut Ui<'a>,
    build: impl FnOnce(&mut InlineUi<'_>),
) -> InlineParagraph<'u, 'a> {
    let theme = ui.theme();
    let mut runs = Vec::new();
    build(&mut InlineUi { runs: &mut runs });
    InlineParagraph {
        ui: Some(ui),
        runs,
        size: theme.font_size,
        color: theme.foreground,
        line_height: None,
        align: Align::Start,
        width: Width::Fill,
        wrap: true,
        selectable: false,
        clicked: None,
    }
}

impl<'u, 'a> InlineParagraph<'u, 'a> {
    pub(crate) fn text_size(mut self, size: f32) -> Self {
        if size.is_finite() && size > 0.0 {
            self.size = size;
        }
        self
    }

    pub(crate) fn line_height(mut self, height: f32) -> Self {
        self.line_height = Some(height);
        self
    }

    pub(crate) fn text_color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub(crate) fn text_align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub(crate) fn w(mut self, width: f32) -> Self {
        self.width = Width::Fixed(width);
        self
    }

    pub(crate) fn w_fill(mut self) -> Self {
        self.width = Width::Fill;
        self
    }

    pub(crate) fn truncate(mut self) -> Self {
        self.wrap = false;
        self
    }

    pub(crate) fn selectable(mut self) -> Self {
        self.selectable = true;
        self
    }

    /// 放置段落并返回本帧被点击/激活的链接键。
    pub(crate) fn clicked_key(mut self) -> Option<String> {
        self.place();
        self.clicked.take()
    }

    fn place(&mut self) {
        let Some(ui) = self.ui.take() else {
            return;
        };
        let theme = ui.theme();
        let fill = matches!(self.width, Width::Fill);
        let width = match self.width {
            Width::Fill => ui.available_width(),
            Width::Fixed(w) => w,
        }
        .max(1.0);
        let layout = layout::build(
            ui.font_system(),
            &theme,
            &self.runs,
            self.size,
            self.color,
            self.line_height,
            width,
            self.wrap,
            self.align,
        );
        let hash = hash_text(&layout.text, self.size);
        let selectable = self.selectable;
        let system = ui.font_system().clone();
        let mut clicked: Option<String> = None;
        ui.column()
            .w(if fill {
                Sizing::FILL
            } else {
                Sizing::Fixed(layout.width)
            })
            .children(|ui| {
                // 填充宽度交给布局分配（Sizing::FILL），不用 available_width 的瞬时值撑开父容器测量；
                // 折行用的 layout.width 在宽度收敛 pass 后与实际宽度一致。
                // 可选文本才参与命中：纯展示段落（如宫格缩略图）用 passive 画布，
                // 否则画布会盖住卡片命中层、把打开文档的点击吞掉（与 cpui `rich_text`
                // 不可选时不注册 widget 同口径）。
                let body = ui
                    .canvas(
                        if fill {
                            Sizing::FILL
                        } else {
                            Sizing::Fixed(layout.width)
                        },
                        layout.height,
                    )
                    .aria_role(Role::Label)
                    .aria_value(layout.text.as_str());
                let body = if selectable {
                    // 选区高亮按 canvas id（段落身份）判定，重复内容段落不会串联高亮。
                    body.paint(|p| {
                        let bands = state::visible(p.response().id(), hash, layout.text.len())
                            .map(|range| paint::selection_bands(&system, &layout, range))
                            .unwrap_or_default();
                        paint::body(p, &layout, &bands);
                    })
                } else {
                    body.pointer_events_none()
                        .paint(|p| paint::body(p, &layout, &[]))
                };
                if !selectable {
                    return;
                }
                state::interact(ui, &body, &layout, hash);
                for region in &layout.links {
                    let (primary, key, label) =
                        (region.primary, region.key.clone(), region.label.clone());
                    let (underline_y, thickness, color) =
                        (region.underline_y, region.thickness, region.color);
                    ui.column()
                        .absolute()
                        .left(region.x)
                        .top(region.y)
                        .children(|ui| {
                            let mut canvas = ui.canvas(region.w, region.h).rounded(region.radius);
                            if primary {
                                canvas = canvas
                                    .keys(&[Key::Enter, Key::Space])
                                    .aria_role(Role::Link)
                                    .aria_label(label.as_str());
                            }
                            let hot = canvas.paint(move |p| {
                                paint::link_hot(p, underline_y, thickness, color);
                            });
                            if hot.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            let keyboard = primary
                                && (ui.key_pressed_on(&hot, Key::Enter)
                                    || ui.key_pressed_on(&hot, Key::Space));
                            if (hot.clicked() || keyboard) && clicked.is_none() {
                                clicked = Some(key);
                            }
                        });
                }
            });
        self.clicked = clicked;
    }
}

impl Drop for InlineParagraph<'_, '_> {
    fn drop(&mut self) {
        self.place();
    }
}

fn hash_text(text: &str, size: f32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    size.to_bits().hash(&mut hasher);
    hasher.finish()
}
