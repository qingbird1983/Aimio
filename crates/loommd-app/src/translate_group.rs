//! 顶栏的翻译分组：进度、「翻译」开关、「更多」入口。
//!
//! 布局与翻译是两组互不隶属的状态（布局管「谁在场」，翻译管「右栏显示原文还是译文」），
//! 所以这里只有两样东西：**「翻译」开关**与**「更多」下拉**（Q-021 起，译文 / 对照收进了
//! [`crate::more_menu`]，与页面设置、保存、导出同一个面板）。
//!
//! 开关三态：
//! - 未开启：点它 = 翻译全文并进入译文；
//! - 翻译中：换成停止按钮，随时可停；
//! - 已开启（含翻译完成、也含中途停止）：再点一次 = 回到原文预览。
//!
//! 源码布局下整组冻结：翻译只对右栏有意义，编辑页不翻译（未来的所见即所得模式同理）。
//! 进度放在这组最左边，**平时不渲染**（不占位），翻译中才出现。

use std::sync::atomic::Ordering;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, h_flex, tooltip::Tooltip};
use gpui_kit::gpui::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_i18n::{Text, fill, tr};

use crate::app::{App, Layout};
use crate::document::Document;
use crate::sidebar::{ink, ink2, muted};
use crate::title_bar::{Hint, ICON_BUTTON, ICON_BUTTON_RADIUS, NOTICE_TEXT, icon, icon_button};

impl App {
    /// 翻译分组：进度（翻译中才出现）+「翻译」开关 +「更多」入口。
    pub(crate) fn render_translate_group(&self, hover: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let frozen = self.layout == Layout::Source;
        h_flex()
            .items_center()
            .gap(px(2.))
            .children(self.progress.map(|(done, total)| {
                let streamed = self.streamed.load(Ordering::Relaxed);
                let text = if self.running && streamed > 0 {
                    fill(
                        tr(locale, Text::TranslateProgressStreaming),
                        &[
                            ("done", &done.to_string()),
                            ("total", &total.to_string()),
                            ("chars", &streamed.to_string()),
                        ],
                    )
                } else {
                    fill(
                        tr(locale, Text::TranslateProgress),
                        &[("done", &done.to_string()), ("total", &total.to_string())],
                    )
                };
                div()
                    .mr(px(4.))
                    .text_size(px(NOTICE_TEXT))
                    .text_color(muted(cx))
                    .child(text)
            }))
            .children(self.render_retry_button(hover, frozen, cx))
            .child(self.render_translate_button(hover, frozen, cx))
            .child(self.render_more_menu(hover, cx))
            .into_any_element()
    }

    /// 「重试失败段」：只在有失败且没在翻译时出现，重译失败段而不再整篇扫一遍。
    fn render_retry_button(
        &self,
        hover: Hsla,
        frozen: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if frozen || self.running || self.failures.is_empty() {
            return None;
        }
        Some(icon_button(
            "retry-translate",
            IconName::RotateCcw,
            ink2(cx),
            hover,
            false,
            Hint::new(tr(self.locale, Text::RetryFailed)),
            cx,
            |this, _, cx| this.retry_failed(cx),
        ))
    }

    /// 「翻译」开关：未开启时点它开始翻译，翻译中换成停止按钮，已开启时再点回原文。
    fn render_translate_button(
        &self,
        hover: Hsla,
        frozen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let locale = self.locale;
        if self.running {
            return icon_button(
                "cancel-translate",
                IconName::Square,
                cx.theme().semantic_tokens().colors.destructive,
                hover,
                false,
                Hint::new(tr(locale, Text::CancelTranslate)),
                cx,
                |this, _, cx| {
                    this.cancel.cancel();
                    this.message = Some(tr(this.locale, Text::Cancelling).to_owned());
                    cx.notify();
                },
            );
        }
        let on = self.translation_on;
        let hint = if on {
            Text::TranslationOff
        } else {
            Text::TranslateAll
        };
        let disabled = frozen
            || (!on
                && (self.provider.is_none()
                    || !matches!(self.document, Document::Loaded { .. })
                    || !self.units_ready));
        let color = if on { ink(cx) } else { ink2(cx) };
        let tone = if disabled {
            cx.theme().foreground.alpha(0.3)
        } else {
            color
        };
        div()
            .id("translate-toggle")
            .w(px(ICON_BUTTON))
            .h(px(ICON_BUTTON))
            .rounded(px(ICON_BUTTON_RADIUS))
            .flex()
            .items_center()
            .justify_center()
            .text_color(tone)
            .when(on && !frozen, |this| this.bg(hover))
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .hover(move |this| this.bg(hover))
                    .on_click(cx.listener(|this, _, _window, cx| this.toggle_translation(cx)))
                    .tooltip(move |window, cx| Tooltip::new(tr(locale, hint)).build(window, cx))
            })
            .child(icon(IconName::Languages, 18., tone))
            .into_any_element()
    }
}
