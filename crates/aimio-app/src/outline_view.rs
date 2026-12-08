//! 目录面板的视图零件：图标、头部按钮与条目行（数据与跳转仍在 `outline.rs`）。

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use aimio_config::OutlineSide;
use gpui_kit::component::{Icon, tooltip::Tooltip};
use gpui_kit::gpui::{
    AnyElement, Context, Hsla, InteractiveElement as _, IntoElement, ListAlignment, ListState,
    ParentElement as _, SharedString, Size, StatefulInteractiveElement as _, Styled as _,
    Transformation, WeakEntity, div, px,
};

use crate::app::App;
use crate::outline::ROW_HEIGHT;
use crate::sidebar::{ink, muted};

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
pub(crate) fn outline_icon(side: OutlineSide) -> Icon {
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
pub(crate) fn collapse_icon(side: OutlineSide) -> Icon {
    let path = match side {
        OutlineSide::Left => OUTLINE_COLLAPSE_LEFT,
        OutlineSide::Right => OUTLINE_COLLAPSE_RIGHT,
    };
    Icon::default().path(path).size(px(OUTLINE_ICON_SIZE))
}

/// 左右切换用的 Repeat 图标。
pub(crate) fn flip_icon() -> Icon {
    Icon::default()
        .path(OUTLINE_FLIP_ICON)
        .size(px(OUTLINE_ICON_SIZE))
}

/// 大纲里显示的一行：层级、纯文本标题、原文范围。
pub(crate) struct OutlineEntry {
    pub(crate) depth: u8,
    pub(crate) text: String,
    pub(crate) range: Range<usize>,
}

/// 悬浮卡片按内容收缩后的高度：头部 40 + 列表顶部 4 + 条目 + 底部 4，
/// 条目多时不超过可用高度；空态固定给一行提示的高度。
pub(crate) fn float_height(rows: usize, available: f32) -> f32 {
    if rows == 0 {
        return 96.;
    }
    let content = 40. + 4. + rows as f32 * ROW_HEIGHT + 4.;
    content.min(available.max(96.))
}

/// 目录列表的滚动状态与条目缓存：固定行高，避免收起态或普通帧反复扫描重建条目。
#[derive(Clone)]
pub(crate) struct OutlineList {
    state: ListState,
    entries: Rc<RefCell<Option<Rc<Vec<OutlineEntry>>>>>,
}

impl Default for OutlineList {
    fn default() -> Self {
        Self {
            state: ListState::new(0, ListAlignment::Top, px(800.)),
            entries: Rc::new(RefCell::new(None)),
        }
    }
}

impl OutlineList {
    pub(crate) fn state(&self) -> ListState {
        self.state.clone()
    }

    pub(crate) fn invalidate(&self) {
        *self.entries.borrow_mut() = None;
    }

    pub(crate) fn cached(&self) -> Option<Rc<Vec<OutlineEntry>>> {
        self.entries.borrow().clone()
    }

    pub(crate) fn store(&self, entries: Rc<Vec<OutlineEntry>>) {
        *self.entries.borrow_mut() = Some(entries);
    }

    pub(crate) fn sync(&self, count: usize) {
        if self.state.item_count() != count {
            self.state.reset(count);
        }
    }

    /// 让当前激活的目录项滚入可视区，避免蓝点随正文向下滚出目录窗口底部。
    pub(crate) fn reveal(&self, index: usize) {
        if index < self.state.item_count() {
            self.state.scroll_to_reveal_item(index);
        }
    }
}

/// 面板里的一行：最多一级缩进（H1/H2 不缩进，H3+ 缩进 12），淡色，当前项加深。
#[allow(clippy::too_many_arguments)]
pub(crate) fn outline_item(
    index: usize,
    heading: &OutlineEntry,
    selected: bool,
    normal: Hsla,
    hover: Hsla,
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
    let row = div()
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
        // 选中：完整蓝，且不随 hover 变回黑；未选中：浅黑 → 悬停加深。
        .text_color(if selected { dot } else { normal })
        .cursor_pointer()
        .on_click(move |_, _, cx| {
            weak.update(cx, |this, cx| {
                this.outline_active = Some(index);
                this.reveal_heading(range.clone(), cx);
                cx.notify();
            })
            .ok();
        })
        // 蓝点固定在最左留白，不随标题层级缩进；只有选中态显示。
        .child(
            div()
                .absolute()
                .left(px(14.))
                .top(px((ROW_HEIGHT - 4.) / 2.))
                .size(px(4.))
                .rounded(px(2.))
                .bg(dot)
                .opacity(if selected { 1. } else { 0. }),
        )
        .child(div().flex_1().min_w_0().truncate().child(text));
    let row = if selected {
        row
    } else {
        row.hover(move |this| this.text_color(hover))
    };
    row.into_any_element()
}

/// 目录面板头部控件（收起 / 左右切换 / 开目录）：28×28、圆角 7、悬停底色与气泡。
pub(crate) fn panel_control(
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
