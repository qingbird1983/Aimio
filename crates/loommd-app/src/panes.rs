//! 文档视图：编辑器与右栏（预览 / 译文对照），以及空态与错误态。
//!
//! 布局（[`Layout`]）与右栏内容（[`RightContent`]）是两个维度：布局决定编辑器与右栏谁在场，
//! 内容决定右栏画预览还是译文对照。右栏的两侧互斥：预览与译文共用一个 `TextView`，
//! 切换时只同步可见的那一侧（Q-010 决策日志：隐藏的一侧不刷新，省掉一次全量解析）。
//!
//! 右栏内容切换是右栏自己的动作，按 UI 法典放在右栏顶部的工具带里，不重复进顶栏。

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::component::{
    ActiveTheme as _, h_flex,
    input::Editor,
    resizable::{h_resizable, resizable_panel},
    text::TextView,
    tooltip::Tooltip,
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, px, relative,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_i18n::{Text, tr};
use loommd_translate::TRANSLATE_LINK_PREFIX;

use crate::app::{App, Layout, RightContent};
use crate::document::Document;
use crate::sidebar::{hover_fills, ink, muted};

/// 右栏顶部工具带高度（只放内容切换，不放别的）。
const RIGHT_TOOLBAR_HEIGHT: f32 = 36.;
/// 内容切换胶囊：外框内边距 2、按钮 48×24。
const CONTENT_SEG_BUTTON: f32 = 48.;
const CONTENT_SEG_HEIGHT: f32 = 24.;
const CONTENT_SEG_PAD: f32 = 2.;
const CONTENT_SEG_RADIUS: f32 = 8.;
const CONTENT_SEG_TEXT: f32 = 12.;

impl App {
    fn render_editor(&self, cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::gpui::div()
            .id("loommd-editor")
            .size_full()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .child(
                Editor::new(&self.editor_state)
                    .h(relative(1.))
                    .p_0()
                    .border_0(),
            )
    }

    /// 右栏：顶部工具带（内容切换）+ 正文。
    fn render_right_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .size_full()
            .min_h_0()
            .child(
                h_flex()
                    .h(px(RIGHT_TOOLBAR_HEIGHT))
                    .flex_none()
                    .px_3()
                    .items_center()
                    .justify_end()
                    .child(self.render_content_switch(cx)),
            )
            .child(
                gpui_kit::gpui::div()
                    .flex_1()
                    .min_h_0()
                    .child(match self.right_content {
                        RightContent::Preview => TextView::new(&self.preview_state)
                            .scrollable(true)
                            .selectable(true)
                            .px_5()
                            .h(relative(1.))
                            .into_any_element(),
                        RightContent::Translation => {
                            let weak = cx.weak_entity();
                            TextView::new(&self.view_state)
                                .scrollable(true)
                                .selectable(true)
                                .px_5()
                                .h(relative(1.))
                                .on_link_click(move |url, _event, _window, cx| {
                                    // 「翻译此段」入口：只拦截本应用自己的链接，其余交给系统处理。
                                    if let Some(key) = url.strip_prefix(TRANSLATE_LINK_PREFIX) {
                                        let key = key.to_owned();
                                        weak.update(cx, |this, cx| {
                                            this.start_translation(Some(key), cx)
                                        })
                                        .ok();
                                    }
                                })
                                .into_any_element()
                        }
                    }),
            )
            .into_any_element()
    }

    /// 右栏内容切换：预览 / 译文对照（两态胶囊，选中项有底色）。
    fn render_content_switch(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let (hover, _) = hover_fills(cx);
        let selected = ink(cx);
        let normal = muted(cx);
        let options = [
            (RightContent::Preview, Text::PanePreview),
            (RightContent::Translation, Text::PaneTranslation),
        ];
        h_flex()
            .p(px(CONTENT_SEG_PAD))
            .rounded(px(CONTENT_SEG_RADIUS))
            .bg(cx.theme().muted.alpha(0.5))
            .children(options.into_iter().map(|(content, label)| {
                let is_selected = self.right_content == content;
                let hint = tr(locale, label);
                gpui_kit::gpui::div()
                    .id(SharedString::from(format!("content-{label:?}")))
                    .w(px(CONTENT_SEG_BUTTON))
                    .h(px(CONTENT_SEG_HEIGHT))
                    .rounded(px(CONTENT_SEG_RADIUS - CONTENT_SEG_PAD))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(CONTENT_SEG_TEXT))
                    .text_color(if is_selected { selected } else { normal })
                    .when(is_selected, |this| {
                        this.bg(cx.theme().background).shadow_sm()
                    })
                    .when(!is_selected, |this| this.hover(move |this| this.bg(hover)))
                    .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
                    .child(tr(locale, label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.right_content = content;
                        this.sync_visible_pane(cx);
                    }))
                    .into_any_element()
            }))
            .into_any_element()
    }

    pub(crate) fn render_body(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.document {
            Document::Loaded { .. } => {
                // overflow 包在外层普通 div 上：ResizablePanel 上加会裁掉拖拽手柄（P-001 坑 3）。
                let frame = || gpui_kit::gpui::div().flex_1().min_h_0().overflow_hidden();
                match self.layout {
                    Layout::Source => frame().child(self.render_editor(cx)).into_any_element(),
                    Layout::Preview => frame().child(self.render_right_pane(cx)).into_any_element(),
                    Layout::Split => frame()
                        .child(
                            h_resizable("loommd-main")
                                .child(
                                    resizable_panel()
                                        .size(px(620.))
                                        .size_range(px(320.)..px(1000.))
                                        .child(self.render_editor(cx)),
                                )
                                .child(resizable_panel().child(self.render_right_pane(cx))),
                        )
                        .into_any_element(),
                }
            }
            Document::Failed { name, error } => {
                let hint = tr(self.locale, Text::ErrorHintEncoding);
                let detail = [name.clone(), error.clone(), String::new(), hint.to_owned()];
                let lines: Vec<&str> = detail.iter().map(String::as_str).collect();
                self.notice(tr(self.locale, Text::ErrorTitle), &lines, cx)
            }
            Document::None => self.notice(
                tr(self.locale, Text::EmptyTitle),
                &[
                    tr(self.locale, Text::EmptyHintOpen),
                    tr(self.locale, Text::EmptyHintSamples),
                ],
                cx,
            ),
        }
    }

    fn notice(&self, title: &str, lines: &[&str], cx: &mut Context<Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_2()
            .p_6()
            .child(
                gpui_kit::gpui::div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title.to_owned()),
            )
            .children(lines.iter().map(|line| {
                gpui_kit::gpui::div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child((*line).to_owned())
            }))
            .into_any_element()
    }
}
