//! 页面转场骨架(场景无关;gallery-cards §7 的宫格转场是首个调用者)。
//!
//! 骨架做「意图 → 快照 → 单/双位图合成 → 降级」:导航控件的**按下**由场景登记意图
//! (视图键 + 锚点 + 目标类型)→ 下一帧帧首用场景给的**快照渲染函数**捕获当前视图为
//! 旧画面 → 导航后:`Target::Snapshot` 再捕获新画面,主区画双位图(旧画面缩放淡出、新画面
//! 缩放淡入);`Target::Live` 只把旧画面叠在**实时渲染的新页**上淡出 → 结束切回真实元素树。
//! 与 plinth 的转场同构(双像素快照合成);快照不可得或快速连点导致导航先行时,
//! 自动降级为「只有新画面进场」,再不行则硬切(不阻塞导航)。
//!
//! 场景只提供 [`ViewSource`]「视图键 + 主区矩形 + 快照渲染函数」;宫格的快照来源与
//! 视图键在 [`crate::gallery::snapshot`],第二场景(仓库详情)自备同款来源,不改骨架。

use std::time::Duration;

use cpui::{Bitmap, Ui};

use crate::app::App;
use crate::ui::motion::{ENTER_SECONDS, EXIT_SECONDS, SWITCH_SECONDS, spring_curve};

/// 视图键(场景自定):相等 = 仍在同一页(按下意图仍有效),变化 = 导航已发生。
///
/// `none` 表示当前没有可转场的视图(宫格栈空):此时不登记意图(与原 `current_top` 空一致)。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ViewKey(Option<String>);

impl ViewKey {
    pub(crate) fn new(key: impl Into<String>) -> Self {
        Self(Some(key.into()))
    }

    pub(crate) fn is_none(&self) -> bool {
        self.0.is_none()
    }
}

/// 快照渲染函数(场景提供):把当前视图渲染进主区同尺寸位图;`None` = 捕获失败(走降级)。
pub(crate) type CaptureFn = fn(&mut App, &mut Ui<'_>, (f32, f32, f32, f32)) -> Option<Bitmap>;

/// 场景每帧交给骨架的视图描述(骨架不读宫格栈、不调宫格渲染)。
pub(crate) struct ViewSource {
    /// 当前视图键(与 [`press`] 登记时的键相等 = 还在同一页)。
    pub(crate) key: ViewKey,
    /// 主区矩形(逻辑:x, y, w, h):位图覆盖区域与快照尺寸。
    pub(crate) main: (f32, f32, f32, f32),
    /// 场景的快照渲染函数。
    pub(crate) capture: CaptureFn,
}

/// 转场方向(§7.2):进子目录 / 返回上级 / 平级或跨表面跳转。
///
/// Q-146 起 Switch 接入侧栏树行 / 主页资料库切换 / 最近打开;Enter 用于宫格卡片进入,
/// Exit 用于宫格与文档面包屑回退。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// 转场目标(与场景无关):双位图(新旧画面都由快照来源给)或只旧画面淡出(新页真实渲染)。
/// 2026-12-16 起宫格目录导航与打开文档均用 `Live`(消除二次快照闪动与开销);`Snapshot` 留作扩展。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Target {
    Snapshot,
    Live,
}

/// 一次导航意图:按下期间每帧登记,快照在下一帧帧首捕获。
pub(crate) struct NavIntent {
    pub(crate) dir: Dir,
    /// 锚点(窗口逻辑坐标):Enter = 被点卡中心,其余 = 主区中心(§7.2)。
    pub(crate) anchor: (f32, f32),
    /// 登记时的视图键:捕获前若导航已先行(快速点击)则放弃快照。
    pub(crate) view_key: ViewKey,
    /// 转场目标:双位图 or 只旧画面淡出。
    pub(crate) target: Target,
}

/// 一次转场:old 在 press 后帧首捕获;Live 立即起表,Snapshot 等导航后第一帧首捕获 new 才齐。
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
    /// Snapshot 转场捕获新画面时的视图键:视图再变化即取消,位图不盖住新页。
    pub(crate) new_key: Option<ViewKey>,
}

/// 全部转场状态(挂 App)。
#[derive(Default)]
pub(crate) struct State {
    /// 按下登记的意图(下一帧帧首捕获旧画面)。
    pub(crate) intent: Option<NavIntent>,
    /// 已捕获旧画面、等导航发生后的新画面。
    pub(crate) armed: Option<Transition>,
    /// 已捕获旧画面时的意图身份（方向 + 视图键 + 目标）：`poll` 消费 `intent` 后，
    /// 多 pass / 按住帧的 `press` 仍能识别同一意图，不再重复离屏捕获。
    armed_identity: Option<(Dir, ViewKey, Target)>,
    /// 动画运行中(主区渲染位图合成)。
    pub(crate) running: Option<Transition>,
    /// 转场在途期间收下的导航意图（审计 16·2）：poll 在帧首 `take()` intent 后，
    /// 释放帧 `pressed=false` 不再重登记——直接丢弃会让 `start` 接棒读不到新
    /// 导航规格，转场以旧方向/旧锚点播放（13·27 复发）。存入此槽供接棒消费。
    pending_handoff: Option<NavIntent>,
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
///
/// `view` 由场景提供(视图键 + 主区矩形 + 快照渲染函数);`reduce_motion` 时清掉在途状态。
pub(crate) fn poll(app: &mut App, ui: &mut Ui<'_>, view: &ViewSource) {
    // reduce_motion:转场直接到终态——不捕获快照、不播动画(关动效时也清掉在途状态)。
    if app.config.reduce_motion {
        app.transition.intent = None;
        app.transition.armed = None;
        app.transition.armed_identity = None;
        app.transition.running = None;
        app.transition.pending_handoff = None;
        return;
    }
    // 1) 意图按帧兑现:press 持续期间每帧都在;断流(移开 / 释放未点击)则作废 armed。
    // 顺序取值避免借用纠缠:先拿意图与视图键,再借 app.transition。
    let intent = app.transition.intent.take();
    let still_on_page = intent.as_ref().is_none_or(|i| i.view_key == view.key);
    let armed_empty = app.transition.armed.is_none() && app.transition.running.is_none();
    match intent {
        Some(intent) if armed_empty && still_on_page => {
            let main = view.main;
            let old = (view.capture)(app, ui, main);
            crate::gallery::debug_log(&format!("poll: intent captured old={}", old.is_some()));
            // 旧画面捕获失败仍 arm:导航后按目标类型走新画面进场(Snapshot)或实时淡入(Live)。
            app.transition.armed = Some(Transition {
                dir: intent.dir,
                target: intent.target,
                anchor: intent.anchor,
                old,
                new: None,
                start: None,
                main,
                new_key: None,
            });
            app.transition.armed_identity =
                Some((intent.dir, intent.view_key.clone(), intent.target));
        }
        Some(intent) => {
            // 转场在途：不丢弃，存入接棒槽。释放帧的时序是「帧首 poll 取走意图 →
            // 渲染期 start 接棒」，而释放帧 pressed=false 不再登记——注释声称的
            // 「意图还在」只在 down+up 同帧（程序化点击）成立（审计 16·2）。
            app.transition.pending_handoff = Some(intent);
        }
        None => {
            // 意图断流（移开 / 释放）：槽里此前存下的接棒意图一并作废。
            app.transition.pending_handoff = None;
            if app.transition.running.is_none() && app.transition.armed.is_some() {
                crate::gallery::debug_log("poll: armed dropped (intent stream broke)");
                app.transition.armed = None;
                app.transition.armed_identity = None;
            }
        }
    }
    // 2) 目标视图已切换的 Snapshot 转场立即取消(位图不盖住新页,如转场中打开文档)。
    let snapshot_stale = app.transition.running.as_ref().is_some_and(|t| {
        t.target == Target::Snapshot && t.new_key.as_ref().is_some_and(|key| *key != view.key)
    });
    if snapshot_stale {
        crate::gallery::debug_log("poll: snapshot target view changed, cancel");
        cancel_snapshot(app);
    }
    // 3) 运行中的双位图转场补捕获新画面(导航已发生,当前视图就是新画面)。
    let snapshot_running = app
        .transition
        .running
        .as_ref()
        .is_some_and(|t| t.target == Target::Snapshot);
    let need_new = snapshot_running
        && app
            .transition
            .running
            .as_ref()
            .is_some_and(|t| t.new.is_none() && t.start.is_none());
    if need_new {
        let main = app.transition.running.as_ref().map(|t| t.main).unwrap();
        let key = view.key.clone();
        let new = (view.capture)(app, ui, main);
        crate::gallery::debug_log(&format!("poll: captured new={}", new.is_some()));
        let now = ui.elapsed();
        if let Some(t) = &mut app.transition.running {
            if new.is_some() {
                t.new = new;
                t.start = Some(now);
                t.new_key = Some(key);
            } else {
                // 新画面不可快照(如切到文档 / 捕获失败):降级为 Live——旧画面淡出 / 实时页淡入。
                t.target = Target::Live;
                t.new = None;
                t.start = Some(now);
            }
        }
    }
    // 只旧画面淡出的转场没有新画面:起表让旧画面淡出,新页由真实元素树直接渲染。
    if let Some(t) = &mut app.transition.running
        && t.target == Target::Live
        && t.start.is_none()
    {
        t.start = Some(ui.elapsed());
    }
    // 4) 到点在帧首收尾：清掉 running，让本帧主区直接渲染真实页面。
    // 若拖到 render_over 才收尾，本帧 main_column 已按 render_active 跳过实时内容、
    // 位图层又不再画，主区会露出清屏色一帧（文档返回宫格/列表时「闪一下才稳定」）。
    let elapsed = ui.elapsed();
    if app
        .transition
        .running
        .as_ref()
        .is_some_and(|t| due(t, elapsed))
    {
        app.transition.running = None;
        app.transition.paint_plans.clear();
    }
}

/// 转场是否已到时长（帧首收尾与 render_over 防御共用）。
fn due(transition: &Transition, now: Duration) -> bool {
    transition
        .start
        .is_some_and(|start| now.saturating_sub(start).as_secs_f32() >= transition.dir.seconds())
}

/// 登记导航意图(按下期间每帧登记;同一意图幂等,换了目标则作废旧快照)。
///
/// `view_key` 由场景给出(当前视图键);`ViewKey::none` 时视为无视图可转场、不登记。
pub(crate) fn press(
    app: &mut App,
    view_key: ViewKey,
    dir: Dir,
    anchor: (f32, f32),
    target: Target,
) {
    if app.config.reduce_motion || view_key.is_none() {
        return;
    }
    // 同一意图 = 方向 + 视图键 + 目标;锚点不参与比较:布局 pass 间的亚像素校准会让
    // rect 逐帧微漂,按锚点比较会把 armed 逐帧作废重捕获(离屏渲染 ×N)。
    let same = app.transition.intent.as_ref().is_some_and(|intent| {
        intent.dir == dir && intent.view_key == view_key && intent.target == target
    }) || app.transition.armed_identity.as_ref().is_some_and(
        |(armed_dir, armed_key, armed_target)| {
            *armed_dir == dir && *armed_key == view_key && *armed_target == target
        },
    );
    if !same {
        app.transition.armed = None;
        app.transition.armed_identity = None;
    }
    app.transition.intent = Some(NavIntent {
        dir,
        anchor,
        view_key,
        target,
    });
}

/// 直接武装一次转场(设置页进入/返回等单次动作;旧画面由场景在导航前捕获,见
/// `gallery::snapshot` 的设置页 helper)。清掉在途状态与提示意图,由调用方导航后 `start`。
#[allow(clippy::too_many_arguments)]
pub(crate) fn arm_now(
    app: &mut App,
    dir: Dir,
    target: Target,
    anchor: (f32, f32),
    main: (f32, f32, f32, f32),
    old: Option<Bitmap>,
    view_key: ViewKey,
) {
    if app.config.reduce_motion {
        return;
    }
    cancel_all(app);
    app.transition.armed = Some(Transition {
        dir,
        target,
        anchor,
        old,
        new: None,
        start: None,
        main,
        new_key: None,
    });
    app.transition.armed_identity = Some((dir, view_key, target));
}

/// 导航发生时调用(宫格栈变化的每个入口):armed 转入运行;快速连点时
/// 运行中转场的新画面接棒为旧画面(旧快照替换、从头起算;§7.1)。
pub(crate) fn start(app: &mut App) {
    if app.config.reduce_motion {
        app.transition.intent = None;
        app.transition.armed = None;
        app.transition.armed_identity = None;
        app.transition.running = None;
        app.transition.pending_handoff = None;
        return;
    }
    if app.transition.running.is_none()
        && let Some(armed) = app.transition.armed.take()
    {
        crate::gallery::debug_log("start: armed -> running");
        app.transition.armed_identity = None;
        app.transition.running = Some(armed);
        return;
    }
    if let Some(running) = app.transition.running.as_mut()
        && let Some(new) = running.new.take()
    {
        crate::gallery::debug_log("start: rapid click, new becomes old");
        // 接棒规格取**最新意图**（§7.1：新导航替换旧位图、从头起算）：第二次导航的方向 /
        // 锚点 / 目标随新导航，不能沿用首次转场的（否则返回会以「进入」的视觉播放，
        // 锚点指向已不存在的卡——审计 13·27）。规格优先取接棒槽（真实鼠标下帧首
        // poll 已把 press 意图存入，审计 16·2），其次才是渲染期刚登记的 intent。
        let latest = app
            .transition
            .pending_handoff
            .take()
            .or_else(|| app.transition.intent.take());
        let (dir, target, anchor, main) = latest
            .map(|intent| (intent.dir, intent.target, intent.anchor, running.main))
            .unwrap_or((running.dir, running.target, running.anchor, running.main));
        app.transition.running = Some(Transition {
            dir,
            target,
            anchor,
            old: Some(new),
            new: None,
            start: None,
            main,
            new_key: None,
        });
    }
}

/// 终止全部在途转场（离开资料库内容层/进分组概览时用：旧宫格淡出不应盖住新表面）。
pub(crate) fn cancel_all(app: &mut App) {
    app.transition.intent = None;
    app.transition.armed = None;
    app.transition.armed_identity = None;
    app.transition.pending_handoff = None;
    app.transition.running = None;
    app.transition.paint_plans.clear();
}

/// 终止 Snapshot 型在途转场：宫格间的双位图转场只服务 Gallery 场景，视图已切走
/// （转场中打开文档等）时调用，下一帧主区恢复真实渲染，旧宫格动画不再盖在
/// 其他场景上（审计 13·27）。Live 转场（旧画面淡出到文档页）**不受影响**——
/// 它恰恰要在 Document 视图下播放，起表与补帧也依赖 poll 继续驱动。
pub(crate) fn cancel_snapshot(app: &mut App) {
    app.transition.intent = None;
    app.transition.armed = None;
    app.transition.armed_identity = None;
    app.transition.pending_handoff = None;
    if app
        .transition
        .running
        .as_ref()
        .is_some_and(|t| t.target == Target::Snapshot)
    {
        app.transition.running = None;
        app.transition.paint_plans.clear();
    }
}

/// Snapshot 转场是否在途（帧首收尾前）。
pub(crate) fn snapshot_running(app: &App) -> bool {
    app.transition
        .running
        .as_ref()
        .is_some_and(|t| t.target == Target::Snapshot)
}

/// 转场运行中:主区跳过真实元素树(main_column 判定;位图层由
/// [`render_over`] 在 root 层绘制——absolute 层在 root 直接子处渲染可靠,
/// 深嵌套的 main_column 内同样声明却不渲染(探针同构可渲染,真 App 不行)。
pub(crate) fn render_active(app: &mut App) -> bool {
    app.transition
        .running
        .as_ref()
        .is_some_and(|t| t.target == Target::Snapshot)
}

/// Live 且无旧画面(如文档→文档:旧页不可快照)时新页实时内容的淡入透明度。
pub(crate) fn live_content_opacity(app: &App, now: Duration) -> f32 {
    if app.config.reduce_motion {
        return 1.;
    }
    let Some(t) = app.transition.running.as_ref() else {
        return 1.;
    };
    if t.target != Target::Live || t.old.is_some() || t.new.is_some() {
        return 1.;
    }
    let Some(start) = t.start else {
        return 0.;
    };
    let progress = (now.saturating_sub(start).as_secs_f32() / t.dir.seconds()).clamp(0., 1.);
    1. - (1. - progress).powi(3)
}

/// 在 root 层绘制转场的位图合成(root 的 children 尾部调用):计算进度、
/// 请求下一帧、画新旧两画面、结束时清掉 running。
pub(crate) fn render_over(app: &mut App, ui: &mut Ui<'_>) {
    if app.config.reduce_motion {
        app.transition.running = None;
        app.transition.armed_identity = None;
        return;
    }
    if app.transition.running.is_none() {
        return;
    }
    let now = ui.elapsed();
    if app.transition.running.as_ref().is_some_and(|t| due(t, now)) {
        app.transition.running = None;
        app.transition.paint_plans.clear();
        ui.request_repaint();
        return;
    }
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
        // 收尾帧的主区在本帧早前被 render_active 跳过了真实渲染（当时 running 还是
        // Some），位图层也不再画——本帧主区是清屏色。必须请求下一帧把真实视图画出来，
        // 否则没有任何东西调度重绘，白屏挂到下一次输入（审计 13·26）；顺带释放两张
        // 收尾快照位图，不再驻留到下次转场（审计 13·29）。
        app.transition.paint_plans.clear();
        ui.request_repaint();
        return;
    }
    ui.request_repaint();

    let (dir, target, anchor, main, old, new) = {
        let t = app.transition.running.as_ref().expect("checked above");
        (
            t.dir,
            t.target,
            t.anchor,
            t.main,
            t.old.clone(),
            t.new.clone(),
        )
    };
    let plans = &mut app.transition.paint_plans;
    plans.clear();

    // 主区底色:Snapshot 转场期间主区跳过真实元素树,位图淡出/新画面尚未捕获的帧底下
    // 露出的应是主题背景,而不是窗口清屏色(白)——否则每次转场都是一记快门白闪。
    // Live 转场主区有真实页面,不能铺背景盖住。
    if target == Target::Snapshot {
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

/// smoothstep 区间(§7.2;透明度错峰)。
fn stage(t: f32, start: f32, end: f32) -> f32 {
    let x = ((t - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

#[cfg(test)]
#[path = "transition_tests.rs"]
mod tests;
