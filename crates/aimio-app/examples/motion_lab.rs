//! 布局过渡手感原型(Phase-2 W3;architecture/03-motion-library「布局过渡」)。
//!
//! 独立 cpui 窗口 + 简化方块卡,不接真实宫格;所有者在这里调弹簧参数与缩放策略,
//! 定稿后参数提炼进 `ui/motion/layout.rs` 并接宫格。
//!
//! **与真实宫格同一套几何**:固定 9 张卡,卡片大小只由窗口**宽度**决定(高度只影响可见行数/
//! 滚动);拖动窗口边缘时卡片先随宽度变大/变小,到达列数阈值后列数 +1/-1 并整体重排
//! (2 列 ↔ 3 列 ↔ 4 列…)。加宽即时切列,缩窄需低于阈值 − 滞后带才回退(滞后带可调)。
//!
//! ```text
//! cargo run --release -p aimio-app --example motion_lab
//! cargo run --release -p aimio-app --example motion_lab -- --shot tmp/shots/motion_lab.png
//! ```
//!
//! 试这些场景:
//! - 把窗口从约 520 宽慢慢拉宽:2 列(2×…)卡片一直变大 → 过阈值跳到 3 列(3×3)并平滑重排;
//!   再拉宽到 ≥896 → 4 列;缩窄时因滞后带会晚一点才回退;
//! - 停在阈值附近左右抖:滞后带避免列数反复横跳;
//! - 拖窗口高度 / 滚轮:只改可见行数与滚动,不触发卡片矩形过渡;
//! - 切「整卡等比缩放 / 每帧重排」与「第二调用者(仓库卡)」:调缩放策略并验证换数据源;
//! - 「位移动画」开关:开 = 卡片从旧槽位滑到新槽位;关 = x/y 直接落到新槽位、只留尺寸弹簧;
//! - 「慢放 ×0.25」观察收敛与回弹;滑杆调刚度 k / 阻尼 c / 滞后带。

use std::time::Duration;

use cpui::{Color, Font, Options, Painter, Rect, Sizing, Ui};

/// 控件区固定高度(窗口高度 = 控件区 + 画布区)。
const CONTROLS_H: f32 = 116.;
/// 行级左右内边距(与宫格 ROW_PAD 一致:24)。
const ROW_PAD: f32 = 24.;
/// 网格顶部内边距。
const GRID_PAD_Y: f32 = 16.;
/// 固定卡片数(3×3 时即 9 张;不做固定窗口内增删卡数)。
const CARD_COUNT: usize = 9;

#[derive(Clone, Copy)]
struct Spring {
    p: f32,
    to: f32,
    v: f32,
}

impl Spring {
    fn new(value: f32) -> Self {
        Self {
            p: value,
            to: value,
            v: 0.,
        }
    }

    fn retarget(&mut self, to: f32) {
        self.to = to;
    }

    /// 半隐式欧拉、每帧 4 子步、dt 由调用方 clamp(与 gallery `Spring` 同款积分)。
    fn step(&mut self, dt: f32, k: f32, c: f32, eps_p: f32, eps_v: f32) -> bool {
        if self.p == self.to && self.v == 0. {
            return false;
        }
        for _ in 0..4 {
            self.v += (k * (self.to - self.p) - c * self.v) * dt / 4.;
            self.p += self.v * dt / 4.;
        }
        if (self.p - self.to).abs() < eps_p && self.v.abs() < eps_v {
            self.p = self.to;
            self.v = 0.;
            false
        } else {
            true
        }
    }
}

struct CardAnim {
    id: usize,
    /// 本帧数据源给的目标矩形(内容坐标,不含滚动偏移)。
    target: Rect,
    x: Spring,
    y: Spring,
    w: Spring,
    h: Spring,
    moving: bool,
}

impl CardAnim {
    fn new(id: usize, target: Rect) -> Self {
        Self {
            id,
            target,
            x: Spring::new(target.x),
            y: Spring::new(target.y),
            w: Spring::new(target.w),
            h: Spring::new(target.h),
            moving: false,
        }
    }
}

struct Lab {
    stiffness: f32,
    damping: f32,
    /// 列数滞后带(像素):加宽即时切列,缩窄需低于阈值 − 滞后带。
    hysteresis: f32,
    /// true = 按目标尺寸排版后整卡等比缩放;false = 每帧按当前矩形重排(对照用)。
    whole_scale: bool,
    /// 慢放 ×0.25(只缩 dt,方便观察收敛与回弹节奏)。
    slow: bool,
    /// 位移动画(x/y):关 = 列数重排时卡片直接落到新槽位,只保留尺寸弹簧(对照手感)。
    move_anim: bool,
    /// 第二调用者:另一组数据(仓库卡,正方形目标矩形 + 另一种强调色 + 24 间距)。
    second_caller: bool,
    /// 当前列数(None = 首帧按窗口宽初始化);由窗口宽度与滞后带更新。
    cols: Option<usize>,
    /// 滚动偏移(内容坐标 → 视口只需要平移绘制,不触发卡片矩形弹簧)。
    scroll: f32,
    cards: Vec<CardAnim>,
    last: Option<Duration>,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            stiffness: 300.,
            damping: 28.,
            hysteresis: 24.,
            whole_scale: true,
            slow: false,
            move_anim: true,
            second_caller: false,
            cols: None,
            scroll: 0.,
            cards: Vec::new(),
            last: None,
        }
    }
}

impl Lab {
    fn gap(&self) -> f32 {
        // 与宫格同一套:有文件夹层 24 / 纯文档层 16。
        if self.second_caller { 24. } else { 16. }
    }

    fn aspect(&self) -> f32 {
        // 浏览卡 1.2;仓库卡(第二调用者)正方形 1.0。
        if self.second_caller { 1.0 } else { 1.2 }
    }

    fn body_width(width: f32) -> f32 {
        (width - ROW_PAD * 2.).max(160.)
    }

    /// 宫格同一套列数公式(`gallery::grid_geometry`):
    /// 宽 ≥4 列走 240 目标宽;否则 160 目标宽、1~3 列。
    fn columns_for(body: f32, gap: f32) -> usize {
        let capacity = |width: f32| ((body + gap) / (width + gap)).floor() as usize;
        if capacity(200.) >= 4 {
            capacity(240.).max(4)
        } else {
            capacity(160.).clamp(1, 3)
        }
    }

    /// 列数切换带滞后:加宽即时切到更多列;缩窄时需要低于阈值 − 滞后带才回退。
    fn update_cols(&mut self, body: f32) {
        let gap = self.gap();
        let natural = Self::columns_for(body, gap);
        let current = match self.cols {
            Some(cols) => cols,
            None => {
                self.cols = Some(natural);
                return;
            }
        };
        if natural > current {
            self.cols = Some(natural);
        } else if natural < current {
            let narrow = Self::columns_for(body + self.hysteresis.max(0.), gap);
            if narrow < current {
                self.cols = Some(narrow);
            }
        }
    }

    fn card_width(&self, width: f32, cols: usize) -> f32 {
        let body = Self::body_width(width);
        let gap = self.gap();
        ((body - gap * (cols - 1) as f32) / cols as f32)
            .floor()
            .max(1.)
    }

    /// 固定 9 张卡的目标矩形(内容坐标):行高 = 卡宽 × 比例;左对齐 + 24 行边距。
    fn targets(&self, width: f32, cols: usize) -> (Vec<Rect>, f32) {
        let gap = self.gap();
        let card_w = self.card_width(width, cols);
        let card_h = card_w * self.aspect();
        let targets = (0..CARD_COUNT)
            .map(|id| {
                let (col, row) = (id % cols, id / cols);
                Rect::new(
                    ROW_PAD + col as f32 * (card_w + gap),
                    GRID_PAD_Y + row as f32 * (card_h + gap),
                    card_w,
                    card_h,
                )
            })
            .collect();
        let rows = CARD_COUNT.div_ceil(cols);
        let content_h =
            GRID_PAD_Y * 2. + rows as f32 * card_h + (rows.saturating_sub(1)) as f32 * gap;
        (targets, content_h)
    }

    /// 推进全部卡片弹簧并绘制;返回是否仍在动(需要下一帧)。
    fn draw(&mut self, p: &mut Painter<'_>, now: Duration, scroll_delta: f32) -> bool {
        let raw = self
            .last
            .map(|last| now.saturating_sub(last).as_secs_f32())
            .unwrap_or(1. / 60.);
        self.last = Some(now);
        let dt = (raw.clamp(0.001, 0.032)) * if self.slow { 0.25 } else { 1. };
        let (k, c) = (self.stiffness, self.damping);

        let (cw, ch) = p.size();
        let body = Self::body_width(cw);
        self.update_cols(body);
        let cols = self.cols.unwrap_or(1);
        let (targets, content_h) = self.targets(cw, cols);
        // 滚动只平移绘制:卡片目标矩形与弹簧留在内容坐标,不因滚动触发重排。
        let max_scroll = (content_h - ch).max(0.);
        self.scroll = (self.scroll - scroll_delta).clamp(0., max_scroll);

        if self.cards.len() != CARD_COUNT {
            self.cards = (0..CARD_COUNT)
                .map(|id| CardAnim::new(id, targets[id]))
                .collect();
        }
        let mut moving = false;
        for (id, card) in self.cards.iter_mut().enumerate() {
            let target = targets[id];
            card.target = target;
            card.x.retarget(target.x);
            card.y.retarget(target.y);
            card.w.retarget(target.w);
            card.h.retarget(target.h);
            let mut moving_card = if self.move_anim {
                card.x.step(dt, k, c, 0.05, 0.5)
            } else {
                // 关闭位移:x/y 直接到新槽位,不再有飞行/排序感;尺寸仍走弹簧。
                card.x.p = target.x;
                card.x.to = target.x;
                card.x.v = 0.;
                false
            };
            moving_card |= if self.move_anim {
                card.y.step(dt, k, c, 0.05, 0.5)
            } else {
                card.y.p = target.y;
                card.y.to = target.y;
                card.y.v = 0.;
                false
            };
            moving_card |= card.w.step(dt, k, c, 0.05, 0.5);
            moving_card |= card.h.step(dt, k, c, 0.05, 0.5);
            card.moving = moving_card;
            moving |= moving_card;
        }

        // 绘制:在画布内自绘简化卡(圆角块 + 标题 + 缩略条);目标尺寸排版,整卡缩放。
        let theme = p.theme();
        let (surface, border, ink, muted) = (
            theme.surface,
            theme.border,
            theme.foreground,
            theme.muted_foreground,
        );
        let accent = if self.second_caller {
            Color::hex(0x0d9488)
        } else {
            theme.accent
        };
        for card in &self.cards {
            let rect = Rect::new(
                card.x.p,
                card.y.p - self.scroll,
                card.w.p.max(1.),
                card.h.p.max(1.),
            );
            let scale = if self.whole_scale {
                (rect.w / card.target.w).clamp(0.05, 2.)
            } else {
                1.
            };
            let radius = 14. * scale;
            p.rounded(rect, radius, border);
            let inset = 1.5 * scale;
            let inner = Rect::new(
                rect.x + inset,
                rect.y + inset,
                (rect.w - inset * 2.).max(0.),
                (rect.h - inset * 2.).max(0.),
            );
            p.rounded(inner, (radius - inset).max(0.), surface);
            let bar = 4. * scale;
            p.rounded(
                Rect::new(
                    rect.x + 14. * scale,
                    rect.y + 12. * scale,
                    (rect.w - 28. * scale).max(0.),
                    bar,
                ),
                bar / 2.,
                accent,
            );
            let title = if self.second_caller {
                format!("仓库 {:02}", card.id + 1)
            } else {
                format!("文档 {:02}", card.id + 1)
            };
            let title_font = Font::ui((15. * scale).max(1.)).bold();
            p.text(
                title_font,
                (rect.x + 14. * scale, rect.y + 24. * scale),
                &title,
                ink,
            );
            let inner_w = if self.whole_scale {
                (card.target.w - 28.) * scale
            } else {
                (rect.w - 28.).max(0.)
            };
            for line in 0..3 {
                let frac = [0.86, 0.64, 0.44][line];
                let line_h = (5. * scale).max(1.);
                p.rounded(
                    Rect::new(
                        rect.x + 14. * scale,
                        rect.y + (52. + line as f32 * 15.) * scale,
                        inner_w * frac,
                        line_h,
                    ),
                    line_h / 2.,
                    muted.alpha(0.35),
                );
            }
        }
        moving
    }
}

impl cpui::App for Lab {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let width = ui.window_size().0;
        // 先用当前窗口宽更新列数,状态行显示本帧几何。
        self.update_cols(Self::body_width(width));
        let cols = self.cols.unwrap_or(1);
        let card_w = self.card_width(width, cols);
        let now = ui.elapsed();
        let scroll_delta = ui.input().scroll;
        ui.column().w_fill().h_fill().children(|ui| {
            ui.column()
                .w_fill()
                .h(CONTROLS_H)
                .px(16.)
                .pt(8.)
                .gap(6.)
                .overflow_hidden()
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8.).children(|ui| {
                        ui.checkbox(&mut self.second_caller, "第二调用者（仓库卡）");
                        ui.checkbox(&mut self.whole_scale, "整卡等比缩放");
                        ui.checkbox(&mut self.move_anim, "位移动画");
                        ui.checkbox(&mut self.slow, "慢放 ×0.25");
                    });
                    ui.row().w_fill().items_center().gap(8.).children(|ui| {
                        ui.text("k");
                        ui.slider(&mut self.stiffness, 120.0..=520.0)
                            .step(10.0)
                            .w(110.);
                        ui.text(format!("{:.0}", self.stiffness));
                        ui.text("c");
                        ui.slider(&mut self.damping, 8.0..=40.0).step(1.0).w(80.);
                        ui.text(format!("{:.0}", self.damping));
                        ui.text("滞后带");
                        ui.slider(&mut self.hysteresis, 0.0..=80.0).step(4.0).w(70.);
                        ui.text(format!("{:.0}px", self.hysteresis));
                    });
                    ui.row().w_fill().items_center().gap(8.).children(|ui| {
                        let source = if self.second_caller {
                            "仓库卡(方/距24)"
                        } else {
                            "浏览卡(1.2/距16)"
                        };
                        ui.text(format!(
                            "窗口宽 {width:.0} · {cols} 列 · 卡宽 {card_w:.0} · {source}"
                        ))
                        .muted();
                        ui.spacer();
                        ui.text("拖窗口边缘试列数阈值 · 滚轮滚动").muted();
                    });
                });
            ui.column().w_fill().h_fill().children(|ui| {
                let mut moving = false;
                let state = &mut *self;
                ui.canvas(Sizing::FILL, Sizing::FILL).paint(|p| {
                    moving = state.draw(p, now, scroll_delta);
                });
                if moving {
                    ui.request_repaint();
                }
            });
        });
    }
}

fn main() -> Result<(), cpui::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(index) = args.iter().position(|arg| arg == "--shot") {
        let out = args
            .get(index + 1)
            .cloned()
            .unwrap_or_else(|| "tmp/shots/motion_lab.png".to_owned());
        let setup = cpui_test::Setup::new()
            .size(520, 930)
            .theme(aimio_app::theme(false))
            .fonts(cpui::FontSet::default())
            .motion(true);
        let mut harness = cpui_test::Harness::with(setup, Lab::default());
        harness.advance(Duration::from_secs(2));
        assert_eq!(harness.app.cols, Some(2), "520 宽应落 2 列");
        // 拉宽跨阈值:2 → 3 → 4 列;回退时有滞后带(545 仍留 3 列,505 才回 2 列)。
        harness.resize(700, 930);
        harness.advance(Duration::from_secs(2));
        assert_eq!(harness.app.cols, Some(3), "700 宽应落 3 列(3×3)");
        harness.resize(950, 930);
        harness.advance(Duration::from_secs(2));
        assert_eq!(harness.app.cols, Some(4), "950 宽应落 4 列");
        harness.resize(700, 930);
        harness.advance(Duration::from_secs(2));
        harness.resize(545, 930);
        harness.advance(Duration::from_secs(2));
        assert_eq!(harness.app.cols, Some(3), "滞后带内 545 宽保持 3 列");
        harness.resize(505, 930);
        harness.advance(Duration::from_secs(2));
        assert_eq!(harness.app.cols, Some(2), "505 宽低于阈值−滞后带才回 2 列");
        harness.resize(700, 930);
        harness.advance(Duration::from_secs(2));

        let image = harness.snapshot();
        let rgba: Vec<u8> = image
            .pixels
            .iter()
            .flat_map(|&pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8, 0xff])
            .collect();
        let path = std::path::PathBuf::from(&out);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(
            &path,
            cpui_render::png::encode(image.width, image.height, &rgba),
        )
        .expect("write png");
        println!("motion_lab → {out}");
        return Ok(());
    }
    let options = Options::new("Aimio Motion Lab")
        .size(520, 930)
        .min_size(420, 560)
        .centered();
    cpui::run(options, Lab::default())
}
