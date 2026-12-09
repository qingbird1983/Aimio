//! 左栏（侧栏 / 设置导航）的共用外框与几何：宽度、内边距、弹簧、底色与收放路径。
//!
//! 主页侧栏与设置页导航共用这一份实现——「隐藏」只有一种表达（宽度收到 0，元素仍在），
//! 两页因此不会各长一套动效（Q-017 决策）。收放走哪条路径见 [`RailMotion`]（Q-020）。
//! 主页侧栏的宽度可拖拽调整（Q-022），设置页左栏仍固定 [`SIDEBAR_WIDTH`]。

use aimio_config::{BODY_WIDTH_MIN, SIDEBAR_WIDTH_MAX};
use gpui_kit::AppContext as _;
use gpui_kit::component::{ActiveTheme as _, ThemeMode, resizable::resize_handle};
use gpui_kit::gpui::{
    AnimationExt as _, AnyElement, App as GpuiApp, Axis, Context, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Render, SharedString,
    SpringAnimation, SpringConfig, Styled as _, Window, div, px, rgb, size,
};

use crate::app::App;
use crate::panes::{Layout, TranslationMode};

/// 侧栏默认宽度（Quiet 基准：280）。设置页左栏恒用这个值，页面上不提供拖拽。
pub(crate) const SIDEBAR_WIDTH: f32 = 280.;

/// 侧栏左右内边距，以及高亮块内文字的左内缩。
pub(crate) const RAIL_PAD: f32 = 14.;
pub(crate) const RAIL_TOP_HEIGHT: f32 = 48.;
/// 左栏收起后，各页顶栏第一个图标距窗口左沿的距离。
///
/// 文档页顶栏与设置页顶栏都从这里取：收起左栏时两个页面的展开图标必须落在同一位置，
/// 否则切页时按钮会横向跳 16px（`TOPBAR_PAD_LEFT` 是左栏展开时的缩进，不适用于此）。
pub(crate) const RAIL_HEADER_PAD: f32 = 12.;

/// 侧栏宽度弹簧：临界阻尼（不过冲），固有频率按原 260ms 过渡折算。
pub(crate) const RAIL_SPRING: SpringConfig = SpringConfig::new(576., 48., 1.);

/// 拖完侧栏后静置多久落盘：手停下来的那一瞬就是「松手」，不必等 `mouse_up`。
const RAIL_SAVE_IDLE: std::time::Duration = std::time::Duration::from_millis(350);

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
    /// 正在拖拽侧栏边缘：占位、面板与行内容全部直接跟手到位，不走弹簧动画，
    /// 避免发丝线先跑、侧栏与页面滞后追赶。
    Direct,
}

/// 左栏在布局里占的位置。
///
/// 为什么默认不做逐帧动画：正文（预览是 `TextView`）的滚动列表在宽度变化时会重新测量**全部**块
/// （`ListState::measure_all`）。宽度若逐帧变化，6.7k 行的文档每帧就要全文重排一次
/// （实测 release 52ms/帧、debug 425ms/帧）——这不是渲染问题，是布局 API 的复杂度问题。
/// 所以只有 [`RailMotion::Synced`]（让位不影响正文宽度）才让它跟弹簧，
/// 其余情形一次让位（[`RailMotion::Yielding`]，由 [`rail_panel`] 补上底色避免空档）。
pub(crate) fn rail_spacer(
    id: &'static str,
    open: bool,
    motion: RailMotion,
    width: f32,
) -> AnyElement {
    let target = px(if open { width } else { 0. });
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
        RailMotion::Yielding | RailMotion::Direct => {
            div().flex_none().h_full().w(target).into_any_element()
        }
    }
}

/// 左栏本体：绝对定位贴在窗口左侧，宽度弹簧收放（0 ↔ `width`）+ 半透明底色 + 右边框，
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
    width: f32,
    bg: Hsla,
    border: Hsla,
    inner: AnyElement,
) -> AnyElement {
    let target = px(if open { width } else { 0. });
    // 两种动效共用同一棵子树（同 id 路径）：窗口跨过「让位会不会重排正文」的阈值时，
    // 文件树/设置导航不会被重新挂载，避免那一帧闪一下。
    let panel = div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .overflow_hidden()
        .bg(bg)
        .border_r_1()
        .border_color(border);
    // 行内容固定为当前栏宽：裁剪层变窄时内容被裁掉右侧，观感是「从左边滑出」。
    let rows = div().h_full().w(px(width)).child(inner);
    match motion {
        RailMotion::Synced => panel
            .with_spring(
                id,
                SpringAnimation::new(RAIL_SPRING).to(target),
                |panel, width| panel.w(width),
            )
            .child(
                div()
                    .id(id_row_layer(id))
                    .h_full()
                    .overflow_hidden()
                    .w(target)
                    .child(rows),
            )
            .into_any_element(),
        RailMotion::Yielding => panel
            .id(id)
            .w(target)
            .child(
                div()
                    .h_full()
                    .overflow_hidden()
                    .with_spring(
                        id_row_layer(id),
                        SpringAnimation::new(RAIL_SPRING).to(target),
                        |layer, width| layer.w(width),
                    )
                    .child(rows),
            )
            .into_any_element(),
        RailMotion::Direct => panel
            .id(id)
            .w(target)
            .child(
                div()
                    .id(id_row_layer(id))
                    .h_full()
                    .overflow_hidden()
                    .w(target)
                    .child(rows),
            )
            .into_any_element(),
    }
}

/// 行内容裁剪层的动画 id：与底层面板分开，两个弹簧互不干扰。
fn id_row_layer(id: &'static str) -> SharedString {
    SharedString::from(format!("{id}-rows"))
}

/// 侧栏拖拽的载荷类型。
///
/// 只用它给拖拽「贴类型标签」：gpui 靠载荷类型区分不同拖拽，落点（`on_drag_move`）据此认领。
/// 载荷本身不携带数据——按下位置与起始栏宽记在 `App::rail_drag`（见 [`App::drag_rail_to`]）：
/// `on_drag` 构造器拿到的指针偏移只喂给拖拽预览，落点读到的是渲染时那份原始载荷，改不了。
#[derive(Clone, Copy)]
pub(crate) struct RailDrag;

impl Render for RailDrag {
    /// 空实现：拖拽期间 gpui 会把它当「跟着指针的预览」渲染一次，这里什么都不画。
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// 侧栏右边缘的拖拽把手：与分栏分隔条同一个把手（`resizable::resize_handle`）。
///
/// 外观不必自己画——设计系统的渲染器就是「一条发丝线 + 悬停时冒出的小胶囊」，
/// 胶囊随 Idle → 悬停 → 按住 → 拖拽逐档变长变实，过渡也由它做（Q-022）。
/// 命中带、光标与这套状态机都在把手内部；这里只负责把它摆到边界上。
///
/// 摆在侧栏**外侧**：把手横跨边界（默认跨骑，不 `inside`），一半压在侧栏里、
/// 一半探到正文那边。压在侧栏里的那半会被滚动条吃掉（滚动条 deferred 绘制、
/// 悬停即浮现），探出去的那半才是真能按下的地方——所以整只把手跟着栏宽走，
/// 而不是塞进侧栏内部。
///
/// 上面再盖一层**不遮挡**的透明探测层：把手带自己遮挡（`occlude`），祖先的
/// 按下监听在按下点判定 `is_hovered` 为假，收不到按下；而这层在把手之上且不
/// 遮挡别人，自己收得到，把手也不受影响——于是按下位置（见 [`App::begin_rail_drag`]）
/// 就是真正的按下位置，不差一个拖拽阈值。
pub(crate) fn rail_edge(width: f32, cx: &mut Context<App>) -> AnyElement {
    // 把手带自己按「左沿 -4、宽 9」跨骑在容器上，所以容器左沿放到边框右一像素，
    // 带子就正好横跨边界：线压在侧栏右边框上，内外各探出 4px。
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(width - 1.))
        .w(px(9.))
        .child(
            resize_handle::<RailDrag, RailDrag>("rail-edge", Axis::Horizontal)
                .on_drag(RailDrag, |_, _, _, cx| cx.new(|_| RailDrag)),
        )
        // 探测层在把手之后：不遮挡（把手照样 hover、照样启动拖拽），自己却拿得到按下。
        .child(div().absolute().inset_0().on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.begin_rail_drag(f32::from(event.position.x), cx);
            }),
        ))
        .into_any_element()
}

/// 把「拖了多少」换算成侧栏宽度：起点宽度 + 位移，再按两条上限与一条下限收一次。
///
/// - 静态范围 240..=800（`aimio-config`）：窄于 240 文件名只剩省略号，宽于 800 挤正文；
/// - 正文保底 540：侧栏是浮层，宽度直接决定正文起点，不设这条保底就能把正文挤到零宽。
pub(crate) fn rail_width_for(start: f32, delta: f32, viewport: f32) -> u32 {
    let room = viewport - BODY_WIDTH_MIN as f32;
    let requested = (start + delta)
        .min(SIDEBAR_WIDTH_MAX as f32)
        .min(room)
        .max(aimio_config::SIDEBAR_WIDTH_MIN as f32);
    requested.round() as u32
}

impl App {
    /// 侧栏当前宽度（像素）：配置值按静态范围收一次，界面不会因为手改配置而破相。
    pub(crate) fn rail_width(&self) -> f32 {
        aimio_config::clamp_sidebar_width(self.config.sidebar_width) as f32
    }

    /// 侧栏要占的窗口宽度：正文保底（窗口最小宽 480）+ 当前左栏宽度。
    /// 默认 280 → 760，与 quiet-md 的「文档区 480 + 侧栏 280」同口径；
    /// 左栏拖宽后阈值随之变大，不会把正文压到 480 以下。
    pub(crate) fn sidebar_need(&self) -> f32 {
        self.rail_width() + crate::boot::WINDOW_MIN_WIDTH
    }

    /// 侧栏当前是否显示：用户没收起，窗口不是窄到放不下，且没被窄窗自动收起。
    pub(crate) fn sidebar_visible(&self, window: &Window) -> bool {
        self.sidebar_open
            && !self.sidebar_auto_hidden
            && window.viewport_size().width >= px(self.sidebar_need())
    }

    /// 窄窗自动收起带 40px 滞回：need 以下收起，need + 40 以上才恢复，
    /// 避免阈值附近反复收放。
    pub(crate) fn sync_sidebar_auto_hide(&mut self, window: &Window) {
        let width = f32::from(window.viewport_size().width);
        let need = self.sidebar_need();
        if width < need {
            self.sidebar_auto_hidden = true;
        } else if width > need + 40. {
            self.sidebar_auto_hidden = false;
        }
    }

    /// 展开侧栏：窗口窄到正文会小于最小宽时，先把窗口向右加宽（左栏 + 480），
    /// 而不是把正文压扁；同时清掉窄窗自动收起标记（否则点了也看不见侧栏）。
    pub(crate) fn open_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_open = true;
        self.sidebar_auto_hidden = false;
        let need = self.sidebar_need();
        let current = window.viewport_size();
        if !window.is_fullscreen() && f32::from(current.width) < need - 0.5 {
            window.resize(size(px(need), current.height));
        }
        cx.notify();
    }

    /// 快捷键切换侧栏：可见就收起，否则展开（窄窗会自动加宽窗口）。
    pub(crate) fn toggle_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_visible(window) {
            self.sidebar_open = false;
            cx.notify();
        } else {
            self.open_sidebar(window, cx);
        }
    }

    /// 拖到横坐标 `x`：宽度 = 起点宽度 + 位移，再按「正文保底」与静态范围收一次。
    ///
    /// 起点记在 `self.rail_drag`（[`rail_edge`] 的探测层在按下时报给
    /// [`App::begin_rail_drag`]）；万一探测层没接住，这里也会兜底记一次，
    /// 误差只差一个拖拽阈值（几像素）。
    ///
    /// 上限除了 800 还有「窗口宽 − 正文保底」：侧栏是浮层，宽度直接决定正文起点，
    /// 不设这条保底就能把正文挤到零宽。拖动期间不写盘（每帧写文件没有意义）：
    /// 静置 350ms 才落盘——松手那一下不一定能收到（可能落在窗口外，或被拖拽机制吃掉），
    /// 所以不靠 `mouse_up`，靠「最后一次移动之后停下来了」。
    pub(crate) fn drag_rail_to(&mut self, x: f32, window: &Window, cx: &mut Context<Self>) {
        let (origin, start) = match self.rail_drag {
            Some(anchor) => anchor,
            None => {
                let width = self.rail_width();
                self.rail_drag = Some((x, width));
                (x, width)
            }
        };
        let width = rail_width_for(start, x - origin, window.viewport_size().width.into());
        if width != self.config.sidebar_width {
            self.config.sidebar_width = width;
            cx.notify();
        }
        // 换掉待落盘的任务即取消上一个（drop 取消），停手 350ms 后才真正写文件。
        self.rail_save_task = None;
        self.rail_save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(RAIL_SAVE_IDLE).await;
            this.update(cx, |this, cx| this.finish_rail_drag(cx)).ok();
        }));
    }

    /// 按下把手：记下「按下位置 + 此刻的栏宽」。之后的每次移动都按这个锚点换算宽度。
    pub(crate) fn begin_rail_drag(&mut self, x: f32, cx: &mut Context<Self>) {
        self.rail_drag = Some((x, self.rail_width()));
        cx.notify();
    }

    /// 松手：结束拖拽并把宽度写回配置。
    pub(crate) fn finish_rail_drag(&mut self, cx: &mut Context<Self>) {
        if self.rail_drag.take().is_some() {
            self.save_config(cx);
        }
    }

    /// 左栏收放走哪条路径（Q-020）：只有「让位不改变正文宽度」时才让占位跟弹簧。
    ///
    /// 判据三条同时成立：单栏视图（预览 / 仅译文 / 仅原文）、档位有上限、
    /// 窗口宽度减掉左栏仍大于该上限。满足时收放前后正文列宽完全相同，
    /// 逐帧改占位也不会让预览重新测量（P-018 坑 1），于是两边能真同步。
    pub(crate) fn rail_motion(&self, window: &Window) -> RailMotion {
        if self.rail_drag.is_some() {
            return RailMotion::Direct;
        }
        let single_column = self.layout == Layout::Preview
            && !(self.translation_on && self.translation_mode == TranslationMode::SideBySide);
        match (
            single_column,
            crate::body_width::column_max(self.config.body_width),
        ) {
            (true, Some(cap)) if window.viewport_size().width > px(self.rail_width() + cap) => {
                RailMotion::Synced
            }
            _ => RailMotion::Yielding,
        }
    }

    /// 宫格永远一次让位（P-027）：行几何按 `rail_width()` 目标值算，弹簧中间帧的占位
    /// 比目标窄，行会比容器宽、右侧被裁掉一竖条；宫格重排是 canvas 卡片，没有
    /// 预览页全文重排的代价，不必换中间态。
    pub(crate) fn rail_motion_for_view(&self, gallery: bool, window: &Window) -> RailMotion {
        if gallery {
            RailMotion::Yielding
        } else {
            self.rail_motion(window)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::rail_width_for;

    #[test]
    fn drag_follows_the_pointer_within_range() {
        // 正常拖动：起点宽度 + 位移，按像素取整。
        assert_eq!(rail_width_for(280., 100.3, 1416.), 380);
        assert_eq!(rail_width_for(280., -40., 1416.), 240);
    }

    #[test]
    fn drag_stops_at_the_static_range() {
        // 往右拖到底：800 是静态上限（Quiet 基准）。
        assert_eq!(rail_width_for(280., 5000., 2400.), 800);
        // 往左拖到底：240 是下限，再窄文件名就只剩省略号。
        assert_eq!(rail_width_for(280., -5000., 2400.), 240);
    }

    #[test]
    fn drag_keeps_the_body_above_its_floor() {
        // 窗口只有 1100：正文保底 540 → 侧栏最多 560，比静态上限更早生效。
        assert_eq!(rail_width_for(280., 5000., 1100.), 560);
        // 已在这一档时，往左拖仍然正常工作。
        assert_eq!(rail_width_for(560., -100., 1100.), 460);
        // 窗口窄于「下限 + 保底」时，下限优先——侧栏不能无限缩。
        assert_eq!(rail_width_for(280., 5000., 700.), 240);
    }
}
