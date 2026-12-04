//! 自绘设置页的控件：卡片、设置行、说明气泡、segmented 滑动滑块、可搜索下拉。
//!
//! 纯控件不读 `App` 实体，值全部由调用方传入——渲染期间读实体会触发 gpui 双重租借
//! panic（P-010 坑 2）。下拉需要 `App` 状态，经 `WeakEntity<App>` 写回。

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::gpui::{
    Anchor, Animation, AnimationExt as _, AnyElement, App, App as GpuiApp, Context, Div, ElementId,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, WeakEntity, Window, div, ease_in_out, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::App as MainApp;
use crate::settings_view::{ChoiceKey, language_of, startup_of, theme_of};
use crate::title_bar::icon;

/// 内容列宽（640 × 1.5），居中。
pub(crate) const CONTENT_WIDTH: f32 = 960.;
/// 卡片圆角与行内边距。
pub(crate) const CARD_RADIUS: f32 = 16.;
pub(crate) const ROW_PAD_X: f32 = 18.;
pub(crate) const ROW_PAD_Y: f32 = 17.;
/// 行最小高。
pub(crate) const ROW_MIN_H: f32 = 62.;

const GROUP_TITLE: f32 = 13.;
const ROW_TITLE: f32 = 15.;
const ROW_DESC: f32 = 13.;
/// 超过这个字符数的说明带气泡（gpui 无法在 render 期测量文本宽度，按文案长度判定）。
const HELP_THRESHOLD: usize = 32;
const HELP_MAX_W: f32 = 320.;
const SEG_PAD: f32 = 2.;
const SEG_BTN_W: f32 = 88.;
const SEG_BTN_H: f32 = 30.;
const SEG_RADIUS: f32 = 9.;
const SEG_MOTION: Duration = Duration::from_millis(180);

/// segmented 的选中回调：需要 `Window` 与 `App` 才能经 `WeakEntity<App>` 写回配置。
pub(crate) type PickHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App) + 'static>;

/// 四级文字明暗（语义 token 只有三级，subtle 由 foreground 降透明度得到）。
pub(crate) fn ink(cx: &App) -> Hsla {
    cx.theme().foreground
}
pub(crate) fn ink2(cx: &App) -> Hsla {
    cx.theme().muted_foreground
}
pub(crate) fn muted(cx: &App) -> Hsla {
    cx.theme().muted_foreground.alpha(0.75)
}
pub(crate) fn subtle(cx: &App) -> Hsla {
    cx.theme().foreground.alpha(0.45)
}

/// 分组标题：13 SEMIBOLD ink-2。
pub(crate) fn group_title(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_size(px(GROUP_TITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink2(cx))
        .child(text.into())
}

/// 卡片容器：圆角 16 + 1px 边框，行之间由调用方插 1px 发丝线。
pub(crate) fn card(cx: &App) -> Div {
    div()
        .w_full()
        .rounded(px(CARD_RADIUS))
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
}

/// 一行设置：左侧标题 + 强制一行的说明（超长带气泡），右侧控件。
pub(crate) fn setting_row(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: AnyElement,
    cx: &App,
) -> impl IntoElement {
    let id: ElementId = id.into();
    let title: SharedString = title.into();
    let description: SharedString = description.into();
    let long = description.chars().count() > HELP_THRESHOLD;
    let help_text = description.clone();
    let help_id = format!("help-{id}");
    let title_color = ink(cx);
    let desc_color = muted(cx);
    h_flex()
        .w_full()
        .min_h(px(ROW_MIN_H))
        .px(px(ROW_PAD_X))
        .py(px(ROW_PAD_Y))
        .items_center()
        .justify_between()
        .gap(px(16.))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(ROW_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(title_color)
                        .child(title),
                )
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(ROW_DESC))
                                .text_color(desc_color)
                                .child(description),
                        )
                        .when(long, |this| {
                            this.child(help_button(help_id.clone(), help_text.clone()))
                        }),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

/// 说明气泡按钮：只有超长说明才出现。用 `Info` 图标（图标子集无 question-mark）。
fn help_button(id: String, text: SharedString) -> AnyElement {
    gpui_kit::base::Popover::new(id)
        .anchor(Anchor::TopLeft)
        .trigger_with(move |_open, _window, cx| {
            let hover_bg = cx.theme().muted.alpha(0.5);
            let hover_ink = ink2(cx);
            let idle = subtle(cx);
            div()
                .id("help-trigger")
                .w(px(16.))
                .h(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .text_color(idle)
                .hover(move |this| this.bg(hover_bg).text_color(hover_ink))
                .child(icon(IconName::Info, 13., idle))
                .into_any_element()
        })
        .content(move |_, _, cx| {
            div()
                .max_w(px(HELP_MAX_W))
                .p(px(12.))
                .rounded(px(10.))
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .shadow_lg()
                .text_size(px(ROW_DESC))
                .text_color(ink2(cx))
                .child(text.clone())
                .into_any_element()
        })
        .into_any_element()
}

/// 自绘 segmented：容器 + 绝对定位 thumb + 每帧插值滑动。
/// `from` 是上一位置，`selected` 决定目标位置——两者不同才播动画。
pub(crate) fn segmented<T: Clone + PartialEq + 'static>(
    id: &'static str,
    options: &[(T, SharedString)],
    selected: T,
    from: usize,
    on_pick: PickHandler<T>,
    cx: &App,
) -> AnyElement {
    let to = options
        .iter()
        .position(|(value, _)| value == &selected)
        .unwrap_or(0);
    let pick = on_pick;
    let thumb_bg = cx.theme().background;
    let track_bg = cx.theme().muted.alpha(0.5);
    let selected_color = ink(cx);
    let normal_color = muted(cx);
    let hover_color = ink2(cx);
    div()
        .relative()
        .flex()
        .items_center()
        .p(px(SEG_PAD))
        .rounded(px(SEG_RADIUS))
        .bg(track_bg)
        .child(
            div()
                .absolute()
                .top(px(SEG_PAD))
                .bottom(px(SEG_PAD))
                .left(px(SEG_PAD))
                .w(px(SEG_BTN_W))
                .rounded(px(SEG_RADIUS - SEG_PAD))
                .bg(thumb_bg)
                .shadow_sm()
                .with_animation(
                    SharedString::from(format!("seg-{id}-{from}-{to}")),
                    Animation::new(SEG_MOTION).with_easing(ease_in_out),
                    move |thumb, delta| {
                        let index = from as f32 + (to as f32 - from as f32) * delta;
                        thumb.left(px(SEG_PAD + index * SEG_BTN_W))
                    },
                ),
        )
        .children(options.iter().enumerate().map(|(index, (value, label))| {
            let is_selected = value == &selected;
            let pick = pick.clone();
            let value = value.clone();
            div()
                .id(SharedString::from(format!("seg-{id}-{index}")))
                .relative()
                .w(px(SEG_BTN_W))
                .h(px(SEG_BTN_H))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .text_color(if is_selected {
                    selected_color
                } else {
                    normal_color
                })
                .hover(move |this| {
                    if is_selected {
                        this
                    } else {
                        this.text_color(hover_color)
                    }
                })
                .on_click(move |_, window, app| pick(value.clone(), window, app))
                .child(label.clone())
        }))
        .into_any_element()
}

impl MainApp {
    /// 自绘可搜索下拉。用 `base::Popover`（组件版 `trigger` 要求 trigger 实现 `Selectable`，
    /// 自绘按钮做不到）；选项文案在 render 时读 `locale` 生成，语言切换自然更新。
    pub(crate) fn setting_dropdown(
        &self,
        id: &'static str,
        current: SharedString,
        options: Vec<(SharedString, SharedString)>,
        key: ChoiceKey,
        weak: &WeakEntity<Self>,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.settings_dropdown.as_deref() == Some(id);
        let query = self.settings_query.clone();
        let search = self.settings_search.clone();
        let current_trigger = current.clone();
        let weak_content = weak.clone();
        gpui_kit::base::Popover::new(format!("settings-dropdown-{id}"))
            .anchor(gpui_kit::gpui::Anchor::TopRight)
            .open(open)
            .on_open_change({
                let weak = weak.clone();
                let id = id.to_string();
                move |next: &bool, _window: &mut Window, app: &mut GpuiApp| {
                    weak.update(app, |this, cx| {
                        this.settings_dropdown = if *next { Some(id.clone()) } else { None };
                        if *next {
                            *this.settings_query.borrow_mut() = String::new();
                        }
                        cx.notify();
                    })
                    .ok();
                }
            })
            .trigger_with(move |is_open, _window, cx| {
                let border = cx.theme().border;
                let bg = cx.theme().background;
                div()
                    .id(format!("settings-dropdown-trigger-{id}"))
                    .w(px(280.))
                    .min_h(px(34.))
                    .px(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(border)
                    .bg(bg)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .when(is_open, |this| this.border_color(ink2(cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .text_color(ink2(cx))
                            .child(current_trigger.clone()),
                    )
                    .child(icon(IconName::ChevronDown, 14., muted(cx)))
                    .into_any_element()
            })
            .content(move |_, _, cx| {
                let filter = query.borrow().to_lowercase();
                let matched: Vec<_> = options
                    .iter()
                    .filter(|(_, label)| label.to_lowercase().contains(&filter))
                    .collect();
                let border = cx.theme().border;
                let popover_bg = cx.theme().popover;
                let hover_bg = cx.theme().muted.alpha(0.5);
                let ink_color = ink(cx);
                let ink2_color = ink2(cx);
                v_flex()
                    .w(px(280.))
                    .max_h(px(300.))
                    .p(px(4.))
                    .gap(px(2.))
                    .rounded(px(10.))
                    .bg(popover_bg)
                    .border_1()
                    .border_color(border)
                    .shadow_lg()
                    .child(
                        div()
                            .w_full()
                            .px(px(8.))
                            .py(px(6.))
                            .child(Input::new(&search).w_full().text_size(px(13.))),
                    )
                    .children(matched.into_iter().map(|(value, label)| {
                        let picked = value == &current;
                        let weak = weak_content.clone();
                        let value = value.clone();
                        let label = label.clone();
                        div()
                            .id(format!("dropdown-item-{id}-{label}"))
                            .w_full()
                            .min_h(px(30.))
                            .px(px(8.))
                            .rounded(px(7.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(13.))
                            .text_color(if picked { ink_color } else { ink2_color })
                            .hover(move |this| this.bg(hover_bg))
                            .on_click(move |_, _, app| {
                                weak.update(app, |this, cx| {
                                    this.settings_dropdown = None;
                                    match key {
                                        ChoiceKey::Language => {
                                            if let Some(v) = language_of(value.as_ref()) {
                                                this.set_language(v, cx);
                                            }
                                        }
                                        ChoiceKey::Startup => {
                                            if let Some(v) = startup_of(value.as_ref()) {
                                                this.set_startup(v, cx);
                                            }
                                        }
                                        ChoiceKey::Theme => {
                                            if let Some(v) = theme_of(value.as_ref()) {
                                                this.set_theme(v, cx);
                                            }
                                        }
                                        ChoiceKey::DefaultLayout => {
                                            if let Some(v) =
                                                crate::settings_view::default_layout_of(
                                                    value.as_ref(),
                                                )
                                            {
                                                this.set_default_layout(v, cx);
                                            }
                                        }
                                        ChoiceKey::DefaultTranslation => {
                                            if let Some(v) =
                                                crate::settings_view::default_translation_of(
                                                    value.as_ref(),
                                                )
                                            {
                                                this.set_default_translation(v, cx);
                                            }
                                        }
                                    }
                                    cx.notify();
                                })
                                .ok();
                            })
                            .child(label)
                            .when(picked, |this| {
                                this.child(icon(IconName::Check, 14., ink_color))
                            })
                    }))
                    .into_any_element()
            })
            .into_any_element()
    }
}
