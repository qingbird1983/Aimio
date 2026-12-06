//! 大纲导航：顶栏按钮开关 + 侧边面板（Q-044），点击标题让右栏滚到对应段落。
//!
//! 宽窗口上面板占一栏（240），可用宽不足时改为悬浮面板（半透明、圆角、阴影）；
//! 可靠左 / 靠右切换（配置 `outline_side`）。标题树随 `reparse_units` 在后台解析；
//! 跳转用 `TextViewState::reveal_range`。源码布局没有右栏，按钮禁用。

use std::ops::Range;
use std::time::Duration;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, tooltip::Tooltip, v_flex};
use gpui_kit::gpui::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, WeakEntity, Window, div, px,
};
use gpui_kit::prelude::FluentBuilder as _;
use loommd_config::OutlineSide;
use loommd_i18n::{Text, tr};
use loommd_md::{Document, Heading};
use loommd_translate::UnitKind;

use crate::app::{App, Layout};
use crate::sidebar::{ink, ink2, muted};
use crate::title_bar::{Hint, ICON_BUTTON, ICON_BUTTON_RADIUS, icon, icon_button};

/// 大纲面板占栏宽度。
pub(crate) const PANEL_WIDTH: f32 = 240.;
/// 主区可用宽低于这个值时改为悬浮面板。
const FLOATING_BREAKPOINT: f32 = 1150.;
/// 面板滑入 / 滑出的时长（与左栏弹簧的观感对齐）。
pub(crate) const OUTLINE_SLIDE: Duration = Duration::from_millis(260);
/// 关闭后多留一点时间再卸载面板，保证滑出动画播完。
const OUTLINE_SETTLE: Duration = Duration::from_millis(320);

impl App {
    /// 顶栏「大纲」按钮：源码布局下禁用，其余布局开关侧边面板。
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
        let weak = cx.weak_entity();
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
            .when(open, |this| this.bg(hover))
            .hover(move |this| this.bg(hover))
            .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
            .child(icon(IconName::ListTree, 18., ink2(cx)))
            .on_click(move |_, _, cx| {
                weak.update(cx, |this, cx| {
                    if this.outline_open {
                        this.close_outline(cx);
                    } else {
                        this.open_outline(cx);
                    }
                })
                .ok();
            })
            .into_any_element()
    }

    /// 打开目录：取消关闭动画、清掉待卸载任务。
    pub(crate) fn open_outline(&mut self, cx: &mut Context<Self>) {
        self.outline_close_task = None;
        self.outline_open = true;
        cx.notify();
    }

    /// 关闭目录的滑出动画是否还在播（面板仍占位）。
    pub(crate) fn outline_closing(&self) -> bool {
        self.outline_close_task.is_some()
    }

    /// 关闭目录：先播滑出（面板仍占位 `OUTLINE_SETTLE`），到点再卸载。
    pub(crate) fn close_outline(&mut self, cx: &mut Context<Self>) {
        if !self.outline_open {
            return;
        }
        self.outline_open = false;
        self.outline_active = None;
        self.outline_close_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(OUTLINE_SETTLE).await;
            this.update(cx, |this, cx| {
                this.outline_close_task = None;
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    /// 大纲面板：占栏（`floating = false`）或悬浮（`floating = true`）。
    pub(crate) fn outline_panel(&self, floating: bool, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let entries = self.outline_entries();
        let normal = ink2(cx);
        let active = ink(cx);
        let dim = muted(cx);
        let weak = cx.weak_entity();

        let mut panel = v_flex()
            .w(px(PANEL_WIDTH))
            .h_full()
            .flex_none()
            .overflow_hidden();

        if floating {
            panel = panel
                .rounded(px(10.))
                .bg(cx.theme().popover.opacity(0.92))
                .border_1()
                .border_color(cx.theme().border)
                .shadow_lg();
        }
        // 占栏时不铺底色、不画竖线：面板与正文同一底色，仅靠列宽与缩进区分。

        let close_weak = weak.clone();
        let flip_weak = weak.clone();
        let side = self.config.outline_side;
        let close: AnyElement = div()
            .id("outline-close")
            .cursor_pointer()
            .text_size(px(15.))
            .text_color(dim)
            .hover(move |this| this.text_color(normal))
            .on_click(move |_, _, cx| {
                close_weak
                    .update(cx, |this, cx| this.close_outline(cx))
                    .ok();
            })
            // 收起箭头朝面板外侧：停左 `«`、停右 `»`。
            .child(if side == OutlineSide::Left {
                "«"
            } else {
                "»"
            })
            .into_any_element();
        let flip: AnyElement = div()
            .id("outline-flip")
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(dim)
            .hover(move |this| this.text_color(normal))
            .on_click(move |_, _, cx| {
                flip_weak
                    .update(cx, |this, cx| {
                        this.toggle_outline_side(cx);
                    })
                    .ok();
            })
            .child("⇆")
            .into_any_element();
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(32.))
            .px(px(10.));
        // 两个控件按面板侧别镜像：停左「收起在左、切换在右」，停右反过来。
        let header = if side == OutlineSide::Left {
            header.child(close).child(flip)
        } else {
            header.child(flip).child(close)
        };
        panel = panel.child(header);

        if entries.is_empty() {
            panel = panel.child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .text_size(px(13.))
                    .text_color(dim)
                    .child(tr(locale, Text::OutlineEmpty)),
            );
        } else {
            let mut list = v_flex()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .pt(px(4.))
                // 与正文滚到底的留白一致：最后一项不贴窗口下沿。
                .pb(px(24.));
            for (index, heading) in entries.iter().enumerate() {
                list = list.child(outline_item(
                    index,
                    heading,
                    self.outline_active == Some(index),
                    normal,
                    active,
                    weak.clone(),
                ));
            }
            panel = panel.child(list);
        }
        panel.into_any_element()
    }

    /// 左 / 右切换目录面板，写回配置（设置页也读同一份镜像）。
    pub(crate) fn toggle_outline_side(&mut self, cx: &mut Context<Self>) {
        self.config.outline_side = match self.config.outline_side {
            OutlineSide::Left => OutlineSide::Right,
            OutlineSide::Right => OutlineSide::Left,
        };
        self.seg_outline_from =
            crate::settings_values::outline_side_index(self.config.outline_side);
        self.mirror.outline_side.set(self.config.outline_side);
        self.save_config(cx);
        cx.notify();
    }

    /// 主区可用宽不足时，大纲改成悬浮面板。
    pub(crate) fn outline_floating(&self, window: &Window) -> bool {
        let rail = if self.sidebar_visible(window) {
            self.rail_width()
        } else {
            0.
        };
        f32::from(window.viewport_size().width) - rail < FLOATING_BREAKPOINT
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

/// 面板里的一行：最多一级缩进（H1/H2 不缩进，H3+ 缩进 12），淡色，当前项加深。
fn outline_item(
    index: usize,
    heading: &OutlineEntry,
    selected: bool,
    normal: Hsla,
    active: Hsla,
    weak: WeakEntity<App>,
) -> AnyElement {
    let range = heading.range.clone();
    let text = if heading.text.is_empty() {
        "—".to_owned()
    } else {
        heading.text.clone()
    };
    let indent = if heading.depth >= 3 { 12. } else { 0. };
    div()
        .id(SharedString::from(format!("outline-item-{index}")))
        .h(px(28.))
        .pl(px(10. + indent))
        .pr(px(8.))
        .flex()
        .items_center()
        .text_size(px(13.))
        .text_color(if selected { active } else { normal })
        .cursor_pointer()
        .hover(move |this| this.text_color(active))
        .on_click(move |_, _, cx| {
            weak.update(cx, |this, cx| {
                this.outline_active = Some(index);
                this.reveal_heading(range.clone(), cx);
                cx.notify();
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
