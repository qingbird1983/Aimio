//! Q-024 探针（可复验，不入发布产物）：宫格缩略图用 `TextView` + 0.28 字号实时排版的成本。
//!
//! 跑法（先 `cargo xtask samples` 生成长文样本）：
//!   cargo run --release -p aimio-app --example gallery_probe -- tmp/samples/long.md 8192
//!   第三个参数是 hold：窗口静置 12 秒供截屏，不滚动。
//!
//! 测量：20 张卡的 `TextViewState` 构造、首屏绘制、程序化滚动 180 帧的帧耗（GPUI 自己的
//! frame trace，与 gpui-fps HUD 同源）。每行 4 卡包在一个独立实体里、用 `AnyView::cached`
//! 复用渲染结果——这就是 `phase-2-gallery.md` §1 定下的实装口径。

use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::component::{
    ActiveTheme as _, VirtualListScrollHandle, h_flex,
    text::{TextView, TextViewState},
    v_virtual_list,
};
use gpui_kit::gpui::{
    AnyView, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Render,
    StyleRefinement, Styled as _, Window, WindowBounds, WindowId, WindowOptions, div, point, px,
    size,
};

/// 卡片几何照视觉重做 §4：col_w 260、卡高 1.2 倍、行间距 16。
const CARD_W: f32 = 260.;
const CARD_H: f32 = 312.;
const GAP: f32 = 16.;
const COLUMNS: usize = 4;
const CARDS: usize = 20;
/// 缩略图字号系数（正文 15 × 0.28）。
const SCALE: f32 = 0.28;
/// 每卡前缀：默认 8KB；第二个参数可扫 2/4/8KB。
const DEFAULT_EXCERPT_BYTES: usize = 8 * 1024;
/// 滚动 180 帧；每帧 4px。
const SCROLL_FRAMES: usize = 180;
const SCROLL_STEP: f32 = 4.;

/// 一行 4 张缩略卡：整行独立实体，渲染结果按 `AnyView::cached` 缓存。
/// 不缓存时滚动会逐帧重排 4 张可见卡（8KB 前缀实测 42ms/帧）。
struct ThumbRow {
    states: Vec<Entity<TextViewState>>,
}

impl Render for ThumbRow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .w(px(CARD_W * COLUMNS as f32 + GAP * (COLUMNS as f32 - 1.)))
            .gap(px(GAP))
            .children(self.states.iter().map(|state| {
                div()
                    .w(px(CARD_W))
                    .h(px(CARD_H))
                    .flex_none()
                    .rounded(px(32.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .p(px(18.))
                    .overflow_hidden()
                    // 0.28 系数靠祖先字号继承：TextView 的正文 / 标题按它等比缩放。
                    .text_size(px(15. * SCALE))
                    .child(TextView::new(state).max_lines(40))
            }))
    }
}

struct Probe {
    rows: Vec<Entity<ThumbRow>>,
    hold: bool,
    item_sizes: Rc<Vec<gpui_kit::gpui::Size<gpui_kit::gpui::Pixels>>>,
    scroll_handle: VirtualListScrollHandle,
    collector: gpui_kit::gpui::profiler::FrameTimingCollector,
    window_id: Option<WindowId>,
    draws: Vec<Duration>,
    started: Instant,
    probe_started: bool,
}

impl Probe {
    fn new(excerpts: &[String], hold: bool, window: &Window, cx: &mut Context<Self>) -> Self {
        let started = Instant::now();
        let row_count = CARDS.div_ceil(COLUMNS);
        let rows: Vec<_> = (0..row_count)
            .map(|row| {
                cx.new(|cx| ThumbRow {
                    states: (0..COLUMNS)
                        .map(|column| {
                            let text = &excerpts[(row * COLUMNS + column).min(excerpts.len() - 1)];
                            cx.new(|cx| TextViewState::markdown(text, cx))
                        })
                        .collect(),
                })
            })
            .collect();
        println!(
            "state construction ({} cards): {:.2} ms",
            rows.len() * COLUMNS,
            ms(started.elapsed())
        );

        let item_sizes: Vec<_> = (0..rows.len())
            .map(|_| size(px(CARD_W * COLUMNS as f32 + GAP * 3.), px(CARD_H + GAP)))
            .collect();
        let mut collector = gpui_kit::gpui::profiler::FrameTimingCollector::new();
        let _ = collector.collect_unseen();

        Self {
            rows,
            hold,
            item_sizes: Rc::new(item_sizes),
            scroll_handle: VirtualListScrollHandle::new(),
            collector,
            window_id: Some(window.window_handle().window_id()),
            draws: Vec::new(),
            started,
            probe_started: false,
        }
    }

    fn drain(&mut self) {
        let Some(window_id) = self.window_id else {
            return;
        };
        for event in self.collector.collect_unseen() {
            if let gpui_kit::gpui::profiler::FrameEvent::Draw(timing) = event
                && timing.window_id == window_id
            {
                self.draws.push(timing.draw_duration());
            }
        }
    }

    fn start_probe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hold = self.hold;
        cx.spawn_in(window, async move |this, cx| {
            if hold {
                // 截图模式：窗口静置 12 秒供外部截屏，然后退出。
                cx.background_executor()
                    .timer(Duration::from_secs(12))
                    .await;
                std::process::exit(0);
            }
            // 给后台解析与首轮排版留时间，再读首屏帧并开始计滚动帧。
            cx.background_executor()
                .timer(Duration::from_millis(1200))
                .await;
            let startup = this
                .update(cx, |this, _| {
                    this.drain();
                    let first = this.draws.first().copied();
                    let count = this.draws.len();
                    this.draws.clear();
                    (first, count)
                })
                .ok();
            if let Some((Some(first), count)) = startup {
                println!(
                    "startup: {count} frames before scroll, first draw {:.2} ms",
                    ms(first)
                );
            }
            let handle = this
                .read_with(cx, |this, _| this.scroll_handle.clone())
                .expect("probe alive");
            let mut y = 0.;
            for _ in 0..SCROLL_FRAMES {
                y = (y + SCROLL_STEP) % (CARD_H + GAP);
                handle.set_offset(point(px(0.), px(y)));
                // 逐帧推进：每帧都换滚动位置，逼出可见行的重排。
                if this
                    .update(cx, |_, cx| {
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
            }
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            this.update(cx, |this, _| {
                this.drain();
                report(&this.draws, this.started.elapsed());
                std::io::stdout().flush().ok();
                std::process::exit(0);
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Probe {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drain();
        if !self.probe_started {
            self.probe_started = true;
            self.start_probe(window, cx);
        }
        let entity = cx.entity();
        div().size_full().p(px(24.)).child(
            v_virtual_list(
                entity,
                "gallery-probe",
                self.item_sizes.clone(),
                move |this, range, _window, _cx| {
                    range
                        .map(|row| {
                            let view: AnyView = this.rows[row].clone().into();
                            view.cached(StyleRefinement::default())
                        })
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&self.scroll_handle),
        )
    }
}

fn report(draws: &[Duration], total: Duration) {
    if draws.is_empty() {
        println!("no frame samples collected");
        return;
    }
    let mut sorted: Vec<Duration> = draws.to_vec();
    sorted.sort_unstable();
    let percentile = |p: f32| {
        let rank = (p * (sorted.len() - 1) as f32).round() as usize;
        sorted[rank]
    };
    let over = sorted
        .iter()
        .filter(|d| **d > Duration::from_micros(16_700))
        .count();
    println!("\n--- gallery probe ---");
    println!("frames: {} over {:.1} s", sorted.len(), total.as_secs_f32());
    println!(
        "draw: P50 {:.2} ms, P95 {:.2} ms, max {:.2} ms",
        ms(percentile(0.5)),
        ms(percentile(0.95)),
        ms(*sorted.last().expect("non-empty"))
    );
    println!(
        "over 16.7 ms: {}/{} ({:.0}%)",
        over,
        sorted.len(),
        over as f32 / sorted.len() as f32 * 100.
    );
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.
}

/// 读长文样本，每卡取同一段前缀（模拟从文档开头生成的缩略图）。
fn excerpts(path: &str, excerpt_bytes: usize) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let source = std::fs::read_to_string(path)?;
    let end = boundary_at_or_before(&source, excerpt_bytes);
    Ok(vec![source[..end].to_owned(); CARDS])
}

/// 从 `index` 向前找到最近的 UTF-8 字符边界（截断不能切开中文）。
fn boundary_at_or_before(source: &str, mut index: usize) -> usize {
    index = index.min(source.len());
    while index > 0 && !source.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .unwrap_or_else(|| "tmp/samples/long.md".to_owned());
    let excerpt_bytes = args
        .next()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(DEFAULT_EXCERPT_BYTES);
    let hold = args.next().as_deref() == Some("hold");
    let excerpts = excerpts(&path, excerpt_bytes).unwrap_or_else(|error| {
        eprintln!("gallery_probe: 读取 {path} 失败：{error}\n先跑 `cargo xtask samples`。");
        std::process::exit(1);
    });
    println!(
        "gallery probe: {path} → {} cards × {:.1} KB",
        CARDS,
        excerpt_bytes as f32 / 1024.
    );

    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        // 与 gpui-fps 的 FrameTraceGuard 同一开关：不开就收不到 Draw 事件。
        gpui_kit::gpui::profiler::set_trace_enabled(true);
        cx.activate(true);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.), px(0.)),
                size: size(px(1400.), px(900.)),
            })),
            ..WindowOptions::default()
        };
        // 0.13 起窗口异步打开：探测窗开不出来等同失败，等结果、错即 panic。
        let excerpts = excerpts.clone();
        let opened = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| Probe::new(&excerpts, hold, window, cx))
        });
        cx.spawn(async move |_| {
            if opened.await.is_err() {
                panic!("open probe window");
            }
        })
        .detach();
    });
}
