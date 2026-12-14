//! 进出转场([gallery-cards §7](docs/design/ui/gallery-cards.md)):离屏快照 + 双位图合成。
//!
//! 链路(§7.1):导航控件的**按下**登记意图 → 下一帧帧首离屏渲染当前宫格页(此刻主区
//! 还是旧画面)为旧画面 → 导航发生后第一帧首再渲染新画面 → 动画期间主区只画两张位图
//! (旧画面围绕锚点缩放淡出、新画面围绕锚点缩放淡入)→ 结束切回真实元素树。
//! 与 plinth 的转场同构(双像素快照合成);快照不可得或快速连点导致导航先行时,
//! 自动降级为「只有新画面进场」,再不行则硬切(不阻塞导航)。
//!
//! 快照实现采用「窄状态克隆」:cpui 的 `App: 'static` 约束不允许借用 App 做离屏渲染,
//! 帧首(&mut App 独占)把卡片数据克隆进全局槽,零字段的一次性 App 用与真实页同一条
//! [`crate::gallery::render_grid`] 管线画进 Offscreen(drag_out 的 Chip 是同款机制)。

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use cpui::{Bitmap, Context, Offscreen, Ui};

use crate::app::App;
use crate::ui::motion::{ENTER_SECONDS, EXIT_SECONDS, SWITCH_SECONDS, spring_curve};

/// 转场方向(§7.2):进子目录 / 返回上级 / 平级跳转。
///
/// Switch 目前没有 press 观测点(侧栏树行在 cpui tree 组件内部,press 不可达),
/// 工作区切换走硬切;变体保留 = 规格完备,接入点出现即用。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)]
pub(crate) enum Dir {
    Enter,
    Exit,
    Switch,
}

impl Dir {
    /// 时长:Enter 360ms / Exit 340ms / Switch 280ms(§7.2,以 plinth 实测为准)。
    fn seconds(self) -> f32 {
        match self {
            Dir::Enter => ENTER_SECONDS,
            Dir::Exit => EXIT_SECONDS,
            Dir::Switch => SWITCH_SECONDS,
        }
    }
}

/// 转场目标:宫格页(双位图)或文档阅读页(只旧画面淡出,新页真实渲染)。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Target {
    Gallery,
    Document,
}

/// 一次导航意图:按下期间每帧登记,快照在下一帧帧首捕获。
pub(crate) struct NavIntent {
    pub(crate) dir: Dir,
    /// 锚点(窗口逻辑坐标):Enter = 被点卡中心,其余 = 主区中心(§7.2)。
    pub(crate) anchor: (f32, f32),
    /// 登记时的宫格栈顶:捕获前若导航已先行(快速点击)则放弃快照。
    pub(crate) stack_top: PathBuf,
    /// 转场目标:宫格内导航 or 打开文档阅读页。
    pub(crate) target: Target,
}

/// 一次转场:old 在 press 后帧首捕获,new 在导航后第一帧首捕获,齐了才起表。
pub(crate) struct Transition {
    pub(crate) dir: Dir,
    pub(crate) target: Target,
    pub(crate) anchor: (f32, f32),
    /// 旧画面(导航前宫格页);快照不可得 = None(新画面单向进场)。
    pub(crate) old: Option<Bitmap>,
    /// 新画面(导航后宫格页)。
    pub(crate) new: Option<Bitmap>,
    /// 起表时刻(帧时钟 [`Ui::elapsed`];None = 还在捕获)。用帧时钟而不是
    /// `Instant::now()`:捕获与渲染的真实耗时(离屏渲染几十 ms)会把 progress
    /// 顶过 1,动画整段跳过——harness 与实机都因此"看不到动画"。
    pub(crate) start: Option<Duration>,
    /// 主区矩形(逻辑:x, y, w, h;侧栏之外、顶栏之下)。
    pub(crate) main: (f32, f32, f32, f32),
}

/// 全部转场状态(挂 App)。
#[derive(Default)]
pub(crate) struct State {
    /// 按下登记的意图(下一帧帧首捕获旧画面)。
    pub(crate) intent: Option<NavIntent>,
    /// 已捕获旧画面、等导航发生后的新画面。
    pub(crate) armed: Option<Transition>,
    /// 动画运行中(主区渲染位图合成)。
    pub(crate) running: Option<Transition>,
    /// 本帧的层绘制计划(App::paint 按 tag 直通渲染器画像素;
    /// ui.image 的元素路径在转场帧不渲染,custom_area + paint 实测可行)。
    pub(crate) paint_plans: Vec<PaintPlan>,
}

/// 转场层的绘制计划(位置由 custom_area 的元素承载,这里只剩内容与透明度)。
pub(crate) struct PaintPlan {
    pub(crate) bitmap: Bitmap,
    pub(crate) opacity: f32,
}

/// custom_area 的 tag 前缀(低 16 位 = 计划序号)。
pub(crate) const PAINT_TAG_PREFIX: u32 = 0x5452_0000;

/// 第 `index` 号计划对应的 custom_area tag。
pub(crate) fn paint_tag(index: usize) -> u32 {
    PAINT_TAG_PREFIX | index as u32
}

/// 帧首驱动(App::ui 开头调用):意图按帧兑现捕获旧画面;运行中的转场补捕获新画面。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
    // reduce_motion:转场直接到终态——不捕获快照、不播动画(关动效时也清掉在途状态)。
    if app.config.reduce_motion {
        app.transition.intent = None;
        app.transition.armed = None;
        app.transition.running = None;
        return;
    }
    // 1) 意图按帧兑现:press 持续期间每帧都在;断流(移开 / 释放未点击)则作废 armed。
    // 顺序取值避免借用纠缠:先拿意图与栈顶,再借 app.transition。
    let intent = app.transition.intent.take();
    let still_on_page = current_top(app).as_ref() == intent.as_ref().map(|i| &i.stack_top);
    let armed_empty = app.transition.armed.is_none() && app.transition.running.is_none();
    match intent {
        Some(intent) if armed_empty && still_on_page => {
            let main = main_rect(app, ui);
            let old = capture(app, ui, main);
            crate::gallery::debug_log(&format!("poll: intent captured old={}", old.is_some()));
            if old.is_some() {
                app.transition.armed = Some(Transition {
                    dir: intent.dir,
                    target: intent.target,
                    anchor: intent.anchor,
                    old,
                    new: None,
                    start: None,
                    main,
                });
            }
        }
        Some(_) => {}
        None => {
            if app.transition.running.is_none() && app.transition.armed.is_some() {
                crate::gallery::debug_log("poll: armed dropped (intent stream broke)");
                app.transition.armed = None;
            }
        }
    }
    // 2) 运行中的转场补捕获新画面(导航已发生:栈已变,此刻主区就是新画面)。
    let gallery_running = app
        .transition
        .running
        .as_ref()
        .is_some_and(|t| t.target == Target::Gallery);
    let need_new = gallery_running
        && app
            .transition
            .running
            .as_ref()
            .is_some_and(|t| t.new.is_none() && t.start.is_none());
    if need_new {
        let main = app.transition.running.as_ref().map(|t| t.main).unwrap();
        let new = capture(app, ui, main);
        crate::gallery::debug_log(&format!("poll: captured new={}", new.is_some()));
        if let Some(t) = &mut app.transition.running {
            t.new = new;
            t.start = Some(ui.elapsed());
        }
    }
    // 文档转场没有新画面:起表让旧宫格淡出,阅读页由真实元素树直接渲染。
    if let Some(t) = &mut app.transition.running
        && t.target == Target::Document
        && t.start.is_none()
    {
        t.start = Some(ui.elapsed());
    }
}

/// 登记导航意图(按下期间每帧登记;同一意图幂等,换了目标则作废旧快照)。
pub(crate) fn press(app: &mut App, dir: Dir, anchor: (f32, f32), target: Target) {
    if app.config.reduce_motion {
        return;
    }
    if let Some(top) = current_top(app) {
        // 同一意图 = 方向 + 栈顶;锚点不参与比较:布局 pass 间的亚像素校准会让
        // rect 逐帧微漂,按锚点比较会把 armed 逐帧作废重捕获(离屏渲染 ×N)。
        let same = app.transition.intent.as_ref().is_some_and(|intent| {
            intent.dir == dir && intent.stack_top == top && intent.target == target
        });
        if !same {
            app.transition.armed = None;
        }
        app.transition.intent = Some(NavIntent {
            dir,
            anchor,
            stack_top: top,
            target,
        });
    }
}

/// 导航发生时调用(宫格栈变化的每个入口):armed 转入运行;快速连点时
/// 运行中转场的新画面接棒为旧画面(旧快照替换、从头起算;§7.1)。
pub(crate) fn start(app: &mut App) {
    if app.config.reduce_motion {
        app.transition.intent = None;
        app.transition.armed = None;
        app.transition.running = None;
        return;
    }
    if app.transition.running.is_none()
        && let Some(armed) = app.transition.armed.take()
    {
        crate::gallery::debug_log("start: armed -> running");
        app.transition.running = Some(armed);
        return;
    }
    if let Some(running) = app.transition.running.as_mut()
        && let Some(new) = running.new.take()
    {
        crate::gallery::debug_log("start: rapid click, new becomes old");
        let (dir, target, anchor, main) =
            (running.dir, running.target, running.anchor, running.main);
        app.transition.running = Some(Transition {
            dir,
            target,
            anchor,
            old: Some(new),
            new: None,
            start: None,
            main,
        });
    }
}

/// 转场运行中:主区跳过真实元素树(main_column 判定;位图层由
/// [`render_over`] 在 root 层绘制——absolute 层在 root 直接子处渲染可靠,
/// 深嵌套的 main_column 内同样声明却不渲染(探针同构可渲染,真 App 不行)。
pub(crate) fn render_active(app: &mut App) -> bool {
    app.transition
        .running
        .as_ref()
        .is_some_and(|t| t.target == Target::Gallery)
}

/// 在 root 层绘制转场的位图合成(root 的 children 尾部调用):计算进度、
/// 请求下一帧、画新旧两画面、结束时清掉 running。
pub(crate) fn render_over(app: &mut App, ui: &mut Ui<'_>) {
    if app.config.reduce_motion {
        app.transition.running = None;
        return;
    }
    if app.transition.running.is_none() {
        return;
    }
    let now = ui.elapsed();
    let progress = app
        .transition
        .running
        .as_ref()
        .map(|t| {
            t.start
                .map(|start| now.saturating_sub(start).as_secs_f32() / t.dir.seconds())
                .unwrap_or(0.)
                .min(1.0)
        })
        .unwrap_or(0.);
    if progress >= 1.0 {
        app.transition.running = None;
        return;
    }
    ui.request_repaint();

    let (dir, anchor, main, old, new) = {
        let t = app.transition.running.as_ref().expect("checked above");
        (t.dir, t.anchor, t.main, t.old.clone(), t.new.clone())
    };
    let plans = &mut app.transition.paint_plans;
    plans.clear();

    // 主区底色:双位图转场期间主区跳过真实元素树,位图淡出的瞬间底下露出的应是主题
    // 背景,而不是窗口清屏色(白)——否则每次转场都是一记快门白闪。
    // 文档转场主区有真实阅读页,不能铺背景盖住。
    if new.is_some() {
        let (mx, my, mw, mh) = main;
        let background = ui.theme().background;
        ui.column()
            .absolute()
            .left(mx)
            .top(my)
            .w(mw)
            .h(mh)
            .bg(background)
            .children(|_| {});
    }

    // 旧画面:36% 内淡出(ease_out_cubic 作用于全程,36% 后整层移除;§7.2)。
    let had_old = old.is_some();
    if let Some(old) = old
        && progress < 0.36
    {
        let ease = 1. - (1. - progress).powi(3);
        let scale = match dir {
            Dir::Enter => 1. + 0.14 * ease,
            Dir::Exit => 1. - 0.12 * ease,
            Dir::Switch => 1. - 0.03 * ease,
        };
        declare_layer(
            ui,
            plans,
            old,
            main,
            anchor,
            scale,
            0.,
            1. - progress / 0.36,
            0.,
        );
    }
    // 新画面:临界阻尼曲线(ω = 7.5);透明度错峰淡入(§7.2)。
    if let Some(new) = new {
        let s = spring_curve(progress, 7.5);
        let opacity = if had_old {
            stage(progress, 0.10, 0.44)
        } else {
            stage(progress, 0., 0.40)
        };
        let (scale, radius, dy) = match dir {
            Dir::Enter => (0.90 + 0.10 * s, 16. * (1. - s), 0.),
            Dir::Exit => (1.09 - 0.09 * s, 0., 0.),
            Dir::Switch => (0.96 + 0.04 * s, 10. * (1. - s), 14. * (1. - s)),
        };
        declare_layer(ui, plans, new, main, anchor, scale, dy, opacity, radius);
    }
}

/// 声明一层转场画面:absolute 容器给位置与圆角裁剪,层内 `custom_area` 的绘制
/// 交 [`crate::App::paint`] 直通渲染器(按 [`PAINT_TAG_PREFIX`] 前缀分发)。
#[allow(clippy::too_many_arguments)]
fn declare_layer(
    ui: &mut Ui<'_>,
    plans: &mut Vec<PaintPlan>,
    bitmap: Bitmap,
    main: (f32, f32, f32, f32),
    anchor: (f32, f32),
    scale: f32,
    dy: f32,
    opacity: f32,
    radius: f32,
) {
    let (mx, my, mw, mh) = main;
    let (ax, ay) = anchor;
    // 锚点在缩放前后位置不变:p' = a + (p − a) × scale。
    let left = ax - (ax - mx) * scale;
    let top = ay - (ay - my) * scale + dy;
    let (w, h) = (mw * scale, mh * scale);
    if opacity <= 0.0 {
        return;
    }
    let index = plans.len();
    plans.push(PaintPlan { bitmap, opacity });
    ui.column()
        .absolute()
        .left(left)
        .top(top)
        .w(w)
        .h(h)
        .overflow_hidden()
        .rounded(radius)
        .children(|ui| {
            ui.custom_area(paint_tag(index), w, h);
        });
}

/// 主区矩形(逻辑):侧栏之外、顶栏之下。
fn main_rect(app: &App, ui: &Ui<'_>) -> (f32, f32, f32, f32) {
    let (width, height) = ui.window_size();
    let rail = if app.sidebar_visible(width) {
        app.sidebar_width
    } else {
        0.
    };
    (
        rail,
        crate::shell::title_bar::BAR_HEIGHT,
        width - rail,
        height - crate::shell::title_bar::BAR_HEIGHT,
    )
}

/// 当前宫格栈顶(导航 = 栈顶变化)。
fn current_top(app: &App) -> Option<PathBuf> {
    app.gallery_stack.last().cloned()
}

/// 离屏渲染当前宫格页(窄状态克隆,§7.1),转 RGBA 位图。
fn capture(app: &mut App, ui: &Ui<'_>, main: (f32, f32, f32, f32)) -> Option<Bitmap> {
    let (mw, mh) = (main.2, main.3);
    let scale = ui.scale_factor();
    if mw <= 0. || mh <= 0. {
        return None;
    }
    let mut target = Offscreen::new(mw, mh, scale).ok()?;
    let mut ctx = Context::new(ui.theme());
    // 渲染两帧让文本测量/布局稳定(首帧 rect 未定),但 SnapshotApp 每帧 take 一次槽:
    // 第一帧就把状态取空,第二帧渲染的是纯白背景——snapshot 取最后一帧,位图整张白。
    // 填一次槽(离屏 Context 首帧 relayout 多 pass,SnapshotApp 按 clone 读取,
    // 不消耗槽;此前 take 式读取让最后一 pass 拿到空,快照整张白)。
    *SNAPSHOT.lock().ok()? = Some(crate::gallery::data::snapshot_state(app, mw));
    ctx.frame(&mut target, &mut SnapshotApp);
    ctx.frame(&mut target, &mut SnapshotApp);
    *SNAPSHOT.lock().ok()? = None;
    let shot = target.snapshot();
    let count = (shot.width as usize) * (shot.height as usize);
    let mut rgba = Vec::with_capacity(count * 4);
    for &pixel in &shot.pixels[..count] {
        // 快照像素 = (A<<24)|(R<<16)|(G<<8)|B(ADR-0002 管线)。
        rgba.push((pixel >> 16) as u8);
        rgba.push((pixel >> 8) as u8);
        rgba.push(pixel as u8);
        rgba.push((pixel >> 24) as u8);
    }
    Bitmap::from_rgba(shot.width, shot.height, rgba)
}

/// 快照渲染的状态槽(帧首写入,离屏渲染帧内取走;不跨帧持有锁)。
static SNAPSHOT: Mutex<Option<crate::gallery::data::SnapshotState>> = Mutex::new(None);

/// 离屏渲染用的一次性 App:零字段('static 约束),状态来自全局槽。
struct SnapshotApp;

impl cpui::App for SnapshotApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        // 顶层铺主题底色(Offscreen 的 clear 色固定白,暗色主题靠这层盖住)。
        ui.column()
            .w_fill()
            .h_fill()
            .bg(theme.background)
            .children(|ui| {
                let state = SNAPSHOT.lock().ok().and_then(|slot| slot.clone());
                match &state {
                    Some(state) => crate::gallery::debug_log(&format!(
                        "snapshot: cards={} body={:.0}",
                        state.cards.len(),
                        state.body
                    )),
                    None => crate::gallery::debug_log("snapshot: EMPTY STATE"),
                }
                if let Some(state) = state {
                    crate::gallery::render_grid(ui, &state.cards, state.body);
                }
            });
    }
}

/// smoothstep 区间(§7.2;透明度错峰)。
fn stage(t: f32, start: f32, end: f32) -> f32 {
    let x = ((t - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_hit_their_endpoints() {
        assert!((spring_curve(0., 7.5)).abs() < 0.001);
        assert!((spring_curve(1., 7.5) - 1.).abs() < 0.001);
        assert_eq!(stage(0., 0.10, 0.44), 0.);
        assert_eq!(stage(0.44, 0.10, 0.44), 1.);
        assert!(stage(0.3, 0.10, 0.44) > 0. && stage(0.3, 0.10, 0.44) < 1.);
    }
}
