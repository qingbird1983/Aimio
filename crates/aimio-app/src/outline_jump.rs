//! 目录跳转的执行层：从目录点击定位目标行，到正文固定时长平滑滚动（Q-066）。
//!
//! 拆出 `outline.rs`（面板 UI 与数据）与 `outline_scroll.rs`（每帧决策纯逻辑）之外的
//! 胶水层：目标行换算（`reveal_heading`）、起终点测距（`measure_jump_distance`）、
//! 动画任务驱动（`smooth_scroll`）。

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui_kit::gpui::{Context, ListOffset, ListState, Pixels, px};

use crate::app::App;
use crate::outline_scroll::{ScrollFrame, interrupted, scroll_frame};
use crate::panes::Layout;

/// 平滑滚动的轮询帧间隔（约 60fps）；进度按真实时钟累计，不受帧率抖动影响。
const SMOOTH_SCROLL_STEP: Duration = Duration::from_millis(16);

impl App {
    /// 点击大纲项：按当前右栏内容定位并平滑滚动（译文视图需要把原文范围映射到渲染范围）。
    pub(crate) fn reveal_heading(&mut self, source_range: Range<usize>, cx: &mut Context<Self>) {
        if self.layout == Layout::Source {
            return;
        }
        if !self.translation_on {
            // 标题所在的顶层块换算成列表行（与 scroll-spy 同一口径）。
            let ix = self
                .block_ranges
                .partition_point(|block| block.end <= source_range.start);
            let blocks = self.block_ranges.len();
            if blocks == 0 {
                return;
            }
            let list = self.preview_state.read(cx).list_state().clone();
            let total = list.item_count();
            if total == 0 {
                return;
            }
            let item_ix = if total == blocks {
                ix
            } else {
                ix.saturating_mul(total) / blocks
            };
            self.smooth_scroll(list, item_ix.min(total - 1), cx);
            return;
        }
        // 块级列表：一行就是一个顶层块，找到标题所在块滚过去。
        let ix = self
            .block_ranges
            .partition_point(|block| block.end <= source_range.start);
        if ix < self.block_ranges.len() {
            let list = self.translation.list.clone();
            self.smooth_scroll(list, ix, cx);
        }
    }

    /// 平滑滚到目标块：固定总时长（320ms）的 easeOutCubic 动效，跨距只改变速度曲线的
    /// 陡度、不改变时长（参考 ArcMD `outlineJump`；决策细节在 [`crate::outline_scroll`]）。
    fn smooth_scroll(&mut self, list: ListState, target_ix: usize, cx: &mut Context<Self>) {
        self.outline_scroll_task = None;
        let Some(d0) = measure_jump_distance(&list, target_ix) else {
            // 目标位置完全不可测：退化为直接对齐，不做动画。
            list.scroll_to(ListOffset {
                item_ix: target_ix,
                offset_in_item: px(0.),
            });
            self.sync_outline_active(cx);
            return;
        };
        if f32::from(d0).abs() <= 0.5 {
            self.sync_outline_active(cx);
            return;
        }
        let up = d0 < px(0.);
        let started = Instant::now();
        let mut prev_elapsed = 0.;
        self.outline_scroll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(SMOOTH_SCROLL_STEP).await;
                // 用真实时钟累计进度：定时器有抖动，帧间隔按实测算，曲线不受帧率影响。
                let elapsed = started.elapsed().as_secs_f64();
                let dt = (elapsed - prev_elapsed).clamp(0.001, 0.05);
                prev_elapsed = elapsed;
                let keep = this
                    .update(cx, |this, cx| {
                        let before = list.logical_scroll_top();
                        match scroll_frame(elapsed, dt, d0) {
                            ScrollFrame::Settle => {
                                this.settle_outline_scroll(&list, target_ix, cx);
                                return false;
                            }
                            ScrollFrame::Advance(step) => {
                                list.scroll_by(step);
                                // 动画期间用户手动滚动则立即让位（锚点反向移动或
                                // 同块位移与计划偏差过大）。
                                let after = list.logical_scroll_top();
                                if interrupted(up, step, before, after) {
                                    this.outline_scroll_task.take();
                                    this.sync_outline_active(cx);
                                    return false;
                                }
                            }
                        }
                        // 已到滚动边界时 scroll_by 不再移动：精确对齐并收尾。
                        if list.logical_scroll_top() == before {
                            this.settle_outline_scroll(&list, target_ix, cx);
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        }));
    }

    /// 跳转收尾：`scroll_to` 精确对齐目标块顶、清掉动画任务并同步目录高亮。
    fn settle_outline_scroll(
        &mut self,
        list: &ListState,
        target_ix: usize,
        cx: &mut Context<Self>,
    ) {
        list.scroll_to(ListOffset {
            item_ix: target_ix,
            offset_in_item: px(0.),
        });
        self.outline_scroll_task.take();
        self.sync_outline_active(cx);
    }
}

/// 测量起点视口顶到目标块顶的有向距离（向下为正、向上为负）；供时间差分动画使用。
///
/// `bounds_for_item` 只覆盖当前行及下方的已测量项：
/// - 目标在下方：直接实测（预览列表全量测量恒可用；译文列表超过 overdraw 时退化为
///   按「行数 × 平均块高」估计——估计只影响速度曲线比例，不影响时长与终点）。
/// - 目标在上方：恒不可测。先把锚点临时放到目标块顶，此时起点行在视口下方转为可测，
///   读它到视口顶的实测距离后立刻恢复原锚点；整个过程在同一帧内同步完成，
///   不触发渲染，肉眼无感。
fn measure_jump_distance(list: &ListState, target_ix: usize) -> Option<Pixels> {
    let start = list.logical_scroll_top();
    let rows = start.item_ix.abs_diff(target_ix);
    if rows == 0 {
        // 已在目标块内：向上收敛到块顶的距离就是块内偏移。
        return Some(px(-f32::from(start.offset_in_item)));
    }
    if start.item_ix < target_ix {
        let direct = list
            .bounds_for_item(target_ix)
            .map(|bounds| f32::from(bounds.top() - list.viewport_bounds().top()));
        return Some(px(direct.unwrap_or_else(|| {
            rows as f32 * f32::from(avg_item_height(list, start.item_ix))
                - f32::from(start.offset_in_item)
        })));
    }
    // 目标在上方：往返探测（见函数注释）。
    list.scroll_to(ListOffset {
        item_ix: target_ix,
        offset_in_item: px(0.),
    });
    let probed = list
        .bounds_for_item(start.item_ix)
        .map(|bounds| f32::from(bounds.top() - list.viewport_bounds().top()));
    list.scroll_to(start);
    // 探测时视口顶 = 目标块顶，起点块顶在其下方 probed 处；动画起点视口顶又比
    // 起点块顶低 offset——目标在动画视口顶上方 (probed + offset) 处，取负。
    Some(px(-match probed {
        Some(dist) => dist + f32::from(start.offset_in_item),
        None => {
            rows as f32 * f32::from(avg_item_height(list, start.item_ix))
                + f32::from(start.offset_in_item)
        }
    }))
}

/// 估计平均块高：采样起点行及下方若干可测行取平均（估计距离只用，误差不影响终点）。
fn avg_item_height(list: &ListState, from_ix: usize) -> Pixels {
    let mut sum = 0.;
    let mut count = 0;
    for ix in from_ix..from_ix + 8 {
        match list.bounds_for_item(ix) {
            Some(bounds) => {
                sum += f32::from(bounds.size.height);
                count += 1;
            }
            None => break,
        }
    }
    if count > 0 {
        px(sum / count as f32)
    } else {
        px(120.)
    }
}
