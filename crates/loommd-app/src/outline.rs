//! 大纲导航：顶栏按钮 + 右侧浮层，点击标题让右栏滚到对应段落。
//!
//! 标题树随 `reparse_units` 在后台解析；跳转用 `TextViewState::reveal_range`。
//! 源码布局没有右栏（编辑器滚动不在本期），按钮禁用。

use std::ops::Range;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::base::Popover;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, tooltip::Tooltip, v_flex};
use gpui_kit::gpui::{
    Anchor, AnyElement, App as GpuiApp, Context, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, WeakEntity, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_i18n::{Text, tr};
use loommd_md::Heading;
use loommd_translate::{ViewMode, render_view_anchored};

use crate::app::{App, Layout, TranslationMode};
use crate::sidebar::{hover_fills, ink2, muted};
use crate::title_bar::{Hint, ICON_BUTTON, ICON_BUTTON_RADIUS, icon, icon_button};

impl App {
    /// 顶栏「大纲」按钮：源码布局下禁用，其余布局点开右侧标题浮层。
    pub(crate) fn render_outline_button(&self, hover: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        if self.layout == Layout::Source {
            return icon_button(
                "outline-disabled",
                IconName::ListTree,
                cx.theme().foreground.alpha(0.3),
                hover,
                true,
                Hint::new(tr(locale, Text::Outline)),
                cx,
                |_, _, _| {},
            );
        }

        let open = self.outline_open;
        let outline = self.outline.clone();
        let weak = cx.weak_entity();
        let on_open_change = {
            let weak = weak.clone();
            move |open: &bool, _window: &mut Window, cx: &mut GpuiApp| {
                weak.update(cx, |this, cx| {
                    this.outline_open = *open;
                    cx.notify();
                })
                .ok();
            }
        };
        let content_weak = weak.clone();

        Popover::new("outline-menu")
            .anchor(Anchor::BottomRight)
            .open(open)
            .on_open_change(on_open_change)
            .trigger_with(move |is_open, _window, cx| {
                let hint = tr(locale, Text::Outline);
                div()
                    .id("outline-trigger")
                    .w(px(ICON_BUTTON))
                    .h(px(ICON_BUTTON))
                    .rounded(px(ICON_BUTTON_RADIUS))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(ink2(cx))
                    .cursor_pointer()
                    .when(is_open, |this| this.bg(hover))
                    .hover(move |this| this.bg(hover))
                    .when(!is_open, |this| {
                        this.tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
                    })
                    .child(icon(IconName::ListTree, 18., ink2(cx)))
                    .into_any_element()
            })
            .content(move |_state, _window, cx| {
                let hover = hover_fills(cx).0;
                let normal = ink2(cx);
                let dim = muted(cx);
                let mut panel = v_flex()
                    .w(px(240.))
                    .max_h(px(420.))
                    .overflow_y_scrollbar()
                    .p(px(4.))
                    .rounded(px(10.))
                    .bg(cx.theme().popover)
                    .border_1()
                    .border_color(cx.theme().border)
                    .shadow_lg();

                if outline.is_empty() {
                    panel = panel.child(
                        div()
                            .px(px(8.))
                            .py(px(8.))
                            .text_size(px(13.))
                            .text_color(dim)
                            .child(tr(locale, Text::OutlineEmpty)),
                    );
                } else {
                    for (index, heading) in outline.iter().enumerate() {
                        panel = panel.child(outline_item(
                            index,
                            heading,
                            normal,
                            dim,
                            hover,
                            content_weak.clone(),
                        ));
                    }
                }
                panel.into_any_element()
            })
            .into_any_element()
    }

    /// 点击大纲项：按当前右栏内容定位并滚动（译文视图需要把原文范围映射到渲染范围）。
    fn reveal_heading(&mut self, source_range: Range<usize>, cx: &mut Context<Self>) {
        if self.layout == Layout::Source {
            return;
        }
        if !self.translation_on {
            self.preview_state.update(cx, |state, cx| {
                let _ = state.reveal_range(source_range, cx);
            });
            return;
        }
        let mode = match self.translation_mode {
            TranslationMode::Replace => ViewMode::TranslationOnly,
            TranslationMode::SideBySide => ViewMode::Both,
        };
        let (_, anchors) =
            render_view_anchored(&self.source, &self.units, &self.cache, mode, self.locale);
        if let Some(anchor) = anchors
            .into_iter()
            .find(|anchor| anchor.source == source_range)
        {
            self.view_state.update(cx, |state, cx| {
                let _ = state.reveal_range(anchor.rendered, cx);
            });
        }
    }
}

/// 浮层里的一行标题：按层级缩进，整行可点，点击后关面板并滚动。
fn outline_item(
    index: usize,
    heading: &Heading,
    normal: Hsla,
    dim: Hsla,
    hover: Hsla,
    weak: WeakEntity<App>,
) -> AnyElement {
    let range = heading.range.clone();
    let color = if heading.depth <= 1 { normal } else { dim };
    let text = if heading.text.is_empty() {
        "—".to_owned()
    } else {
        heading.text.clone()
    };
    let indent = 8. + f32::from(heading.depth.saturating_sub(1)) * 12.;
    div()
        .id(SharedString::from(format!("outline-item-{index}")))
        .h(px(30.))
        .pl(px(indent))
        .pr(px(8.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .text_size(px(13.))
        .text_color(color)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
        .on_click(move |_, _, cx| {
            weak.update(cx, |this, cx| {
                this.outline_open = false;
                this.reveal_heading(range.clone(), cx);
            })
            .ok();
        })
        .child(div().flex_1().min_w_0().truncate().child(text))
        .into_any_element()
}
