//! 顶栏 / 侧栏共用的图标按钮：32×32、悬停换底色、气泡带快捷键键帽。
//!
//! 从 `title_bar.rs` 拆出（standards/08 §5：单文件 600 行上限）。

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, kbd::Kbd, tooltip::Tooltip};
use gpui_kit::gpui::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, Keystroke, ParentElement as _,
    SharedString, Styled as _, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::App;
use crate::title_bar::{ICON_BUTTON, ICON_BUTTON_RADIUS, icon};

/// 图标按钮的悬停说明：一行文字 +（可选的）快捷键键帽。
pub(crate) struct Hint {
    text: SharedString,
    keys: Option<Keystroke>,
}

impl Hint {
    pub(crate) fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            keys: None,
        }
    }

    /// 气泡右侧的键帽（快捷键动作才给）。
    pub(crate) fn keys(mut self, keys: Option<Keystroke>) -> Self {
        self.keys = keys;
        self
    }
}

/// 图标按钮：32×32、圆角 8、悬停换底色；禁用时降到 subtle 且不响应。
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
    let Hint { text, keys } = hint;
    div()
        .id(SharedString::from(id.to_owned()))
        .w(px(ICON_BUTTON))
        .h(px(ICON_BUTTON))
        .rounded(px(ICON_BUTTON_RADIUS))
        .flex()
        .items_center()
        .justify_center()
        .text_color(text_color)
        .tooltip(move |window, cx| {
            let tip = Tooltip::new(text.clone());
            match keys.clone() {
                Some(stroke) => tip.key_binding(Some(Kbd::new(stroke))).build(window, cx),
                None => tip.build(window, cx),
            }
        })
        .when(!disabled, |this| {
            this.cursor_pointer()
                .hover(move |this| this.bg(hover))
                .on_click(cx.listener(move |this, _, window, cx| on_click(this, window, cx)))
        })
        .child(icon(name, crate::title_bar::ICON_SIZE, text_color))
        .into_any_element()
}
