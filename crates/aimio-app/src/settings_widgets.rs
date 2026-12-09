//! 设置页控件：卡片、设置行、说明气泡、segmented 滑动滑块、下拉面板。
//!
//! 几何与色阶一律复用**主页真源**，本文件不定义第二套规格：色阶取
//! `sidebar::{ink, ink2, muted, hover_fills}`，segmented 几何取 `title_bar::SEG_*`，
//! 下拉条目取 `translate_group::menu_item`（左文字或图标 + 文字、右 ✓ 勾位）。

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, h_flex, tooltip::Tooltip, v_flex};
use gpui_kit::gpui::{
    Anchor, AnyElement, App as GpuiApp, ClickEvent, Context, Div, ElementId, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::App as MainApp;
use crate::more_menu::{MENU_ITEM_HEIGHT, MENU_ITEM_RADIUS, MENU_TEXT, MENU_WIDTH, check_slot};
use crate::provider_logo::free_source_logo;
use crate::settings_view::{ChoiceKey, language_of, startup_of, theme_of};
use crate::sidebar::hover_fills;
use crate::title_bar::icon;
use aimio_translate::FreeSource;

pub(crate) use crate::sidebar::{ink, ink2, muted};

/// 说明按钮的浅色：主页 `ink` 的派生，不另立色阶。
pub(crate) fn subtle(cx: &GpuiApp) -> Hsla {
    ink(cx).alpha(0.45)
}

/// 内容列宽上限。**只给骨架用**：页面容器一律 `w_full()`，宽度由 `settings_shell` 统一决定，
/// 否则窄窗口下页面自带的固定宽会溢出被裁切。
pub(crate) const CONTENT_WIDTH: f32 = 720.;
/// 内容列内边距与上下留白：骨架统一施加，页面不再各自加间距。
pub(crate) const CONTENT_PAD_X: f32 = 24.;
pub(crate) const CONTENT_PAD_TOP: f32 = 40.;
pub(crate) const CONTENT_PAD_BOTTOM: f32 = 60.;
/// 卡片圆角与行内边距。
pub(crate) const CARD_RADIUS: f32 = 16.;
pub(crate) const ROW_PAD_X: f32 = 18.;
pub(crate) const ROW_PAD_Y: f32 = 17.;
/// 行最小高。
pub(crate) const ROW_MIN_H: f32 = 62.;

/// 分组标题：页面标题下一级的小标题（快捷键页的「应用与窗口」等）。
const GROUP_TITLE: f32 = 15.;
/// 页面标题：各详细设置页顶部的大标题（「通用」「外观」「快捷键」…）。
const PAGE_TITLE: f32 = 20.;
const ROW_TITLE: f32 = crate::typography::TEXT;
const ROW_DESC: f32 = crate::typography::TEXT_SMALL;
/// 超过这个字符数的说明带气泡（gpui 无法在 render 期测量文本宽度，按文案长度判定）。
const HELP_THRESHOLD: usize = 32;
const HELP_MAX_W: f32 = 320.;
/// 下拉触发器：§7 规格——高 32、圆角 10、最大宽 220。
const TRIGGER_H: f32 = 32.;
const TRIGGER_RADIUS: f32 = 10.;
const TRIGGER_MAX_W: f32 = 220.;

/// 下拉当前值：英文枚举（只用于比较）与界面文案（只用于显示）。
#[derive(Clone)]
pub(crate) struct DropdownCurrent {
    pub(crate) value: SharedString,
    pub(crate) label: SharedString,
    pub(crate) leading: Leading,
}

impl DropdownCurrent {
    pub(crate) fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            leading: Leading::None,
        }
    }
}

/// 下拉条目的前置标识；免费源与模型商都直接用内置彩色服务商图标。
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Leading {
    None,
    Free(FreeSource),
    Provider {
        name: SharedString,
        base_url: SharedString,
    },
}

/// 一个下拉选项：值（比较用）、文案（显示用）、可选前置图标。
#[derive(Clone)]
pub(crate) struct DropdownOption {
    pub(crate) value: SharedString,
    pub(crate) label: SharedString,
    pub(crate) leading: Leading,
}

impl DropdownOption {
    pub(crate) fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            leading: Leading::None,
        }
    }

    pub(crate) fn free(source: FreeSource, label: impl Into<SharedString>) -> Self {
        Self {
            value: source.id().into(),
            label: label.into(),
            leading: Leading::Free(source),
        }
    }

    /// 模型商选项：值 = 实例 ID，前置品牌图标。
    pub(crate) fn provider(
        provider: &aimio_config::ProviderProfile,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            value: provider.id.clone().into(),
            label: label.into(),
            leading: Leading::Provider {
                name: provider.name.clone().into(),
                base_url: provider.base_url.clone().into(),
            },
        }
    }
}

fn leading_element(leading: &Leading, cx: &GpuiApp) -> AnyElement {
    match leading {
        Leading::None => div().into_any_element(),
        Leading::Free(source) => free_source_logo(*source, 16.),
        Leading::Provider { name, base_url } => {
            crate::provider_logo::logo_from(name, base_url, None, 16., cx)
        }
    }
}

/// 下拉条目：与 `menu_item` 同形，左侧可放任意元素（服务商彩色图标）。
fn dropdown_item(
    id: &str,
    leading: Option<AnyElement>,
    label: SharedString,
    checked: bool,
    hover: Hsla,
    color: Hsla,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut GpuiApp) + 'static,
) -> AnyElement {
    div()
        .id(id.to_owned())
        .h(px(MENU_ITEM_HEIGHT))
        .px(px(8.))
        .rounded(px(MENU_ITEM_RADIUS))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(MENU_TEXT))
        .text_color(color)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
        .when_some(leading, |this, element| this.child(element))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(check_slot(checked, color))
        .on_click(on_click)
        .into_any_element()
}

/// segmented 的选中回调：需要 `Window` 与 `App` 才能经 `WeakEntity<App>` 写回配置。
pub(crate) type PickHandler<T> = Rc<dyn Fn(T, &mut Window, &mut GpuiApp) + 'static>;

/// 分组标题：13 SEMIBOLD ink-2。
pub(crate) fn group_title(text: impl Into<SharedString>, cx: &GpuiApp) -> impl IntoElement {
    title_at(GROUP_TITLE, text, cx)
}

/// 页面大标题（各详细设置页顶部，与分组标题同一套颜色与字重）。
pub(crate) fn page_title(text: impl Into<SharedString>, cx: &GpuiApp) -> impl IntoElement {
    title_at(PAGE_TITLE, text, cx)
}

fn title_at(size: f32, text: impl Into<SharedString>, cx: &GpuiApp) -> impl IntoElement {
    div()
        .text_size(px(size))
        .font_weight(crate::typography::HEADING_WEIGHT)
        .text_color(ink2(cx))
        .child(text.into())
}

/// 卡片容器：圆角 16 + 1px 边框，行之间由调用方插 1px 发丝线。
pub(crate) fn card(cx: &GpuiApp) -> Div {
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
    cx: &GpuiApp,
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
                    h_flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(ROW_TITLE))
                                .font_weight(crate::typography::ROW_WEIGHT)
                                .text_color(title_color)
                                .child(title),
                        )
                        .when(long, |this| {
                            this.child(help_button(help_id.clone(), help_text.clone()))
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .truncate()
                        .text_size(px(ROW_DESC))
                        .text_color(desc_color)
                        .child(description),
                ),
        )
        .child(div().flex_shrink_0().child(control))
}

/// 输入框内的图标动作（测试连接 / 添加）：放在 `Input::suffix` 里，尺寸与框内眼睛图标一致。
/// 点击不抢输入焦点，悬浮出提示。
pub(crate) fn input_action(
    id: impl Into<ElementId>,
    name: IconName,
    hint: SharedString,
    cx: &GpuiApp,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut GpuiApp) + 'static,
) -> AnyElement {
    let (hover, _) = hover_fills(cx);
    let idle = muted(cx);
    let active = ink2(cx);
    div()
        .id(id)
        .w(px(20.))
        .h(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .text_color(idle)
        .cursor_pointer()
        .hover(move |this| this.bg(hover).text_color(active))
        .child(icon(name, 14., idle))
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .on_click(on_click)
        .into_any_element()
}

/// 说明气泡按钮：只有超长说明才出现。用 `Info` 图标（图标子集无 question-mark）。
fn help_button(id: String, text: SharedString) -> AnyElement {
    let trigger_id = format!("{id}-trigger");
    gpui_kit::base::Popover::new(id)
        .anchor(Anchor::TopLeft)
        .trigger_with(move |_open, _window, cx| {
            let (hover_bg, _) = hover_fills(cx);
            let hover_ink = ink2(cx);
            let idle = subtle(cx);
            div()
                .id(trigger_id.clone())
                .w(px(16.))
                .h(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .text_color(idle)
                .cursor_pointer()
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

impl MainApp {
    /// 下拉：面板与主页翻译菜单**共用 `menu_item`**——左文字或图标 + 文字、右 ✓ 勾位，
    /// 无搜索框、无点击焦点圈、无选中项高亮；`current_value` 是英文枚举（只用于比较），
    /// `current_label` 是中文文案（只用于显示）。
    pub(crate) fn setting_dropdown(
        &self,
        id: &'static str,
        current: DropdownCurrent,
        options: Vec<DropdownOption>,
        key: ChoiceKey,
        weak: &WeakEntity<Self>,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.settings_dropdown.as_deref() == Some(id);
        let weak_content = weak.clone();
        let DropdownCurrent {
            value: current_value,
            label: current_label,
            leading: current_leading,
        } = current;
        gpui_kit::base::Popover::new(format!("settings-dropdown-{id}"))
            .anchor(Anchor::TopRight)
            .open(open)
            .on_open_change({
                let weak = weak.clone();
                let id = id.to_string();
                move |next: &bool, _window: &mut Window, app: &mut GpuiApp| {
                    weak.update(app, |this, cx| {
                        this.settings_dropdown = if *next { Some(id.clone()) } else { None };
                        cx.notify();
                    })
                    .ok();
                }
            })
            .trigger_with(move |is_open, _window, cx| {
                let (hover, _) = hover_fills(cx);
                div()
                    .id(format!("settings-dropdown-trigger-{id}"))
                    .max_w(px(TRIGGER_MAX_W))
                    .min_w(px(96.))
                    .h(px(TRIGGER_H))
                    .px(px(12.))
                    .rounded(px(TRIGGER_RADIUS))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().background)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .text_color(ink2(cx))
                    .cursor_pointer()
                    // 打开态只换底色：不改边框颜色，避免点击后出现「一圈高亮」。
                    .when(is_open, |this| this.bg(hover))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .gap(px(8.))
                            .when(current_leading != Leading::None, |this| {
                                this.child(leading_element(&current_leading, cx))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(MENU_TEXT))
                                    .child(current_label.clone()),
                            ),
                    )
                    .child(icon(IconName::ChevronDown, 14., muted(cx)))
                    .into_any_element()
            })
            .content(move |_, _, cx| {
                let (hover, _) = hover_fills(cx);
                let color = ink2(cx);
                v_flex()
                    .min_w(px(MENU_WIDTH))
                    .p(px(4.))
                    .rounded(px(10.))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg()
                    .children(options.iter().map(|option| {
                        let checked = option.value == current_value;
                        let weak = weak_content.clone();
                        let value = option.value.clone();
                        let label = option.label.clone();
                        let leading = match &option.leading {
                            Leading::None => None,
                            leading => Some(leading_element(leading, cx)),
                        };
                        dropdown_item(
                            &format!("dropdown-{id}-{value}"),
                            leading,
                            label,
                            checked,
                            hover,
                            color,
                            move |_, _window, app| {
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
                                            // 正文宽度、目录停靠侧走 segmented，不会进下拉；留空以免将来加下拉时静默失效。
                                            ChoiceKey::BodyWidth
                                            | ChoiceKey::OutlineSide
                                            | ChoiceKey::EngineKind
                                            | ChoiceKey::Concurrency => {}
                                            ChoiceKey::FreeSource => {
                                                if let Some(source) =
                                                    FreeSource::from_id(value.as_ref())
                                                {
                                                    this.set_free_source(source, cx);
                                                }
                                            }
                                            ChoiceKey::DefaultProvider => {
                                                this.set_default_provider(value.as_ref(), cx);
                                            }
                                            ChoiceKey::DefaultModel => {
                                                let provider = this
                                                    .config
                                                    .features
                                                    .translation
                                                    .model
                                                    .clone();
                                                if let Some(reference) = provider {
                                                    this.set_default_model(
                                                        &reference.provider_id,
                                                        value.as_ref(),
                                                        cx,
                                                    );
                                                }
                                            }
                                            ChoiceKey::ProxyMode => {}
                                        }
                                        cx.notify();
                                    })
                                    .ok();
                            },
                        )
                    }))
                    .into_any_element()
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_dropdown_option_values_round_trip_with_free_source() {
        for source in FreeSource::ALL {
            let option = DropdownOption::free(source, source.id());
            assert_eq!(FreeSource::from_id(option.value.as_ref()), Some(source));
        }
    }
}
