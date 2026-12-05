//! 顶栏：面包屑、布局切换（滑动滑块）、翻译分组、「更多」面板、窗口控制。
//!
//! Quiet 基准：高 48、**无背景、无下边框、零文字按钮**——左侧面包屑（父级 muted、当前 ink，
//! 中间 `chevron-right`），右侧图标组 + 1px 竖线。
//!
//! 系统标题栏已隐藏（`boot.rs` 的 `appears_transparent`），所以顶栏同时承担三件原属系统的事：
//! **拖拽移动窗口**（空白区标记 `WindowControlArea::Drag` → 系统按 `HTCAPTION` 处理，双击最大化
//! 随之由系统完成）、**最小化 / 最大化 / 关闭**（自绘按钮 + `Min` / `Max` / `Close` 区域）。
//! 拖拽区只覆盖空白处：hit test 会遍历所有覆盖该点的 `window_control_area` hitbox 并返回先注册的
//! 那个，整条顶栏都标 Drag 的话按钮会被父容器盖住而点不动。
//!
//! 翻译是独立分组，内容在 [`crate::translate_group`]：最左边是**翻译进度**（平时不占位，点翻译
//! 才出现），然后是「翻译全文 / 中断」开关，最后是「更多」入口（[`crate::more_menu`]）——
//! 页面设置 / 译文 / 对比 / 保存 / 导出都收在那一块面板里。
//!
//! 主题与性能 HUD 的开关只在设置页：同一动作只放一处（standards/10 §2）。
//! 侧栏收起后，顶栏给出唯一的展开入口（收起按钮在侧栏顶部）。

use std::rc::Rc;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex, tooltip::Tooltip};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, WindowControlArea, div, px, white,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_i18n::{Locale, Text, fill, tr};

use crate::app::{App, Layout, MainView};
use crate::boot::ConfigFailure;
use crate::segmented::icon_option;
use crate::settings_widgets::PickHandler;
use crate::sidebar::{hover_fills, ink, ink2, muted};

const TOPBAR_HEIGHT: f32 = 48.;
const TOPBAR_PAD_LEFT: f32 = 28.;
pub(crate) const ICON_BUTTON: f32 = 32.;
pub(crate) const ICON_BUTTON_RADIUS: f32 = 8.;
const ICON_SIZE: f32 = 18.;
const CRUMB_ICON: f32 = 12.;
const CRUMB_TEXT: f32 = 13.;
const DIVIDER_HEIGHT: f32 = 20.;
/// 窗口控制按钮：宽 44、占满顶栏高度。
const WINDOW_BUTTON: f32 = 44.;
const WINDOW_ICON: f32 = 16.;
/// 顶栏里的提示文字（解析中 / 失败原因等），原状态栏内容。
pub(crate) const NOTICE_TEXT: f32 = 12.;

pub(crate) fn icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::default()
        .path(name.path())
        .size(px(size))
        .text_color(color)
}

impl App {
    /// 顶栏提示：只放需要注意的事（解析中 / 失败原因 / 配置问题）。
    ///
    /// 底部状态栏已移除：字符数与布局说明这类常驻信息不再显示，未保存状态由窗口标题的 `*`
    /// 与「保存」按钮的可用性表达。翻译进度不在这里——它跟着顶栏翻译分组走（同一状态只放一处）。
    pub(crate) fn topbar_notice(&self) -> Option<String> {
        let locale = self.locale;
        let mut parts = Vec::new();
        if !self.units_ready {
            parts.push(tr(locale, Text::Parsing).to_owned());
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
                ConfigFailure::Read(error) => fill(
                    tr(locale, Text::ConfigReadFailed),
                    &[("error", error.as_str())],
                ),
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
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }

    pub(crate) fn render_title_bar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (parent, name) = self.breadcrumb();
        let (hover, _) = hover_fills(cx);
        let subtle = cx.theme().foreground.alpha(0.45);
        let locale = self.locale;

        h_flex()
            .h(px(TOPBAR_HEIGHT))
            .flex_none()
            // 左栏展开时按 28 缩进；收起后改用与设置页同一个 12，
            // 两页的展开图标因此落在同一 x 上（否则切页会横跳 16px）。
            .pl(px(if self.sidebar_visible(window) {
                TOPBAR_PAD_LEFT
            } else {
                crate::rail::RAIL_HEADER_PAD
            }))
            .items_center()
            .gap(px(4.))
            .when(!self.sidebar_visible(window), |this| {
                this.child(icon_button(
                    "show-rail",
                    IconName::PanelLeftOpen,
                    ink2(cx),
                    hover,
                    false,
                    Hint::new(tr(locale, Text::TooltipShowSidebar)),
                    cx,
                    |this, _, cx| {
                        this.sidebar_open = true;
                        cx.notify();
                    },
                ))
            })
            .child(
                // 面包屑 + 提示：整块是拖拽区——隐藏系统标题栏后窗口移动全靠这里，
                // 双击最大化由系统按 `HTCAPTION` 处理（macOS 没有这套机制，显式补一次）。
                h_flex()
                    .id("topbar-drag")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .items_center()
                    .gap(px(12.))
                    .window_control_area(WindowControlArea::Drag)
                    .when(cfg!(target_os = "macos"), |this| {
                        this.on_double_click(|_, window, _| window.titlebar_double_click())
                    })
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(CRUMB_TEXT))
                            .when_some(parent, |this, parent| {
                                this.child(div().text_color(muted(cx)).child(parent))
                                    .child(icon(IconName::ChevronRight, CRUMB_ICON, subtle))
                            })
                            .child(
                                div()
                                    .text_color(ink(cx))
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .child(name),
                            ),
                    )
                    .when_some(self.topbar_notice(), |this, notice| {
                        this.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(NOTICE_TEXT))
                                .text_color(muted(cx))
                                .child(notice),
                        )
                    }),
            )
            // 文档页的宫格入口：当前文档所属工作区；没有工作区时不出现。
            .when_some(self.gallery_root_for_document(), |this, root| {
                this.child(icon_button(
                    "open-gallery",
                    IconName::LayoutGrid,
                    ink2(cx),
                    hover,
                    false,
                    Hint::new(tr(locale, Text::TooltipGallery)),
                    cx,
                    move |this, _, cx| this.open_gallery(root.clone(), cx),
                ))
            })
            .child(self.render_pane_switch(cx))
            .child(
                div()
                    .w(px(1.))
                    .h(px(DIVIDER_HEIGHT))
                    .mx(px(6.))
                    .bg(cx.theme().border),
            )
            // 翻译组末尾就是「更多」入口：保存 / 导出 / 页面设置 / 译文 / 对比都收在那个面板里
            // （Q-021：顶栏不再为低频动作各占一个图标位）。
            .child(self.render_translate_group(hover, cx))
            // 图标组与窗口控制按钮之间的分隔：两组分属不同职责（文档动作 / 窗口动作）。
            .child(
                div()
                    .w(px(1.))
                    .h(px(DIVIDER_HEIGHT))
                    .mx(px(6.))
                    .bg(cx.theme().border),
            )
            .child(window_controls(window, locale, cx))
            .into_any_element()
    }

    /// 宫格顶栏：面包屑（工作区 › 子目录，上级可点返回）+ 回文档 + 窗口控制。
    ///
    /// 宫格没有布局 / 翻译 / 保存这些文档动作，所以右侧不放布局组与翻译组。
    pub(crate) fn render_gallery_title_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (hover, _) = hover_fills(cx);
        let locale = self.locale;
        let subtle = cx.theme().foreground.alpha(0.45);
        let hover_text = ink2(cx);
        let trail = crate::gallery::gallery_trail(self);
        let can_document = !matches!(self.document, crate::document::Document::None);

        let mut crumbs: Vec<AnyElement> = Vec::with_capacity(trail.len() * 2 + 1);
        for (index, (name, depth)) in trail.iter().enumerate() {
            if index > 0 {
                crumbs.push(icon(IconName::ChevronRight, CRUMB_ICON, subtle).into_any_element());
            }
            let last = index + 1 == trail.len();
            if last {
                crumbs.push(
                    div()
                        .text_color(ink(cx))
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .child(name.clone())
                        .into_any_element(),
                );
            } else {
                let depth = *depth;
                crumbs.push(
                    div()
                        .id(SharedString::from(format!("gallery-crumb-{index}")))
                        .text_color(muted(cx))
                        .cursor_pointer()
                        .truncate()
                        .hover(move |this| this.text_color(hover_text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_gallery_up_to(depth, cx);
                        }))
                        .child(name.clone())
                        .into_any_element(),
                );
            }
        }

        h_flex()
            .h(px(TOPBAR_HEIGHT))
            .flex_none()
            .pl(px(if self.sidebar_visible(window) {
                TOPBAR_PAD_LEFT
            } else {
                crate::rail::RAIL_HEADER_PAD
            }))
            .items_center()
            .gap(px(4.))
            .when(!self.sidebar_visible(window), |this| {
                this.child(icon_button(
                    "show-rail",
                    IconName::PanelLeftOpen,
                    ink2(cx),
                    hover,
                    false,
                    Hint::new(tr(locale, Text::TooltipShowSidebar)),
                    cx,
                    |this, _, cx| {
                        this.sidebar_open = true;
                        cx.notify();
                    },
                ))
            })
            .child(
                // 面包屑可点（上级返回），所以不能整块标 Drag——hit test 父区会盖住子元素。
                // 拖拽交给面包屑右侧的空白区。
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(CRUMB_TEXT))
                    .flex_none()
                    .children(crumbs),
            )
            .child(
                div()
                    .id("topbar-drag")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .when(cfg!(target_os = "macos"), |this| {
                        this.on_double_click(|_, window, _| window.titlebar_double_click())
                    }),
            )
            .child(icon_button(
                "gallery-document",
                IconName::FileText,
                ink2(cx),
                hover,
                !can_document,
                Hint::new(tr(locale, Text::TooltipDocument)),
                cx,
                |this, _, cx| {
                    this.main_view = MainView::Document;
                    cx.notify();
                },
            ))
            .child(
                div()
                    .w(px(1.))
                    .h(px(DIVIDER_HEIGHT))
                    .mx(px(6.))
                    .bg(cx.theme().border),
            )
            .child(window_controls(window, locale, cx))
            .into_any_element()
    }

    /// 面包屑：父级（所属工作区或所在目录）+ 当前文档名。
    fn breadcrumb(&self) -> (Option<String>, String) {
        // 只显示文件名：`Document::Loaded.name` 存的是完整路径（窗口标题要用）。
        let name = self
            .document_path
            .as_deref()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .unwrap_or_else(|| self.document_name());
        let root = self.document_path.as_deref().and_then(|path| {
            self.workspaces
                .iter()
                .filter(|root| path.starts_with(root.as_path()))
                .max_by_key(|root| root.as_os_str().len())
        });
        let parent = root
            .and_then(|root| root.file_name())
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .or_else(|| {
                self.document_path
                    .as_deref()
                    .and_then(|path| path.parent())
                    .and_then(|dir| dir.file_name())
                    .and_then(|name| name.to_str())
                    .map(str::to_owned)
            });
        (parent, name)
    }

    /// 布局切换：胶囊 + 滑动滑块（源码 / 分栏 / 预览）。
    ///
    /// 控件本身在 [`crate::segmented`]，与设置页各开关是同一份实现——两处共用，
    /// 状态（悬停 / 选中 / 滑块动效）不可能再各自长成两样。
    fn render_pane_switch(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let options = [
            (
                Layout::Source,
                icon_option(IconName::FileText, tr(locale, Text::LayoutSource)),
            ),
            (
                Layout::Split,
                icon_option(IconName::Columns2, tr(locale, Text::LayoutSplit)),
            ),
            (
                Layout::Preview,
                icon_option(IconName::Type, tr(locale, Text::PanePreview)),
            ),
        ];
        let to = options
            .iter()
            .position(|(layout, _)| *layout == self.layout)
            .unwrap_or(1);
        let from = self.layout_thumb_from.min(options.len() - 1);
        let weak = cx.weak_entity();
        let pick: PickHandler<Layout> = Rc::new(move |layout, _, app| {
            weak.update(app, |this, cx| {
                this.layout_thumb_from = to;
                this.layout = layout;
                this.sync_visible_pane(cx);
            })
            .ok();
        });
        crate::segmented::segmented("pane", &options, self.layout, from, pick, cx)
    }
}

/// 图标按钮的悬停说明（Q-021 起只剩纯文字：带快捷键的那两个按钮已收进「更多」面板）。
pub(crate) struct Hint {
    text: SharedString,
}

impl Hint {
    pub(crate) fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into() }
    }
}

/// 顶栏图标按钮：32×32、圆角 8、悬停换底色；禁用时降到 subtle 且不响应。
///
/// 悬停超过 gpui 的默认延迟（500ms）后弹气泡说明——图标不带文字，含义只能靠气泡交代。
#[allow(clippy::too_many_arguments)]
pub(crate) fn icon_button(
    id: &str,
    name: IconName,
    color: Hsla,
    hover: Hsla,
    disabled: bool,
    hint: Hint,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Window, &mut Context<App>) + 'static,
) -> AnyElement {
    let text_color = if disabled {
        cx.theme().foreground.alpha(0.3)
    } else {
        color
    };
    let Hint { text } = hint;
    div()
        .id(SharedString::from(id.to_owned()))
        .w(px(ICON_BUTTON))
        .h(px(ICON_BUTTON))
        .rounded(px(ICON_BUTTON_RADIUS))
        .flex()
        .items_center()
        .justify_center()
        .text_color(text_color)
        .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        .when(!disabled, |this| {
            this.cursor_pointer()
                .hover(move |this| this.bg(hover))
                .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        })
        .child(icon(name, ICON_SIZE, text_color))
        .into_any_element()
}

/// 窗口控制按钮组：最小化 / 最大化（已最大化时换成还原）/ 关闭。
///
/// 系统标题栏已隐藏，三个按钮自己画；点击与按下态不自己处理——标记 `WindowControlArea` 后
/// 系统在 `WM_NCHITTEST` 里返回 `HTMINBUTTON` / `HTMAXBUTTON` / `HTCLOSE` 并负责动作，
/// 这样关闭仍会走 `on_window_should_close`（未保存改动的确认不会被绕过）。
pub(crate) fn window_controls(
    window: &Window,
    locale: Locale,
    cx: &mut Context<App>,
) -> AnyElement {
    let (hover, _) = hover_fills(cx);
    let danger = cx.theme().semantic_tokens().colors.destructive;
    let (max_icon, max_label) = if window.is_maximized() {
        (IconName::WindowRestore, Text::WindowRestore)
    } else {
        (IconName::WindowMaximize, Text::WindowMaximize)
    };
    h_flex()
        .flex_none()
        .h_full()
        .child(control_button(
            "win-minimize",
            IconName::WindowMinimize,
            WindowControlArea::Min,
            hover,
            tr(locale, Text::WindowMinimize),
            cx,
        ))
        .child(control_button(
            "win-maximize",
            max_icon,
            WindowControlArea::Max,
            hover,
            tr(locale, max_label),
            cx,
        ))
        .child(control_button(
            "win-close",
            IconName::WindowClose,
            WindowControlArea::Close,
            danger,
            tr(locale, Text::WindowClose),
            cx,
        ))
        .into_any_element()
}

/// 一个窗口控制按钮：44 宽、占满顶栏高度；关闭按钮悬停用危险色 + 白图标。
fn control_button(
    id: &str,
    name: IconName,
    area: WindowControlArea,
    hover_bg: Hsla,
    hint: &'static str,
    cx: &mut Context<App>,
) -> AnyElement {
    let close = matches!(area, WindowControlArea::Close);
    let color = ink2(cx);
    div()
        .id(SharedString::from(id.to_owned()))
        .w(px(WINDOW_BUTTON))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(color)
        .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
        .hover(move |this| {
            this.bg(hover_bg)
                .text_color(if close { white() } else { color })
        })
        .window_control_area(area)
        // 图标不显式设色：继承父级 `text_color`，悬停换色时跟着变。
        .child(Icon::default().path(name.path()).size(px(WINDOW_ICON)))
        .into_any_element()
}
