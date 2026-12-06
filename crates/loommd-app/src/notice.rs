//! 全局消息面板：瞬时消息 / 翻译失败 / 解析中 / 配置读取错误统一显示在页面中上。
//!
//! 位置固定在 48px 标题栏之下（`top: 54`），不参与布局，也不覆盖标题栏的窗口拖拽区，
//! 所以窗口拖动与双击最大化不受影响；点击面板清掉瞬时消息。

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use loommd_i18n::{Text, fill, tr};

use crate::app::App;
use crate::boot::ConfigFailure;

impl App {
    /// 全局消息面板的内容：瞬时消息 + 翻译失败 + 解析中 + 配置读取错误。
    ///
    /// 「未配置模型」不常驻：只有用户点翻译时才由 [`crate::translate`] 推一条瞬时消息。
    pub(crate) fn current_notice(&self) -> Option<String> {
        let locale = self.locale;
        let mut parts = Vec::new();
        if !self.units_ready {
            parts.push(tr(locale, Text::Parsing).to_owned());
        }
        if let Some(message) = &self.message {
            parts.push(message.clone());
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
        if let Some(failure) = &self.config_error {
            parts.push(match failure {
                ConfigFailure::DirUnavailable => tr(locale, Text::ConfigDirUnavailable).to_owned(),
                ConfigFailure::Read(error) => fill(
                    tr(locale, Text::ConfigReadFailed),
                    &[("error", error.as_str())],
                ),
            });
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }

    /// 内容变化时重新计时，6 秒后清掉瞬时消息；常驻项（解析中 / 失败 / 配置错误）不受影响。
    pub(crate) fn tick_notice(&mut self, cx: &mut Context<Self>) {
        let notice = self.current_notice();
        if notice == self.last_notice {
            return;
        }
        self.last_notice = notice.clone();
        self.notice_task = None;
        if notice.is_some() {
            self.notice_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(6))
                    .await;
                this.update(cx, |this, cx| {
                    if this.message.is_some() {
                        this.message = None;
                        cx.notify();
                    }
                })
                .ok();
            }));
        }
    }

    /// 页面中上的全局消息面板；点击清掉瞬时消息。
    pub(crate) fn render_notice(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(text) = self.current_notice() else {
            return div().into_any_element();
        };
        div()
            .absolute()
            .top(px(54.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("global-notice")
                    .max_w(px(680.))
                    .mx(px(24.))
                    .px(px(14.))
                    .py(px(9.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().popover)
                    .shadow_lg()
                    .text_size(px(12.))
                    .text_color(cx.theme().popover_foreground)
                    .child(text)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.message = None;
                        cx.notify();
                    })),
            )
            .into_any_element()
    }
}
