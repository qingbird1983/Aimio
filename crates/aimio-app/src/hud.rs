//! FPS HUD:右下角性能浮层(原版 = gpui-fps 的 fps_monitor)。
//!
//! cpui 没有 frame trace(`FrameOutput` 不带耗时),这里以**帧间隔**近似帧耗:
//! 每帧取 `ui.input().time` 与上一帧作差。超过 [`IDLE_MS`] 的间隔视为空闲或长间断,
//! 不计入样本——窗口静止时 cpui 不重绘,若照单全收会把空闲时长算成「几十毫秒的帧」,
//! 读数随即失真。静止时面板保持最后一次读数。
//!
//! 不启动定时重绘:cpui 没有 UI 层的帧调度原语,HUD 只在窗口本身重绘时更新,
//! 与「帧耗只在活跃帧上有意义」一致。

use std::collections::VecDeque;
use std::time::Instant;

use cpui::{Align, Color, Rect, Ui};

use crate::app::App;

/// 60 FPS 一帧的预算(原版 `FRAME_BUDGET` 16.7ms)。
const BUDGET_MS: f32 = 16.7;
/// 样本容量:约两秒 60 FPS。
const CAPACITY: usize = 120;
/// 超过这个间隔算空闲(静止窗口的两帧可能隔很久)。
const IDLE_MS: f32 = 100.0;
/// 卡片宽、内边距、贴边距离。
const WIDTH: f32 = 232.;
const PAD: f32 = 12.;
const INSET: f32 = 16.;
/// 轨迹高。
const TRACK_H: f32 = 28.;

/// 一次读数的快照(渲染时先算好,闭包里不再借 App)。
#[derive(Clone, Copy)]
struct Stats {
    max_fps: f32,
    frame: f32,
    p95: f32,
    drop: f32,
}

#[derive(Default)]
pub(crate) struct FpsHud {
    samples: VecDeque<f32>,
    last: Option<Instant>,
    /// 展开卡片;点击折叠成只显示帧率的小标签(原版同)。
    expanded: bool,
}

impl FpsHud {
    pub(crate) fn new() -> Self {
        Self {
            samples: VecDeque::new(),
            last: None,
            expanded: true,
        }
    }

    /// 每帧开头调用:可见时记录与上一帧的间隔,隐藏时清空样本。
    pub(crate) fn tick(&mut self, now: Option<Instant>, visible: bool) {
        if !visible {
            self.samples.clear();
            self.last = None;
            return;
        }
        let Some(now) = now else {
            return;
        };
        if let Some(last) = self.last {
            let ms = now.saturating_duration_since(last).as_secs_f32() * 1000.;
            if ms > 0. && ms <= IDLE_MS {
                if self.samples.len() == CAPACITY {
                    self.samples.pop_front();
                }
                self.samples.push_back(ms);
            }
        }
        self.last = Some(now);
    }

    /// 自检:灌一段样本(截图核对轨迹与分级;真实运行由 `tick` 采样)。
    pub(crate) fn demo(&mut self) {
        self.samples.clear();
        for index in 0..CAPACITY {
            // 12~20ms 的起伏,夹几帧超两倍预算的尖峰。
            let wave = 12. + (index as f32 * 0.35).sin().abs() * 8.;
            self.samples
                .push_back(if index % 17 == 0 { 38. } else { wave });
        }
    }

    fn stats(&self) -> Option<Stats> {
        let count = self.samples.len();
        if count == 0 {
            return None;
        }
        let frame = self.samples.iter().sum::<f32>() / count as f32;
        let mut sorted: Vec<f32> = self.samples.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let index = ((count as f32 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(count - 1);
        let drop =
            self.samples.iter().filter(|ms| **ms > BUDGET_MS).count() as f32 / count as f32 * 100.;
        Some(Stats {
            max_fps: if frame > 0. { 1000. / frame } else { 0. },
            frame,
            p95: sorted[index],
            drop,
        })
    }
}

/// 预算分级:预算内绿、两倍内琥珀、以上红(原版 fps-fps 的同一口径)。
fn tone(ms: f32, theme: &cpui::Theme) -> Color {
    if ms <= BUDGET_MS {
        theme.success
    } else if ms <= BUDGET_MS * 2. {
        theme.warning
    } else {
        theme.danger
    }
}

/// 根层挂载:开关打开时在右下角画卡片(任何页面之上)。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    if !app.show_fps {
        return;
    }
    let stats = app.hud.stats();
    let expanded = app.hud.expanded;
    let samples: Vec<f32> = app.hud.samples.iter().copied().collect();

    let theme = ui.theme();
    let (background, border) = (theme.surface, theme.border);
    let muted = theme.muted_foreground;
    let danger = theme.danger;

    let (value, value_tone) = match stats {
        Some(stats) => (format!("{:.0}", stats.max_fps), tone(stats.frame, &theme)),
        None => ("--".to_owned(), muted),
    };

    let (_, response) = ui
        .column()
        .absolute()
        .right(INSET)
        .bottom(INSET)
        .rounded(10.)
        .border(1, border)
        .bg(background)
        .shadow_lg()
        .children_with_response(|ui| {
            if expanded {
                card(ui, stats, &value, value_tone, &samples, muted, danger);
            } else {
                ui.row()
                    .items_center()
                    .gap(5.)
                    .padding(cpui::Edges::all(9.))
                    .children(|ui| {
                        ui.text(value.to_owned())
                            .font_semibold()
                            .text_size(15.)
                            .text_color(value_tone)
                            .tabular_nums(true);
                        ui.text("FPS").text_size(10.).text_color(muted);
                    });
            }
        });
    if response.clicked() {
        app.hud.expanded = !expanded;
    }
}

/// 展开态:标题 + 三项读数 + 轨迹。
#[allow(clippy::too_many_arguments)]
fn card(
    ui: &mut Ui<'_>,
    stats: Option<Stats>,
    value: &str,
    value_tone: Color,
    samples: &[f32],
    muted: Color,
    danger: Color,
) {
    let theme = ui.theme();
    ui.column()
        .w(WIDTH)
        .padding(cpui::Edges::all(PAD))
        .gap(8.)
        .children(|ui| {
            ui.row().items_center().gap(6.).children(|ui| {
                ui.text("MAX").text_size(10.).text_color(muted);
                ui.text(value.to_owned())
                    .font_semibold()
                    .text_size(22.)
                    .text_color(value_tone)
                    .tabular_nums(true);
                ui.text("FPS").text_size(10.).text_color(muted);
            });
            let (frame, p95, drop) = match stats {
                Some(stats) => (
                    format!("{:.1} ms", stats.frame),
                    format!("{:.1} ms", stats.p95),
                    format!("{:.1}%", stats.drop),
                ),
                None => ("--".to_owned(), "--".to_owned(), "--".to_owned()),
            };
            let frame_tone = stats.map_or(muted, |s| tone(s.frame, &theme));
            let p95_tone = stats.map_or(muted, |s| tone(s.p95, &theme));
            let drop_tone = if stats.is_some_and(|s| s.drop > 0.) {
                danger
            } else {
                muted
            };
            reading(ui, "FRAME", &frame, frame_tone, muted);
            reading(ui, "P95", &p95, p95_tone, muted);
            reading(ui, "DROP", &drop, drop_tone, muted);

            let width = WIDTH - PAD * 2.;
            let samples = samples.to_vec();
            ui.canvas(width, TRACK_H).paint(move |p| {
                let bar = width / CAPACITY as f32;
                for (index, ms) in samples.iter().enumerate() {
                    let height = (ms / (BUDGET_MS * 2.)).min(1.) * (TRACK_H - 2.);
                    let x = index as f32 * bar;
                    p.rect(
                        Rect::new(x, TRACK_H - height, bar.max(1.), height),
                        tone(*ms, p.theme()),
                    );
                }
            });
        });
}

/// 一行读数:标签在左、值在右(等宽数字,右对齐)。
fn reading(ui: &mut Ui<'_>, label: &str, value: &str, color: Color, muted: Color) {
    ui.row()
        .w_fill()
        .items_center()
        .justify_between()
        .children(|ui| {
            ui.text(label.to_owned()).text_size(10.).text_color(muted);
            ui.text(value.to_owned())
                .mono()
                .tabular_nums(true)
                .text_size(11.)
                .text_color(color)
                .text_align(Align::End);
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn only_active_frames_become_samples() {
        let mut hud = FpsHud::new();
        let start = Instant::now();
        hud.tick(Some(start), true);
        hud.tick(Some(start + Duration::from_millis(16)), true);
        // 同一时刻的重绘(测试 harness、0ms 间隔)不算一帧。
        hud.tick(Some(start + Duration::from_millis(16)), true);
        // 空闲间隙不折算成「慢帧」。
        hud.tick(Some(start + Duration::from_millis(516)), true);
        assert_eq!(hud.samples.len(), 1);
        assert!((hud.samples[0] - 16.0).abs() < 0.01);
        // 关闭时清空,重新打开从零采样。
        hud.tick(Some(start + Duration::from_millis(532)), false);
        assert!(hud.samples.is_empty());
        assert!(hud.last.is_none());
    }

    #[test]
    fn stats_report_mean_p95_and_drop_rate() {
        let mut hud = FpsHud::new();
        for ms in [10., 10., 10., 40.] {
            hud.samples.push_back(ms);
        }
        let stats = hud.stats().expect("samples are present");
        assert!((stats.frame - 17.5).abs() < 0.01);
        assert!((stats.max_fps - 1000. / 17.5).abs() < 0.01);
        assert_eq!(stats.p95, 40.);
        assert!((stats.drop - 25.).abs() < 0.01);
    }
}
