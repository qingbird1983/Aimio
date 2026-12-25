//! 阅读列滚动外壳（原文预览 `panes` 与译文视图 `translate_base` 共用）：
//! scroll 容器 + 列宽脚手架、目录/脚注跳转的启动与动画推进。
//! 业务状态与打断判定在 [`crate::workspace::scroll_motion`]；进度 0→1 由官方
//! `ui.animate_with` 持有（不直接把像素值喂给它——那会按数值跨度放大时长）。

use cpui::{Motion, Response, Ui};

use crate::app::App;

use crate::workspace::scroll_motion::{self, ScrollJump};

/// 跳转动画 key（官方 `animate_with` 状态存框架内）。
const JUMP_KEY: &str = "reading-scroll-jump";

/// 与旧实现同一条 easeOutCubic（参数三次贝塞尔精确等价），时长 [`scroll_motion::JUMP_DURATION`]。
fn jump_motion() -> Motion {
    Motion::new(scroll_motion::JUMP_DURATION).cubic_bezier(1.0 / 3.0, 1.0, 2.0 / 3.0, 1.0)
}

/// 阅读滚动外壳：scroll 铺满 pane（滚动条贴边），内容列限宽 `column` 居中、
/// 页首/页尾留白由外层列的内边距承担。返回 scroll 响应供滚动状态与动画写入。
pub(crate) fn reading_scroll_shell(
    ui: &mut Ui<'_>,
    column: f32,
    page_top: f32,
    page_bottom: f32,
    content: impl FnOnce(&mut Ui<'_>),
) -> Response {
    ui.scroll()
        .w_fill()
        .h_fill()
        // 始终预留滚动槽 14：列居中区固定为 pane − 14，滚动条显隐不跳动；
        // 右侧 24 页边与列外操作图标（表复制/源码）都落在槽左，不与滚动条重叠。
        .scrollbar_gutter()
        .children_with_response(|ui| {
            ui.column().w_fill().items_center().children(|ui| {
                ui.column()
                    .w(column)
                    .pt(page_top)
                    .pb(page_bottom)
                    .children(content);
            });
        })
        .1
}

/// 目录/脚注跳转启动：没有进行中的动画且有目标块与目标坐标时，开启一次
/// 平滑跳转（目标坐标可来自本帧高度表实测，也可来自块缓存的估计值）。
pub(crate) fn maybe_start_jump(
    app: &mut App,
    block: Option<usize>,
    target: Option<f32>,
    offset: f32,
) {
    if app.scroll_jump.is_none()
        && let Some(block) = block
        && let Some(target) = target
    {
        app.scroll_jump = Some(ScrollJump::new(block, offset, target.max(0.)));
    }
}

/// 平滑跳转动画推进：reduce-motion 直接落位；用户滚动立即让位；否则按官方
/// `animate_with` 的归一化进度写入本帧偏移。到达后用实测块位置校正（最多
/// [`scroll_motion::MAX_CORRECTIONS`] 次）；`measured_y` 为 `None` 表示目标块
/// 未渲染，接受估计值并收尾。返回本帧应记录的滚动偏移（动画帧为写入值，
/// 其余帧为 `None`；调用方与复位/恢复偏移按互斥前提合并）。
pub(crate) fn advance_jump(
    app: &mut App,
    ui: &mut Ui<'_>,
    scroll: &Response,
    offset: f32,
    page_top: f32,
    measured_y: Option<f32>,
) -> Option<f32> {
    let mut requested = None;
    let mut anim = app.scroll_jump.take();
    if let Some(state) = anim.as_mut() {
        let reduce = app.config.reduce_motion || ui.theme().motion <= 0.;
        if reduce {
            ui.set_scroll_offset(scroll, state.target);
            ui.animate_with(JUMP_KEY, 1.0, Motion::new(0.0));
            requested = Some(state.target);
            anim = None;
            app.jump_row = None;
        } else if scroll_motion::interrupted(ui.scroll_offset(scroll), state.last_written) {
            // 用户滚轮/拖动/滚动条：立即让位。
            ui.animate_with(JUMP_KEY, 1.0, Motion::new(0.0));
            anim = None;
            app.jump_row = None;
        } else {
            if state.last_written.is_none() {
                // 新一段跳转（初次或校正后重起）：进度从 0 起算。
                ui.animate_with(JUMP_KEY, 0.0, Motion::new(0.0));
            }
            let t = ui.animate_with(JUMP_KEY, 1.0, jump_motion());
            let next = state.from + (state.target - state.from) * t;
            ui.set_scroll_offset(scroll, next);
            state.last_written = Some(next);
            requested = Some(next);
            let mut finish = false;
            if t >= 1.0 {
                // 到达后按实测位置校正；目标块未渲染则接受估计值（进入窗口后再校准）。
                // 校正值同样钳到可滚动范围（审计 33·7，与启动目标同口径）。
                if let Some(rect_y) = measured_y {
                    let delta = rect_y - scroll.rect().y - page_top;
                    let corrected = (offset + delta).max(0.);
                    let corrected = ui
                        .scroll_metrics(scroll)
                        .map_or(corrected, |metrics| corrected.min(metrics.max_offset()));
                    if (corrected - state.target).abs() > 0.5
                        && state.corrections < scroll_motion::MAX_CORRECTIONS
                    {
                        state.from = next;
                        state.target = corrected;
                        state.last_written = None;
                        state.corrections += 1;
                    } else {
                        finish = true;
                    }
                } else {
                    finish = true;
                }
            }
            if finish {
                anim = None;
                app.jump_row = None;
            }
        }
    }
    app.scroll_jump = anim;
    requested
}
