//! 大纲导航：顶栏按钮开关 + 侧边面板（Q-044），点击标题让右栏滚到对应段落。
//!
//! 宽窗口上面板占一栏（240），可用宽不足时改为悬浮面板（半透明、圆角、阴影）；
//! 可靠左 / 靠右切换（配置 `outline_side`）。标题树随 `reparse_units` 在后台解析；
//! 跳转用 `TextViewState::reveal_range`。源码布局没有右栏，按钮禁用。

use std::ops::Range;

use aimio_config::OutlineSide;
use aimio_i18n::{Text, tr};
use aimio_md::{Document, Heading};
use aimio_translate::UnitKind;
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, tooltip::Tooltip, v_flex};
use gpui_kit::gpui::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ListAlignment, ListState,
    ParentElement as _, SharedString, Size, Styled as _, Transformation, WeakEntity, Window, div,
    px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::{App, Layout};
use crate::sidebar::{ink, ink2, muted};

/// 目录图标：lucide `text-align-start`（即参考图里的 AlignLeft）。
const OUTLINE_ICON: &str = "icons/text-align-start.svg";
/// 目录左右切换：lucide `repeat`（参考图里的 Repeat）。
const OUTLINE_FLIP_ICON: &str = "icons/repeat.svg";
/// 收起按钮：双箭头朝面板外侧（停左 `«`、停右 `»`）。
const OUTLINE_COLLAPSE_LEFT: &str = "icons/chevrons-left.svg";
const OUTLINE_COLLAPSE_RIGHT: &str = "icons/chevrons-right.svg";
/// 目录按钮图标尺寸：比面板操作图标小一档。
const OUTLINE_ICON_SIZE: f32 = 16.;

/// 目录图标随停靠侧镜像：停左是 AlignLeft，停右翻成 AlignRight。
fn outline_icon(side: OutlineSide) -> Icon {
    let icon = Icon::default()
        .path(OUTLINE_ICON)
        .size(px(OUTLINE_ICON_SIZE));
    if side == OutlineSide::Right {
        icon.transform(Transformation::scale(Size {
            width: -1.,
            height: 1.,
        }))
    } else {
        icon
    }
}

/// 收起按钮的双箭头：停左朝左、停右朝右。
fn collapse_icon(side: OutlineSide) -> Icon {
    let path = match side {
        OutlineSide::Left => OUTLINE_COLLAPSE_LEFT,
        OutlineSide::Right => OUTLINE_COLLAPSE_RIGHT,
    };
    Icon::default().path(path).size(px(OUTLINE_ICON_SIZE))
}

/// 目录面板宽度（固定 240）。
pub(crate) const PANEL_WIDTH: f32 = 240.;
/// 页边距：正文列与窗边至少留这么宽（quiet-md `PAD`）。
const PAGE_PAD: f32 = 66.;
/// 目录与正文之间的空隙（quiet-md `GAP`，放得下块手柄）。
const PANEL_GAP: f32 = 52.;
/// 跟随正文滚动的轮询间隔；与窗口化翻译同一量级，肉眼几乎无延迟。
const OUTLINE_POLL: std::time::Duration = std::time::Duration::from_millis(220);
/// 悬浮时距窗边的内缩（quiet-md `FLOAT_X`）。
pub(crate) const FLOAT_X: f32 = 8.;
/// 悬浮时距窗口底部的内缩：给滚动留出呼吸空间，别贴着窗口裁掉。
pub(crate) const FLOAT_BOTTOM: f32 = 26.;
/// 页边停靠时距窗口底部的留白：与正文视口的底部留白一致。
pub(crate) const PAGE_BOTTOM: f32 = 20.;
/// 面板距标题栏下沿的距离。
pub(crate) const PANEL_TOP: f32 = 8.;
/// 悬浮卡片整体再下移一点，给头部图标上方留出呼吸空间。
pub(crate) const FLOAT_TOP: f32 = PANEL_TOP + 8.;
/// 目录条目行高（含 8 的内距）。
pub(crate) const ROW_HEIGHT: f32 = 28.;

/// 悬浮卡片按内容收缩后的高度：头部 40 + 列表顶部 4 + 条目 + 底部 4，
/// 条目多时不超过可用高度；空态固定给一行提示的高度。
pub(crate) fn float_height(rows: usize, available: f32) -> f32 {
    if rows == 0 {
        return 96.;
    }
    let content = 40. + 4. + rows as f32 * ROW_HEIGHT + 4.;
    content.min(available.max(96.))
}

/// 目录列表的滚动状态：固定行高；条目数变化时 reset，当前项变化时滚到该项。
#[derive(Clone)]
pub(crate) struct OutlineList {
    state: ListState,
}

impl Default for OutlineList {
    fn default() -> Self {
        Self {
            state: ListState::new(0, ListAlignment::Top, px(800.)),
        }
    }
}

impl OutlineList {
    pub(crate) fn state(&self) -> ListState {
        self.state.clone()
    }

    fn sync(&self, count: usize) {
        if self.state.item_count() != count {
            self.state.reset(count);
        }
    }

    fn scroll_to(&self, index: usize) {
        self.state.scroll_to(gpui_kit::gpui::ListOffset {
            item_ix: index,
            offset_in_item: px(0.),
        });
    }
}

impl App {
    /// 目录面板关闭时浮在正文右上 / 左上角的开目录按钮。
    ///
    /// 与面板头部的收起按钮共用同一个图标，中心线对齐（面板贴边 / 悬浮两种内缩）：
    /// 打开、收起、左右切换时图标都不移动。
    pub(crate) fn outline_trigger(
        &self,
        window: &Window,
        capped: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.outline_open {
            return div().into_any_element();
        }
        let side = self.config.outline_side;
        let left = side == OutlineSide::Left;
        let docked = self.outline_docked(window, capped);
        // 面板头部的按钮中心 = 面板内缩 + 头部 10px + 按钮半宽 14。
        let inset = if docked { 10. } else { FLOAT_X + 10. };
        // 头部加高 8px 给图标上边留白；打开按钮跟着下移，开关瞬间图标不跳。
        let top = if docked {
            PANEL_TOP + 6.
        } else {
            FLOAT_TOP + 6.
        };
        div()
            .absolute()
            .top(px(top))
            .when(left, |this| this.left(px(inset)))
            .when(!left, |this| this.right(px(inset)))
            .child(panel_control(
                "outline-open",
                tr(self.locale, Text::Outline),
                outline_icon(side).into_any_element(),
                cx,
                |app, cx| app.open_outline(cx),
            ))
            .into_any_element()
    }

    /// 打开目录；同时启动滚动跟随（轮询正文的可见块，更新当前项）。
    pub(crate) fn open_outline(&mut self, cx: &mut Context<Self>) {
        self.outline_open = true;
        // 先按当前滚动位置定一次当前项，面板一出现就是对的，不用等第一轮轮询。
        self.sync_outline_active(cx);
        if self.outline_watch.is_none() {
            self.outline_watch = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(OUTLINE_POLL).await;
                    let keep = this
                        .update(cx, |this, cx| {
                            if !this.outline_open {
                                return false;
                            }
                            this.sync_outline_active(cx);
                            true
                        })
                        .unwrap_or(false);
                    if !keep {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    /// 关闭目录：面板常驻，宽度弹簧收回到 0，动画自然播完。
    pub(crate) fn close_outline(&mut self, cx: &mut Context<Self>) {
        if !self.outline_open {
            return;
        }
        self.outline_open = false;
        self.outline_active = None;
        self.outline_watch = None;
        cx.notify();
    }

    /// 把正文滚动位置换算成当前的标题项（quiet-md 的 scroll-spy）。
    ///
    /// `TextView` 不派发滚动事件，`ListState::logical_scroll_top()` 是唯一稳定的位置来源
    /// （窗口化翻译已经在用同一个轮询口径）；渲染块与顶层块通常 1:1，数量不一致时
    /// 按比例折算。当前项变化才 `notify`，避免每 220ms 白重绘。
    fn sync_outline_active(&mut self, cx: &mut Context<Self>) {
        if self.outline.is_empty() || self.block_ranges.is_empty() {
            return;
        }
        let (top, total) = if self.translation_on {
            let list = &self.translation.list;
            (list.logical_scroll_top().item_ix, list.item_count())
        } else {
            let list = self.preview_state.read(cx).list_state();
            (list.logical_scroll_top().item_ix, list.item_count())
        };
        if total == 0 {
            return;
        }
        let blocks = self.block_ranges.len();
        let block = if total == blocks {
            top
        } else {
            (top.saturating_mul(blocks) / total).min(blocks - 1)
        };
        let offset = self.block_ranges[block].start;
        let active = self
            .outline
            .iter()
            .rposition(|heading| heading.range.start <= offset);
        if active != self.outline_active {
            self.outline_active = active;
            if let Some(index) = active {
                self.outline_list.scroll_to(index);
            }
            cx.notify();
        }
    }

    /// 目录列表本体；背景与悬浮样式由调用方按「页边 / 悬浮」决定。
    pub(crate) fn outline_panel(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let entries = self.outline_entries();
        let active_index = self.outline_active;
        let normal = ink2(cx);
        let active = ink(cx);
        let dot = cx.theme().info;
        let dim = muted(cx);
        let weak = cx.weak_entity();

        let mut panel = v_flex()
            .w(px(PANEL_WIDTH))
            .h_full()
            .flex_none()
            .overflow_hidden();

        let side = self.config.outline_side;
        let close_hint = tr(locale, Text::TooltipOutlineClose);
        let flip_hint = tr(locale, Text::TooltipOutlineFlip);
        // 收起用双箭头（朝面板外侧），打开按钮用 AlignLeft；两颗中心对齐。
        let close = panel_control(
            "outline-close",
            close_hint,
            collapse_icon(side).into_any_element(),
            cx,
            |app, cx| app.close_outline(cx),
        );
        let flip = panel_control(
            "outline-flip",
            flip_hint,
            Icon::default()
                .path(OUTLINE_FLIP_ICON)
                .size(px(OUTLINE_ICON_SIZE))
                .into_any_element(),
            cx,
            |app, cx| app.toggle_outline_side(cx),
        );
        let header = div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .h(px(40.))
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
            self.outline_list.sync(entries.len());
            let entries = std::rc::Rc::new(entries);
            let rows = entries.clone();
            let state = self.outline_list.state();
            let list = gpui_kit::gpui::list(state.clone(), move |index, _window, _cx| {
                outline_item(
                    index,
                    &rows[index],
                    active_index == Some(index),
                    normal,
                    active,
                    dot,
                    weak.clone(),
                )
            })
            .flex_1()
            .min_h_0()
            .pt(px(4.));
            // 目录列表自带滚动条（与正文同一套）：悬浮时也能看出还有多少条目。
            let list = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(list)
                .child(
                    div().absolute().inset_0().child(
                        gpui_kit::base::Scrollbar::vertical(&state)
                            .id("outline-scrollbar")
                            .viewport_from_layout(),
                    ),
                );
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

    /// 目录能不能放进页边：只有居中的单栏、宽度有上限、且页边放得下「面板 + 间隙」时才算。
    /// 放不下就悬浮（quiet-md `CatMode::Forced` 的判据）。
    pub(crate) fn outline_docked(&self, window: &Window, capped: bool) -> bool {
        if !capped {
            return false;
        }
        let Some(cap) = crate::body_width::column_max(self.config.body_width) else {
            return false;
        };
        let rail = if self.sidebar_visible(window) {
            self.rail_width()
        } else {
            0.
        };
        let width = f32::from(window.viewport_size().width) - rail;
        ((width - cap) / 2.).max(PAGE_PAD) >= PANEL_WIDTH + PANEL_GAP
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
    units: &'a [aimio_translate::TranslationUnit],
    heading: &Heading,
) -> Option<&'a aimio_translate::TranslationUnit> {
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
        .and_then(|doc| aimio_md::outline(&doc).into_iter().next())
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
    dot: Hsla,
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
        .relative()
        .w_full()
        .min_w_0()
        .h(px(ROW_HEIGHT))
        .pl(px(22. + indent))
        // 右侧留给悬浮滚动条，长标题在这里截断而不是贴着卡片边被硬裁。
        .pr(px(16.))
        .flex()
        .items_center()
        .text_size(px(13.))
        .text_color(if selected { active } else { normal })
        .cursor_pointer()
        .hover(move |this| this.text_color(active))
        .on_click(move |_, _, cx| {
            weak.update(cx, |this, cx| {
                this.outline_active = Some(index);
                this.outline_list.scroll_to(index);
                this.reveal_heading(range.clone(), cx);
                cx.notify();
            })
            .ok();
        })
        // 圆点画在左侧留白里（绝对定位），不占文字宽度，切换选中不会把文字挤动。
        .when(selected, |this| {
            this.child(
                div()
                    .absolute()
                    .left(px(14. + indent))
                    .top(px((ROW_HEIGHT - 4.) / 2.))
                    .size(px(4.))
                    .rounded(px(2.))
                    .bg(dot),
            )
        })
        .child(div().flex_1().min_w_0().truncate().child(text))
        .into_any_element()
}

/// 目录面板头部控件（收起 / 左右切换 / 开目录）：28×28、圆角 7、悬停底色与气泡。
fn panel_control(
    id: &'static str,
    hint: impl Into<SharedString>,
    content: AnyElement,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Context<App>) + 'static,
) -> AnyElement {
    let (hover_bg, _) = crate::sidebar::hover_fills(cx);
    let dim = muted(cx);
    let normal = ink(cx);
    let hint = hint.into();
    div()
        .id(SharedString::from(id))
        .w(px(28.))
        .h(px(28.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(dim)
        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
        .hover(move |this| this.bg(hover_bg).text_color(normal))
        .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
        .child(content)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_translate::split_units;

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
        let headings = aimio_md::outline(&doc);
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
        let heading = aimio_md::outline(&doc).remove(0);
        assert_eq!(display_heading(&heading, None), "原始标题");
        assert_eq!(
            display_heading(&heading, Some("## 中文**标题**")),
            "中文标题"
        );
    }
}
