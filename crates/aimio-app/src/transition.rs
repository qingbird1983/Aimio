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
use std::time::Instant;

use cpui::{Bitmap, Context, Offscreen, Ui};

use crate::app::App;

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
            Dir::Enter => 0.36,
            Dir::Exit => 0.34,
            Dir::Switch => 0.28,
        }
    }
}

/// 一次导航意图:按下期间每帧登记,快照在下一帧帧首捕获。
pub(crate) struct NavIntent {
    pub(crate) dir: Dir,
    /// 锚点(窗口逻辑坐标):Enter = 被点卡中心,其余 = 主区中心(§7.2)。
    pub(crate) anchor: (f32, f32),
    /// 登记时的宫格栈顶:捕获前若导航已先行(快速点击)则放弃快照。
    pub(crate) stack_top: PathBuf,
}

/// 一次转场:old 在 press 后帧首捕获,new 在导航后第一帧首捕获,齐了才起表。
pub(crate) struct Transition {
    pub(crate) dir: Dir,
    pub(crate) anchor: (f32, f32),
    /// 旧画面(导航前宫格页);快照不可得 = None(新画面单向进场)。
    pub(crate) old: Option<Bitmap>,
    /// 新画面(导航后宫格页)。
    pub(crate) new: Option<Bitmap>,
    /// 两张画面齐备的时刻;None = 还在捕获。
    pub(crate) start: Option<Instant>,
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
}

/// 帧首驱动(App::ui 开头调用):意图按帧兑现捕获旧画面;运行中的转场补捕获新画面。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>) {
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
    let need_new = app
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
            t.start = Some(Instant::now());
        }
    }
}

/// 登记导航意图(按下期间每帧登记;同一意图幂等,换了目标则作废旧快照)。
pub(crate) fn press(app: &mut App, dir: Dir, anchor: (f32, f32)) {
    if let Some(top) = current_top(app) {
        let same = app.transition.intent.as_ref().is_some_and(|intent| {
            intent.dir == dir && intent.anchor == anchor && intent.stack_top == top
        });
        if !same {
            app.transition.armed = None;
        }
        app.transition.intent = Some(NavIntent {
            dir,
            anchor,
            stack_top: top,
        });
    }
}

/// 导航发生时调用(宫格栈变化的每个入口):armed 转入运行;快速连点时
/// 运行中转场的新画面接棒为旧画面(旧快照替换、从头起算;§7.1)。
pub(crate) fn start(app: &mut App) {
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
        let (dir, anchor, main) = (running.dir, running.anchor, running.main);
        app.transition.running = Some(Transition {
            dir,
            anchor,
            old: Some(new),
            new: None,
            start: None,
            main,
        });
    }
}

/// 转场动画渲染:激活时画位图合成并返回 true(主区跳过真实元素树)。
pub(crate) fn render_active(app: &mut App, ui: &mut Ui<'_>) -> bool {
    if app.transition.running.is_none() {
        return false;
    }
    let progress = app
        .transition
        .running
        .as_ref()
        .map(|t| {
            t.start
                .map(|start| ((Instant::now() - start).as_secs_f32() / t.dir.seconds()).min(1.0))
                .unwrap_or(0.)
        })
        .unwrap_or(0.);
    if progress >= 1.0 {
        app.transition.running = None;
        return false;
    }
    ui.request_repaint();

    let (dir, anchor, main, old, new) = {
        let t = app.transition.running.as_ref().expect("checked above");
        (t.dir, t.anchor, t.main, t.old.clone(), t.new.clone())
    };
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
        draw_bitmap(
            ui,
            main,
            anchor,
            Layer {
                bitmap: &old,
                scale,
                dy: 0.,
                opacity: 1. - progress / 0.36,
                radius: 0.,
            },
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
        draw_bitmap(
            ui,
            main,
            anchor,
            Layer {
                bitmap: &new,
                scale,
                dy,
                opacity,
                radius,
            },
        );
    }
    true
}

/// 位图层的姿态(§7.2 的 scale / offset / opacity / 圆角)。
struct Layer<'a> {
    bitmap: &'a Bitmap,
    scale: f32,
    /// 纵向偏移(Switch 场景的新画面)。
    dy: f32,
    opacity: f32,
    radius: f32,
}

/// 一层位图:围绕锚点等比缩放 + 透明度 + 圆角(位图缩放无重排,等效真缩放;§7.1)。
fn draw_bitmap(ui: &mut Ui<'_>, main: (f32, f32, f32, f32), anchor: (f32, f32), layer: Layer<'_>) {
    let (mx, my, mw, mh) = main;
    let (ax, ay) = anchor;
    // 锚点在缩放前后位置不变:p' = a + (p − a) × scale。
    let left = ax - (ax - mx) * layer.scale;
    let top = ay - (ay - my) * layer.scale + layer.dy;
    let (w, h) = (mw * layer.scale, mh * layer.scale);
    ui.column()
        .absolute()
        .left(left)
        .top(top)
        .w(w)
        .h(h)
        .opacity(layer.opacity)
        .overflow_hidden()
        .rounded(layer.radius)
        .children(|ui| {
            ui.image(layer.bitmap).size(w, h);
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
        crate::title_bar::BAR_HEIGHT,
        width - rail,
        height - crate::title_bar::BAR_HEIGHT,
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
    *SNAPSHOT.lock().ok()? = Some(crate::gallery::data::snapshot_state(app, mw));
    let mut target = Offscreen::new(mw, mh, scale).ok()?;
    let mut ctx = Context::new(ui.theme());
    ctx.frame(&mut target, &mut SnapshotApp);
    ctx.frame(&mut target, &mut SnapshotApp);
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
                let state = SNAPSHOT.lock().ok().and_then(|mut slot| slot.take());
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

/// 临界阻尼弹簧曲线(§7.2):`spring_curve(t, ω)`,ω = 7.5。
fn spring_curve(t: f32, omega: f32) -> f32 {
    let denom = 1. - (1. + omega) * (-omega).exp();
    (1. - (1. + omega * t) * (-omega * t).exp()) / denom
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
