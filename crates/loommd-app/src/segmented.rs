//! 分段选择器（segmented）：整仓**唯一**实现，顶栏布局切换与设置页各开关共用。
//!
//! 之前在 `title_bar` 和 `settings_widgets` 各写了一份：几何常量抄过去了，但状态处理
//! （悬停、点击、动效、提示）各写各的，于是「同一属性」在两个页面逐渐长成两种观感。
//! 现在只留这一份，调用方只决定「有哪些选项、选中哪个、点了做什么」。

use std::time::Duration;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::gpui::{
    Animation, AnimationExt as _, AnyElement, App as GpuiApp, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, div, ease_in_out, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::settings_widgets::PickHandler;
use crate::sidebar::{hover_fills, ink, ink2, muted};
use crate::title_bar::icon;

/// 轨道内边距。
pub(crate) const SEG_PAD: f32 = 2.;
/// 图标按钮宽度（正方形）。
pub(crate) const SEG_BUTTON: f32 = 32.;
/// 按钮高度。
pub(crate) const SEG_BUTTON_HEIGHT: f32 = 28.;
/// 轨道圆角。
pub(crate) const SEG_RADIUS: f32 = 10.;
/// 滑块圆角。
pub(crate) const SEG_THUMB_RADIUS: f32 = 8.;
/// 滑块滑动时长。
pub(crate) const SEG_MOTION: Duration = Duration::from_millis(200);
/// 轨道底色透明度：加深为 0.85，主页与设置页共用。
pub(crate) const SEG_TRACK_ALPHA: f32 = 0.85;

/// 选项外观：图标（带悬浮提示）或纯文字。
#[derive(Clone)]
pub(crate) enum SegLabel {
    Icon(IconName, SharedString),
    Text(SharedString),
}

impl From<SharedString> for SegLabel {
    fn from(label: SharedString) -> Self {
        SegLabel::Text(label)
    }
}

impl From<&str> for SegLabel {
    fn from(label: &str) -> Self {
        SegLabel::Text(label.to_owned().into())
    }
}

fn width_of(label: &SegLabel) -> f32 {
    match label {
        SegLabel::Icon(..) => SEG_BUTTON,
        // 文案按钮按字数自适应：2 字 ≈ 46，与之前的观感一致。
        SegLabel::Text(text) => text.chars().count() as f32 * 13. + 20.,
    }
}

/// 画一个分段选择器。`from` / `to` 只用于滑块位移：切换时把上一次的索引传进 `from`，
/// 滑块从旧位置滑到新位置；首次挂载 `from == to`，不播动画。
pub(crate) fn segmented<T, L>(
    id: &'static str,
    options: &[(T, L)],
    selected: T,
    from: usize,
    on_pick: PickHandler<T>,
    cx: &GpuiApp,
) -> AnyElement
where
    T: Clone + PartialEq + 'static,
    L: Clone + Into<SegLabel>,
{
    let labels: Vec<SegLabel> = options
        .iter()
        .map(|(_, label)| label.clone().into())
        .collect();
    let to = options
        .iter()
        .position(|(value, _)| value == &selected)
        .unwrap_or(0);
    let btn_w = labels
        .iter()
        .map(width_of)
        .fold(SEG_BUTTON, f32::max)
        .ceil();
    let (hover, _) = hover_fills(cx);
    let thumb_bg = cx.theme().background;
    let track_bg = cx.theme().muted.alpha(SEG_TRACK_ALPHA);
    let selected_color = ink(cx);
    let normal_color = muted(cx);
    let hover_text = ink2(cx);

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
                .w(px(btn_w))
                .rounded(px(SEG_THUMB_RADIUS))
                .bg(thumb_bg)
                .with_animation(
                    SharedString::from(format!("seg-{id}-{from}-{to}")),
                    Animation::new(SEG_MOTION).with_easing(ease_in_out),
                    move |thumb, delta| {
                        let index = from as f32 + (to as f32 - from as f32) * delta;
                        thumb.left(px(SEG_PAD + index * btn_w))
                    },
                ),
        )
        .children(
            options
                .iter()
                .zip(labels)
                .enumerate()
                .map(|(index, ((value, _), label))| {
                    let is_selected = index == to;
                    let pick = on_pick.clone();
                    let value = value.clone();
                    h_flex()
                        .id(SharedString::from(format!("seg-{id}-{index}")))
                        .relative()
                        .w(px(btn_w))
                        .h(px(SEG_BUTTON_HEIGHT))
                        .rounded(px(SEG_THUMB_RADIUS))
                        .items_center()
                        .justify_center()
                        .text_color(if is_selected {
                            selected_color
                        } else {
                            normal_color
                        })
                        .cursor_pointer()
                        .when_some(hint_of(&label), |this, hint| {
                            this.tooltip(move |window, cx| {
                                Tooltip::new(hint.clone()).build(window, cx)
                            })
                        })
                        .hover(move |this| {
                            if is_selected {
                                this
                            } else {
                                this.bg(hover).text_color(hover_text)
                            }
                        })
                        .child(content_of(label, is_selected, selected_color, normal_color))
                        .on_click(move |_, window, app| pick(value.clone(), window, app))
                }),
        )
        .into_any_element()
}

fn hint_of(label: &SegLabel) -> Option<SharedString> {
    match label {
        SegLabel::Icon(_, hint) => Some(hint.clone()),
        SegLabel::Text(_) => None,
    }
}

fn content_of(
    label: SegLabel,
    selected: bool,
    selected_color: gpui_kit::gpui::Hsla,
    normal_color: gpui_kit::gpui::Hsla,
) -> AnyElement {
    let color = if selected {
        selected_color
    } else {
        normal_color
    };
    match label {
        SegLabel::Icon(name, _) => icon(name, 16., color).into_any_element(),
        SegLabel::Text(text) => div()
            .text_size(px(crate::typography::TEXT))
            .child(text)
            .into_any_element(),
    }
}

/// 供调用方声明选项时少写一层 `SegLabel::`。
pub(crate) fn icon_option(name: IconName, hint: impl Into<SharedString>) -> SegLabel {
    SegLabel::Icon(name, hint.into())
}
