//! 转场的位图合成渲染（自 transition.rs 外移守 600 行门禁；审计 33·8）：
//! 进度计算、新旧两画面的 paint plan 声明与透明度错峰。

use super::transition::{Dir, PaintPlan, Target, due, paint_tag};
use crate::app::App;
use cpui::{Bitmap, Ui};

use crate::ui::motion::spring_curve;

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
pub(crate) fn declare_layer(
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
pub(crate) fn stage(t: f32, start: f32, end: f32) -> f32 {
    let x = ((t - start) / (end - start)).clamp(0., 1.);
    x * x * (3. - 2. * x)
}
