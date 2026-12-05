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
use loommd_md::{Document, Heading};
use loommd_translate::UnitKind;

use crate::app::{App, Layout};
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
        let outline = if open {
            self.outline_entries()
        } else {
            Vec::new()
        };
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
        // 块级列表：一行就是一个顶层块，找到标题所在块直接滚过去。
        let ix = self
            .block_ranges
            .partition_point(|block| block.end <= source_range.start);
        if ix < self.block_ranges.len() {
            self.translation.list.scroll_to_reveal_item(ix);
            cx.notify();
        }
    }

    /// 大纲条目：标题显示**当前译到哪就用哪的译文**，未译时保留原文。
    ///
    /// 译文缓存按标题单元的内容哈希命中；正在流式生成的那个标题直接用部分译文，
    /// 所以文档译到哪，大纲就同步到哪，不会出现「文档译了十块、大纲还是原文」。
    fn outline_entries(&self) -> Vec<OutlineEntry> {
        self.outline
            .iter()
            .map(|heading| OutlineEntry {
                depth: heading.depth,
                text: self.outline_title(heading),
                range: heading.range.clone(),
            })
            .collect()
    }

    fn outline_title(&self, heading: &Heading) -> String {
        let Some(unit) = heading_unit(&self.units, heading) else {
            return heading.text.clone();
        };
        if let Some(stream) = &self.translation.streaming
            && stream.key == unit.key()
            && let Ok(partial) = stream.text.lock()
            && !partial.trim().is_empty()
            && let Some(text) = heading_plain(&partial)
        {
            return text;
        }
        display_heading(heading, self.cache.get(unit.key()))
    }
}

/// 标题对应的翻译单元：按源范围匹配（大纲与单元来自同一次解析）。
fn heading_unit<'a>(
    units: &'a [loommd_translate::TranslationUnit],
    heading: &Heading,
) -> Option<&'a loommd_translate::TranslationUnit> {
    units
        .iter()
        .find(|unit| unit.kind() == UnitKind::Heading && unit.range() == heading.range)
}

/// 有译文用译文的纯文本，没有就保留原文标题。
fn display_heading(heading: &Heading, translated: Option<&str>) -> String {
    translated
        .and_then(heading_plain)
        .unwrap_or_else(|| heading.text.clone())
}

/// 大纲里显示的一行：层级、纯文本标题、原文范围。
struct OutlineEntry {
    depth: u8,
    text: String,
    range: Range<usize>,
}

/// 标题译文转纯文本：取第一行，去掉前导 `#`，再按行内 Markdown 解析一次去标记。
fn heading_plain(markdown: &str) -> Option<String> {
    let line = markdown.lines().find(|line| !line.trim().is_empty())?;
    let source = line.trim_start().trim_start_matches('#').trim();
    if source.is_empty() {
        return None;
    }
    Document::parse(&format!("# {source}"))
        .ok()
        .and_then(|doc| loommd_md::outline(&doc).into_iter().next())
        .map(|heading| heading.text)
        .filter(|text| !text.is_empty())
        .or_else(|| Some(source.to_owned()))
}

/// 浮层里的一行标题：按层级缩进，整行可点，点击后关面板并滚动。
fn outline_item(
    index: usize,
    heading: &OutlineEntry,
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

#[cfg(test)]
mod tests {
    use super::*;
    use loommd_translate::split_units;

    #[test]
    fn heading_plain_strips_prefix_and_inline_markup() {
        assert_eq!(
            heading_plain("## 中文**标题**").as_deref(),
            Some("中文标题")
        );
        assert_eq!(
            heading_plain("中文 `代码` 标题").as_deref(),
            Some("中文 代码 标题")
        );
        assert_eq!(heading_plain("###   "), None);
    }

    #[test]
    fn heading_unit_matches_nested_headings_by_source_range() {
        let source = "# 一\n\n正文\n\n> ## 二\n\n> 引用\n";
        let doc = Document::parse(source).expect("parse");
        let units = split_units(&doc);
        let headings = loommd_md::outline(&doc);
        assert_eq!(headings.len(), 2);
        for heading in &headings {
            let unit = heading_unit(&units, heading).expect("heading unit");
            assert_eq!(unit.kind(), UnitKind::Heading);
            assert_eq!(unit.range(), heading.range);
        }
    }

    #[test]
    fn display_heading_falls_back_to_source_when_untranslated() {
        let doc = Document::parse("# 原始标题\n").expect("parse");
        let heading = loommd_md::outline(&doc).remove(0);
        assert_eq!(display_heading(&heading, None), "原始标题");
        assert_eq!(
            display_heading(&heading, Some("## 中文**标题**")),
            "中文标题"
        );
    }
}
