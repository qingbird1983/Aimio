//! 左栏（侧栏 / 设置导航）的共用外框与几何：宽度、内边距、弹簧、底色与收放路径。
//!
//! 主页侧栏与设置页导航共用这一份实现——「隐藏」只有一种表达（宽度收到 0，元素仍在），
//! 两页因此不会各长一套动效（Q-017 决策）。收放走哪条路径见 [`RailMotion`]（Q-020）。

use gpui_kit::component::{ActiveTheme as _, ThemeMode};
use gpui_kit::gpui::{
    AnimationExt as _, AnyElement, App as GpuiApp, Hsla, IntoElement, ParentElement as _,
    SharedString, SpringAnimation, SpringConfig, Styled as _, Window, div, px, rgb,
};

use crate::app::{App, Layout, TranslationMode};

/// 侧栏宽度（Quiet 基准：默认 280）。
pub(crate) const SIDEBAR_WIDTH: f32 = 280.;
/// 窗口窄于这个宽度时自动隐藏侧栏（Quiet：文档区保底 480 + 侧栏 280）。
pub(crate) const SIDEBAR_HIDE_BELOW: f32 = 760.;

/// 侧栏左右内边距，以及高亮块内文字的左内缩。
pub(crate) const RAIL_PAD: f32 = 14.;
pub(crate) const RAIL_TOP_HEIGHT: f32 = 48.;
/// 左栏收起后，各页顶栏第一个图标距窗口左沿的距离。
///
/// 文档页顶栏与设置页顶栏都从这里取：收起左栏时两个页面的展开图标必须落在同一位置，
/// 否则切页时按钮会横向跳 16px（`TOPBAR_PAD_LEFT` 是左栏展开时的缩进，不适用于此）。
pub(crate) const RAIL_HEADER_PAD: f32 = 12.;

/// 侧栏宽度弹簧：临界阻尼（不过冲），固有频率按原 260ms 过渡折算。
const RAIL_SPRING: SpringConfig = SpringConfig::new(576., 48., 1.);

/// 侧栏底色基准：Quiet 的 `#EFF0F1`。
///
/// 主题自带的 `sidebar` token 只比窗口背景浅 5 个色阶，半透明混合后几乎看不出变化
/// （实测 40% / 72% / 100% 三档只差 3 个色阶），不透明度设置项等于没有。
/// 亮色下改用 Quiet 基准色后三档跨度约 10 个色阶；暗色沿用主题 token（本来就够深）。
pub(crate) fn rail_base(cx: &GpuiApp) -> Hsla {
    match cx.theme().mode {
        ThemeMode::Dark => cx.theme().sidebar,
        _ => Hsla::from(rgb(0xEFF0F1)),
    }
}

/// 左栏底色与右边框色（`alpha` 为不透明度 0..1）。两个调用方都在构造元素之前取一次，
/// 避免把 `&App` 与 `&mut Context` 的借用同时塞进一次调用。
pub(crate) fn rail_colors(cx: &GpuiApp, alpha: f32) -> (Hsla, Hsla) {
    (rail_base(cx).alpha(alpha), cx.theme().border.alpha(alpha))
}

/// 左栏收放走哪条路径：由「让位会不会改正文宽度」决定（Q-020）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RailMotion {
    /// 让位**不改**正文宽度（单栏视图 + 档位有上限 + 窗口够宽）：占位与面板共用同一个弹簧，
    /// 两边逐帧同步，展开时中间不会出现空档。
    Synced,
    /// 让位**会**重排正文（分栏 / 逐段对照 / 全宽档 / 窄窗）：占位只能一次到位，否则每帧全文重排
    /// （见 [`rail_spacer`] 的说明）；此时让左栏底色与右边框先到位、行内容按弹簧宽度滑入，
    /// 于是看不到「右栏已让位、左栏还没到」的那条未绘制带子。
    Yielding,
}

/// 左栏在布局里占的位置。
///
/// 为什么默认不做逐帧动画：正文（预览是 `TextView`）的滚动列表在宽度变化时会重新测量**全部**块
/// （`ListState::measure_all`）。宽度若逐帧变化，6.7k 行的文档每帧就要全文重排一次
/// （实测 release 52ms/帧、debug 425ms/帧）——这不是渲染问题，是布局 API 的复杂度问题。
/// 所以只有 [`RailMotion::Synced`]（让位不影响正文宽度）才让它跟弹簧，
/// 其余情形一次让位（[`RailMotion::Yielding`]，由 [`rail_panel`] 补上底色避免空档）。
pub(crate) fn rail_spacer(id: &'static str, open: bool, motion: RailMotion) -> AnyElement {
    let target = px(if open { SIDEBAR_WIDTH } else { 0. });
    match motion {
        RailMotion::Synced => div()
            .flex_none()
            .h_full()
            .with_spring(
                SharedString::from(id),
                SpringAnimation::new(RAIL_SPRING).to(target),
                |bar, width| bar.w(width),
            )
            .into_any_element(),
        RailMotion::Yielding => div().flex_none().h_full().w(target).into_any_element(),
    }
}

/// 左栏本体：绝对定位贴在窗口左侧，宽度弹簧收放（0 ↔ 280）+ 半透明底色 + 右边框，
/// **主页侧栏与设置页导航共用**。
///
/// 它是浮层而不是布局参与者，所以宽度动画不会带动正文重排。
/// [`RailMotion::Synced`] 时底色随宽度一起动（占位也在动，二者严丝合缝）；
/// [`RailMotion::Yielding`] 时占位已经到位，底色必须**先铺满**、只让行内容滑入——
/// 否则面板宽度落后于占位，中间那条带子会露出未绘制的窗口背景（P-018 坑 4）。
pub(crate) fn rail_panel(
    id: &'static str,
    open: bool,
    motion: RailMotion,
    bg: Hsla,
    border: Hsla,
    inner: AnyElement,
) -> AnyElement {
    let target = px(if open { SIDEBAR_WIDTH } else { 0. });
    match motion {
        RailMotion::Synced => div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .overflow_hidden()
            .bg(bg)
            .border_r_1()
            .border_color(border)
            .with_spring(
                SharedString::from(id),
                SpringAnimation::new(RAIL_SPRING).to(target),
                |panel, width| panel.w(width),
            )
            .child(inner)
            .into_any_element(),
        RailMotion::Yielding => div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .overflow_hidden()
            // 底色与边框一次到位：占位已经让开，这一层必须立刻补上宽度。
            .w(target)
            .bg(bg)
            .border_r_1()
            .border_color(border)
            .child(
                div()
                    .h_full()
                    .overflow_hidden()
                    .with_spring(
                        id_row_layer(id),
                        SpringAnimation::new(RAIL_SPRING).to(target),
                        |layer, width| layer.w(width),
                    )
                    // 行内容固定 280 宽：裁剪层变窄时内容被裁掉右侧，观感是「从左边滑出」。
                    .child(div().h_full().w(px(SIDEBAR_WIDTH)).child(inner)),
            )
            .into_any_element(),
    }
}

/// 行内容裁剪层的动画 id：与底层面板分开，两个弹簧互不干扰。
fn id_row_layer(id: &'static str) -> SharedString {
    SharedString::from(format!("{id}-rows"))
}

impl App {
    /// 左栏收放走哪条路径（Q-020）：只有「让位不改变正文宽度」时才让占位跟弹簧。
    ///
    /// 判据三条同时成立：单栏视图（预览 / 仅译文 / 仅原文）、档位有上限、
    /// 窗口宽度减掉左栏仍大于该上限。满足时收放前后正文列宽完全相同，
    /// 逐帧改占位也不会让预览重新测量（P-018 坑 1），于是两边能真同步。
    pub(crate) fn rail_motion(&self, window: &Window) -> RailMotion {
        let single_column = self.layout == Layout::Preview
            && !(self.translation_on && self.translation_mode == TranslationMode::SideBySide);
        match (
            single_column,
            crate::body_width::column_max(self.config.body_width),
        ) {
            (true, Some(cap)) if window.viewport_size().width > px(SIDEBAR_WIDTH + cap) => {
                RailMotion::Synced
            }
            _ => RailMotion::Yielding,
        }
    }
}
