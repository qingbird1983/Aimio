//! 转场骨架单元测试（自 `transition.rs` 拆出，源文件 600 行上限，standards/08 §4）。

use super::*;
use crate::app::App;
use crate::gallery::transition_render::stage;
use crate::ui::motion::spring_curve;

#[test]
fn curves_hit_their_endpoints() {
    assert!((spring_curve(0., 7.5)).abs() < 0.001);
    assert!((spring_curve(1., 7.5) - 1.).abs() < 0.001);
    assert_eq!(stage(0., 0.10, 0.44), 0.);
    assert_eq!(stage(0.44, 0.10, 0.44), 1.);
    assert!(stage(0.3, 0.10, 0.44) > 0. && stage(0.3, 0.10, 0.44) < 1.);
}

fn bitmap() -> Bitmap {
    Bitmap::from_rgba(1, 1, vec![0u8; 4]).expect("1x1 bitmap")
}

fn running(dir: Dir, anchor: (f32, f32)) -> Transition {
    Transition {
        dir,
        target: Target::Snapshot,
        anchor,
        old: Some(bitmap()),
        new: Some(bitmap()),
        start: Some(Duration::from_millis(0)),
        main: (0., 0., 900., 600.),
        new_key: None,
    }
}

fn app() -> App {
    App::new(
        None,
        true,
        aimio_config::Config::default(),
        None,
        None,
        None,
    )
}

/// 收尾帧必须在帧首清 running：否则 main_column 先按 render_active 跳过实时内容、
/// render_over 又不再画位图，主区露出清屏色一帧（文档返回宫格/列表「闪一下才稳定」）。
#[test]
fn transition_is_due_once_its_duration_elapses() {
    let t = running(Dir::Enter, (10., 10.));
    let start = t.start.expect("start");
    let span = Duration::from_secs_f32(t.dir.seconds());
    assert!(!due(&t, start));
    assert!(!due(&t, start + span - Duration::from_millis(1)));
    assert!(due(&t, start + span));
    let mut unstarted = running(Dir::Enter, (10., 10.));
    unstarted.start = None;
    assert!(!due(&unstarted, start + Duration::from_secs(5)));
}

/// 审计 13·27:接棒规格取最新意图(§7.1 新导航替换旧位图、从头起算)——
/// 旧实现沿用首次转场的 dir/anchor,返回会以「进入」的视觉播放。
#[test]
fn handoff_takes_the_latest_intent_spec() {
    let mut app = app();
    app.transition.running = Some(running(Dir::Enter, (10., 10.)));
    app.transition.intent = Some(NavIntent {
        dir: Dir::Exit,
        anchor: (90., 80.),
        view_key: ViewKey::new("parent"),
        target: Target::Snapshot,
    });
    start(&mut app);
    let t = app.transition.running.expect("still running");
    assert_eq!(t.dir, Dir::Exit, "handoff must follow the new navigation");
    assert_eq!(t.anchor, (90., 80.), "anchor follows the new intent");
    assert!(t.new.is_none(), "the new bitmap becomes the old side");
    assert_eq!(t.start, None, "the animation restarts from zero");
}

/// 审计 16·2：真实鼠标时序——按住期间帧首 poll 会把 press 登记的意图取走，
/// 而释放帧 `pressed=false` 不再重登记。poll 必须把在途意图存入接棒槽而不是
/// 丢弃，否则 start 接棒读不到新导航规格（回退旧方向/锚点，13·27 复发）。
#[test]
fn poll_stashes_in_flight_intent_and_start_hands_off_with_it() {
    let mut app = app();
    // 运行中转场（已捕获 new 位图，可接棒）。
    app.transition.running = Some(running(Dir::Enter, (10., 10.)));
    // 按住帧：press 登记的意图在帧首被 poll 遇到（running 在途 → 存槽，不丢弃）。
    app.transition.intent = Some(NavIntent {
        dir: Dir::Exit,
        anchor: (90., 80.),
        view_key: ViewKey::new("parent"),
        target: Target::Live,
    });
    app.transition.pending_handoff = Some(app.transition.intent.take().expect("intent"));
    // 释放帧：clicked=true 触发 start；此刻 intent 已无人重登记（pressed=false）。
    app.transition.intent = None;
    start(&mut app);
    let t = app.transition.running.expect("still running");
    assert_eq!(
        t.dir,
        Dir::Exit,
        "handoff must follow the stashed intent, not the old spec"
    );
    assert_eq!(t.anchor, (90., 80.), "anchor follows the new navigation");
    assert!(
        app.transition.pending_handoff.is_none(),
        "the stash is consumed by the handoff"
    );
}

#[test]
fn handoff_keeps_the_running_spec_without_a_pending_intent() {
    let mut app = app();
    app.transition.running = Some(running(Dir::Enter, (10., 10.)));
    start(&mut app);
    let t = app.transition.running.expect("still running");
    assert_eq!(t.dir, Dir::Enter);
    assert_eq!(t.anchor, (10., 10.));
}

/// 审计 13·27:视图切走(转场中打开文档)时终止 Snapshot 型在途状态并释放位图层。
#[test]
fn cancel_snapshot_clears_in_flight_state() {
    let mut app = app();
    app.transition.running = Some(running(Dir::Enter, (10., 10.)));
    app.transition.armed = Some(running(Dir::Exit, (20., 20.)));
    app.transition.intent = Some(NavIntent {
        dir: Dir::Exit,
        anchor: (30., 30.),
        view_key: ViewKey::new("parent"),
        target: Target::Snapshot,
    });
    app.transition.paint_plans.push(PaintPlan {
        bitmap: bitmap(),
        opacity: 1.,
    });
    cancel_snapshot(&mut app);
    assert!(app.transition.running.is_none());
    assert!(app.transition.armed.is_none());
    assert!(app.transition.intent.is_none());
    assert!(app.transition.paint_plans.is_empty());
}

/// 多 pass / 按住帧：`poll` 消费 intent 后再次 `press` 同一意图不得清掉已捕获旧画面
/// （否则每 pass 重新离屏捕获，导航卡顿）。
#[test]
fn armed_identity_survives_repeated_same_press() {
    let mut app = app();
    let key = ViewKey::new("gallery:dir");
    app.transition.armed = Some(running(Dir::Enter, (10., 10.)));
    app.transition.armed_identity = Some((Dir::Enter, key.clone(), Target::Live));
    press(&mut app, key.clone(), Dir::Enter, (20., 20.), Target::Live);
    assert!(
        app.transition.armed.is_some(),
        "same press keeps the bitmap"
    );
    press(&mut app, key, Dir::Exit, (20., 20.), Target::Live);
    assert!(
        app.transition.armed.is_none(),
        "different intent invalidates"
    );
}

/// Q-146:Live 无旧画面(文档→文档)时才让实时新页淡入;有旧画面 / reduce_motion 保持满不透明。
#[test]
fn live_fade_only_applies_to_fresh_live_enter() {
    let mut app = app();
    app.config.reduce_motion = false;
    app.transition.running = Some(Transition {
        dir: Dir::Switch,
        target: Target::Live,
        anchor: (0., 0.),
        old: None,
        new: None,
        start: Some(Duration::ZERO),
        main: (0., 0., 1., 1.),
        new_key: None,
    });
    assert!(live_content_opacity(&app, Duration::ZERO) < 0.001);
    let mid = live_content_opacity(&app, Duration::from_millis(140));
    assert!(mid > 0. && mid < 1., "midpoint opacity: {mid}");
    assert!((live_content_opacity(&app, Duration::from_secs(1)) - 1.).abs() < 0.001);
    if let Some(t) = app.transition.running.as_mut() {
        t.old = Some(bitmap());
    }
    assert_eq!(live_content_opacity(&app, Duration::ZERO), 1.);
    app.config.reduce_motion = true;
    assert_eq!(live_content_opacity(&app, Duration::ZERO), 1.);
}

/// 审计 13·27:Live 转场(旧画面淡出到文档页)不受 cancel_snapshot 影响——
/// 它要在 Document 视图下继续播放,起表与补捕获依赖 poll。
#[test]
fn cancel_snapshot_spares_a_live_transition() {
    let mut app = app();
    let mut live = running(Dir::Enter, (10., 10.));
    live.target = Target::Live;
    live.new = None;
    app.transition.running = Some(live);
    app.transition.paint_plans.push(PaintPlan {
        bitmap: bitmap(),
        opacity: 1.,
    });
    cancel_snapshot(&mut app);
    let t = app.transition.running.expect("live transition survives");
    assert_eq!(t.target, Target::Live);
    assert!(!app.transition.paint_plans.is_empty());
}
