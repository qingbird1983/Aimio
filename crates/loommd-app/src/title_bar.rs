//! 顶栏：面包屑、视图切换（滑动滑块）、翻译 / 保存 / 导出 / 更多。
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
//! 主题与性能 HUD 的开关只在设置页：同一动作只放一处（standards/10 §2）。
//! 侧栏收起后，顶栏给出唯一的展开入口（收起按钮在侧栏顶部）。

use std::time::Duration;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::base::InteractiveElementExt as _;
use gpui_kit::component::{ActiveTheme as _, Icon, h_flex};
use gpui_kit::gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window, WindowControlArea, div,
    ease_in_out, px, white,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_i18n::{Text, tr};
use loommd_translate::ViewMode;

use crate::app::{App, RightPane};
use crate::document::Document;
use crate::sidebar::{hover_fills, ink, ink2, muted};

const TOPBAR_HEIGHT: f32 = 48.;
const TOPBAR_PAD_LEFT: f32 = 28.;
const ICON_BUTTON: f32 = 32.;
const ICON_BUTTON_RADIUS: f32 = 8.;
const ICON_SIZE: f32 = 18.;
const CRUMB_ICON: f32 = 12.;
const CRUMB_TEXT: f32 = 13.;
const DIVIDER_HEIGHT: f32 = 20.;
/// 窗口控制按钮：宽 44、占满顶栏高度。
const WINDOW_BUTTON: f32 = 44.;
const WINDOW_ICON: f32 = 16.;
/// 顶栏里的提示文字（解析中 / 翻译进度 / 失败原因等），原状态栏内容。
const NOTICE_TEXT: f32 = 12.;

/// 视图切换的胶囊：外框内边距 2、按钮 32×28、滑块与按钮同宽。
const SEG_PAD: f32 = 2.;
const SEG_BUTTON: f32 = 32.;
const SEG_BUTTON_HEIGHT: f32 = 28.;
const SEG_RADIUS: f32 = 10.;
const SEG_THUMB_RADIUS: f32 = 8.;
/// 滑块滑动时长。
const SEG_MOTION: Duration = Duration::from_millis(200);

fn icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::default()
        .path(name.path())
        .size(px(size))
        .text_color(color)
}

impl App {
    pub(crate) fn render_title_bar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (parent, name) = self.breadcrumb();
        let (hover, _) = hover_fills(cx);
        let subtle = cx.theme().foreground.alpha(0.45);

        h_flex()
            .h(px(TOPBAR_HEIGHT))
            .flex_none()
            .pl(px(TOPBAR_PAD_LEFT))
            .items_center()
            .gap(px(4.))
            .when(!self.sidebar_visible(window), |this| {
                this.child(icon_button(
                    "show-rail",
                    IconName::PanelLeftOpen,
                    ink2(cx),
                    hover,
                    false,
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
            .child(self.render_pane_switch(cx))
            .child(
                div()
                    .w(px(1.))
                    .h(px(DIVIDER_HEIGHT))
                    .mx(px(6.))
                    .bg(cx.theme().border),
            )
            .child(self.render_translate_button(hover, cx))
            .child(icon_button(
                "save",
                IconName::Save,
                ink2(cx),
                hover,
                !self.dirty,
                cx,
                |this, _, cx| {
                    this.save(cx);
                },
            ))
            .child(icon_button(
                "export",
                IconName::Download,
                ink2(cx),
                hover,
                !matches!(self.document, Document::Loaded { .. }) || !self.units_ready,
                cx,
                |this, _, cx| this.export(cx),
            ))
            .child(window_controls(window, cx))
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

    /// 视图切换：胶囊 + 滑动滑块（位置由索引算，切换时从上一个位置滑到新位置）。
    fn render_pane_switch(&self, cx: &mut Context<Self>) -> AnyElement {
        let options = [
            (IconName::Type, RightPane::Preview),
            (IconName::Columns2, RightPane::View(ViewMode::Both)),
            (
                IconName::Languages,
                RightPane::View(ViewMode::TranslationOnly),
            ),
            (IconName::FileText, RightPane::View(ViewMode::SourceOnly)),
        ];
        let to = options
            .iter()
            .position(|(_, pane)| *pane == self.pane)
            .unwrap_or(0);
        let from = self.pane_thumb_from.min(options.len() - 1);
        let (hover, _) = hover_fills(cx);
        let selected_color = ink(cx);
        let normal_color = muted(cx);
        let hover_text = ink2(cx);

        div()
            .relative()
            .flex()
            .items_center()
            .p(px(SEG_PAD))
            .rounded(px(SEG_RADIUS))
            .bg(cx.theme().muted.alpha(0.5))
            .child(
                div()
                    .absolute()
                    .top(px(SEG_PAD))
                    .bottom(px(SEG_PAD))
                    .w(px(SEG_BUTTON))
                    .rounded(px(SEG_THUMB_RADIUS))
                    .bg(cx.theme().background)
                    .shadow_sm()
                    .with_animation(
                        SharedString::from(format!("pane-thumb-{from}-{to}")),
                        Animation::new(SEG_MOTION).with_easing(ease_in_out),
                        move |thumb, delta| {
                            let index = from as f32 + (to as f32 - from as f32) * delta;
                            thumb.left(px(SEG_PAD + index * SEG_BUTTON))
                        },
                    ),
            )
            .children(
                options
                    .into_iter()
                    .enumerate()
                    .map(|(index, (name, pane))| {
                        let selected = index == to;
                        div()
                            .id(SharedString::from(format!("pane-{index}")))
                            .relative()
                            .w(px(SEG_BUTTON))
                            .h(px(SEG_BUTTON_HEIGHT))
                            .rounded(px(SEG_THUMB_RADIUS))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(if selected {
                                selected_color
                            } else {
                                normal_color
                            })
                            .hover(move |this| {
                                if selected {
                                    this
                                } else {
                                    this.bg(hover).text_color(hover_text)
                                }
                            })
                            .child(icon(
                                name,
                                16.,
                                if selected {
                                    selected_color
                                } else {
                                    normal_color
                                },
                            ))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.pane_thumb_from = to;
                                this.pane = pane;
                                this.sync_visible_pane(cx);
                            }))
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }

    /// 翻译全文 / 中断：运行中换成停止图标。
    fn render_translate_button(&self, hover: Hsla, cx: &mut Context<Self>) -> AnyElement {
        if self.running {
            return icon_button(
                "cancel-translate",
                IconName::Square,
                cx.theme().semantic_tokens().colors.destructive,
                hover,
                false,
                cx,
                |this, _, cx| {
                    this.cancel.cancel();
                    this.message = Some(tr(this.locale, Text::Cancelling).to_owned());
                    cx.notify();
                },
            );
        }
        icon_button(
            "translate-all",
            IconName::Sparkles,
            cx.theme().primary,
            hover,
            self.provider.is_none()
                || !matches!(self.document, Document::Loaded { .. })
                || !self.units_ready,
            cx,
            |this, _, cx| this.start_translation(None, cx),
        )
        .into_any_element()
    }
}

/// 顶栏图标按钮：32×32、圆角 8、悬停换底色；禁用时降到 subtle 且不响应。
fn icon_button(
    id: &str,
    name: IconName,
    color: Hsla,
    hover: Hsla,
    disabled: bool,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Window, &mut Context<App>) + 'static,
) -> AnyElement {
    let text_color = if disabled {
        cx.theme().foreground.alpha(0.3)
    } else {
        color
    };
    div()
        .id(SharedString::from(id.to_owned()))
        .w(px(ICON_BUTTON))
        .h(px(ICON_BUTTON))
        .rounded(px(ICON_BUTTON_RADIUS))
        .flex()
        .items_center()
        .justify_center()
        .text_color(text_color)
        .when(!disabled, |this| {
            this.hover(move |this| this.bg(hover))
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
pub(crate) fn window_controls(window: &Window, cx: &mut Context<App>) -> AnyElement {
    let (hover, _) = hover_fills(cx);
    let danger = cx.theme().semantic_tokens().colors.destructive;
    let max_icon = if window.is_maximized() {
        IconName::WindowRestore
    } else {
        IconName::WindowMaximize
    };
    h_flex()
        .flex_none()
        .h_full()
        .ml(px(8.))
        .child(control_button(
            "win-minimize",
            IconName::WindowMinimize,
            WindowControlArea::Min,
            hover,
            cx,
        ))
        .child(control_button(
            "win-maximize",
            max_icon,
            WindowControlArea::Max,
            hover,
            cx,
        ))
        .child(control_button(
            "win-close",
            IconName::WindowClose,
            WindowControlArea::Close,
            danger,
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
        .hover(move |this| {
            this.bg(hover_bg)
                .text_color(if close { white() } else { color })
        })
        .window_control_area(area)
        // 图标不显式设色：继承父级 `text_color`，悬停换色时跟着变。
        .child(Icon::default().path(name.path()).size(px(WINDOW_ICON)))
        .into_any_element()
}
