//! 布局过渡手感原型(Phase-2 W3;architecture/03-motion-library「布局过渡」)。
//!
//! 独立 cpui 窗口 + 简化方块卡,不接真实宫格;所有者在这里调弹簧参数与缩放策略,
//! 定稿后参数提炼进 `ui/motion/layout.rs` 并接宫格。
//!
//! ```text
//! cargo run --release -p aimio-app --example motion_lab
//! cargo run --release -p aimio-app --example motion_lab -- --shot tmp/shots/motion_lab.png
//! ```
//!
//! 试这些场景:
//! - 点 4 / 9 / 16 张(或按 ← / →):增删卡 + 列数变化 + 反向 retarget;
//! - 点「反向 4↔16」或快速连点:弹簧保留速度中途换向;
//! - 拖窗口边缘:目标矩形每帧重算,弹簧追当前目标(不播固定时长动画);
//! - 切「整卡等比缩放 / 每帧重排」与「第二调用者(仓库卡)」:调缩放策略并验证换数据源;
//! - 「慢放 ×0.25」观察收敛与回弹;滑杆调刚度 k / 阻尼 c。
//!
//! 参数定稿后请把 k / c、缩放策略、窗口拉伸手感结论告知实现者(或记入本文顶部下方)。

use std::time::Duration;

use cpui::{Color, Font, Options, Painter, Rect, Sizing, Ui};

/// 控件区固定高度(窗口高度 = 控件区 + 画布区)。
const CONTROLS_H: f32 = 104.;
/// 卡片间距(与宫格网格一致:24)。
const GAP: f32 = 24.;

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
    present: bool,
    /// 数据源给的目标矩形(本帧网格几何)。
    target: Rect,
    x: Spring,
    y: Spring,
    w: Spring,
    h: Spring,
    /// 出现 / 消失比例(0..1;新增从 0 起,移除到 0 后回收数据)。
    appear: Spring,
    moving: bool,
}

impl CardAnim {
    fn new(id: usize, target: Rect) -> Self {
        let w = target.w * 0.9;
        let h = target.h * 0.9;
        let (cx, cy) = (target.x + target.w / 2., target.y + target.h / 2.);
        Self {
            id,
            present: true,
            target,
            x: Spring::new(cx - w / 2.),
            y: Spring::new(cy - h / 2.),
            w: Spring::new(w),
            h: Spring::new(h),
            appear: Spring::new(0.),
            moving: true,
        }
    }
}

struct Lab {
    count: usize,
    stiffness: f32,
    damping: f32,
    /// true = 按目标尺寸排版后整卡等比缩放;false = 每帧按当前矩形重排(对照用)。
    whole_scale: bool,
    /// 慢放 ×0.25(只缩 dt,方便观察收敛与回弹节奏)。
    slow: bool,
    /// 第二调用者:另一组数据(仓库卡,正方形目标矩形 + 另一种强调色)。
    second_caller: bool,
    cards: Vec<CardAnim>,
    last: Option<Duration>,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            count: 9,
            stiffness: 300.,
            damping: 28.,
            whole_scale: true,
            slow: false,
            second_caller: false,
            cards: Vec::new(),
            last: None,
        }
    }
}

impl Lab {
    /// 目标网格:数量决定列数(2/3/4),窗口宽高每帧重算目标矩形(连续过渡)。
    fn targets(&self, width: f32, height: f32) -> Vec<Rect> {
        let cols = (self.count as f32).sqrt().round() as usize;
        let rows = self.count.div_ceil(cols);
        let aspect = if self.second_caller { 1.0 } else { 1.2 };
        let area_w = (width - 48.).max(120.);
        let area_h = (height - 16. - 24.).max(120.);
        let from_w = (area_w - GAP * (cols - 1) as f32) / cols as f32;
        let from_h = ((area_h - GAP * (rows - 1) as f32) / rows as f32) / aspect;
        let card_w = from_w.min(from_h).floor().clamp(60., 280.);
        let card_h = card_w * aspect;
        let grid_w = card_w * cols as f32 + GAP * (cols - 1) as f32;
        let origin_x = (width - grid_w) / 2.;
        (0..self.count)
            .map(|id| {
                let (col, row) = (id % cols, id / cols);
                Rect::new(
                    origin_x + col as f32 * (card_w + GAP),
                    16. + row as f32 * (card_h + GAP),
                    card_w,
                    card_h,
                )
            })
            .collect()
    }

    /// 推进全部卡片弹簧并绘制;返回是否仍在动(需要下一帧)。
    fn draw(&mut self, p: &mut Painter<'_>, now: Duration) -> bool {
        let raw = self
            .last
            .map(|last| now.saturating_sub(last).as_secs_f32())
            .unwrap_or(1. / 60.);
        self.last = Some(now);
        let dt = (raw.clamp(0.001, 0.032)) * if self.slow { 0.25 } else { 1. };
        let (k, c) = (self.stiffness, self.damping);

        let (cw, ch) = p.size();
        let targets = self.targets(cw, ch);
        // 数据源:新增 id 从目标位置附近 0.9 倍 + 透明 0 出现;移除卡写到 0.9 倍 + 透明 0 后回收。
        let existing: Vec<usize> = self.cards.iter().map(|card| card.id).collect();
        for (id, &rect) in targets.iter().enumerate() {
            if !existing.contains(&id) {
                self.cards.push(CardAnim::new(id, rect));
            }
        }
        for card in &mut self.cards {
            card.present = card.id < targets.len();
        }
        let mut moving = false;
        for card in &mut self.cards {
            if card.present {
                let target = targets[card.id];
                card.target = target;
                card.x.retarget(target.x);
                card.y.retarget(target.y);
                card.w.retarget(target.w);
                card.h.retarget(target.h);
                card.appear.retarget(1.);
            } else {
                let t = card.target;
                card.x.retarget(t.x + t.w * 0.05);
                card.y.retarget(t.y + t.h * 0.05);
                card.w.retarget(t.w * 0.9);
                card.h.retarget(t.h * 0.9);
                card.appear.retarget(0.);
            }
            let mut moving_card = card.x.step(dt, k, c, 0.05, 0.5);
            moving_card |= card.y.step(dt, k, c, 0.05, 0.5);
            moving_card |= card.w.step(dt, k, c, 0.05, 0.5);
            moving_card |= card.h.step(dt, k, c, 0.05, 0.5);
            moving_card |= card.appear.step(dt, k, c, 0.002, 0.02);
            card.moving = moving_card;
            moving |= moving_card;
        }
        self.cards
            .retain(|card| card.present || card.moving || card.appear.p > 0.01);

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
            let alpha = card.appear.p.clamp(0., 1.);
            if alpha <= 0.01 {
                continue;
            }
            let rect = Rect::new(card.x.p, card.y.p, card.w.p.max(1.), card.h.p.max(1.));
            let scale = if self.whole_scale {
                (rect.w / card.target.w).clamp(0.05, 2.)
            } else {
                1.
            };
            let radius = 14. * scale;
            p.rounded(rect, radius, border.alpha(alpha));
            let inset = 1.5 * scale;
            let inner = Rect::new(
                rect.x + inset,
                rect.y + inset,
                (rect.w - inset * 2.).max(0.),
                (rect.h - inset * 2.).max(0.),
            );
            p.rounded(inner, (radius - inset).max(0.), surface.alpha(alpha));
            // 顶部一条强调色细条 + 标题 + 三行缩略条(简化卡内容)。
            let bar = 4. * scale;
            p.rounded(
                Rect::new(
                    rect.x + 14. * scale,
                    rect.y + 12. * scale,
                    (rect.w - 28. * scale).max(0.),
                    bar,
                ),
                bar / 2.,
                accent.alpha(alpha),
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
                ink.alpha(alpha),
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
                    muted.alpha(0.35 * alpha),
                );
            }
        }
        moving
    }
}

impl cpui::App for Lab {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if ui.key_pressed(cpui::Key::Left) {
            self.count = match self.count {
                16 => 9,
                _ => 4,
            };
        }
        if ui.key_pressed(cpui::Key::Right) {
            self.count = match self.count {
                4 => 9,
                _ => 16,
            };
        }
        let now = ui.elapsed();
        ui.column().w_fill().h_fill().children(|ui| {
            ui.column()
                .w_fill()
                .h(CONTROLS_H)
                .px(16.)
                .pt(10.)
                .gap(8.)
                .overflow_hidden()
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8.).children(|ui| {
                        for (label, count) in [("4 张", 4usize), ("9 张", 9), ("16 张", 16)] {
                            let button = ui.button(label);
                            let button = if self.count == count {
                                button.primary()
                            } else {
                                button
                            };
                            if button.clicked() {
                                self.count = count;
                            }
                        }
                        if ui.button("反向 4↔16").clicked() {
                            self.count = if self.count == 4 { 16 } else { 4 };
                        }
                        ui.checkbox(&mut self.second_caller, "第二调用者（仓库卡）");
                        ui.checkbox(&mut self.slow, "慢放 ×0.25");
                        ui.text("← → 切数量 · 拖窗口看连续跟随").muted();
                    });
                    ui.row().w_fill().items_center().gap(12.).children(|ui| {
                        ui.text("刚度 k");
                        ui.slider(&mut self.stiffness, 120.0..=520.0)
                            .step(10.0)
                            .w(150.);
                        ui.text(format!("{:.0}", self.stiffness));
                        ui.text("阻尼 c");
                        ui.slider(&mut self.damping, 8.0..=40.0).step(1.0).w(120.);
                        ui.text(format!("{:.0}", self.damping));
                        ui.checkbox(&mut self.whole_scale, "整卡等比缩放");
                        let source = if self.second_caller {
                            "仓库卡(方)"
                        } else {
                            "浏览卡(1.2)"
                        };
                        ui.text(format!(
                            "{} 张 · {} · {}",
                            self.count,
                            if self.whole_scale { "缩放" } else { "重排" },
                            source
                        ))
                        .muted();
                    });
                });
            ui.column().w_fill().h_fill().children(|ui| {
                let mut moving = false;
                let state = &mut *self;
                ui.canvas(Sizing::FILL, Sizing::FILL).paint(|p| {
                    moving = state.draw(p, now);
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
            .size(1100, 760)
            .theme(aimio_app::theme(false))
            .fonts(cpui::FontSet::default())
            .motion(true);
        let mut harness = cpui_test::Harness::with(setup, Lab::default());
        harness.advance(Duration::from_secs(2));
        // 自检走一遍增删与反向 retarget(9→4→16→9):移除卡 id 越界与恢复路径都覆盖。
        harness.app.count = 4;
        harness.advance(Duration::from_secs(2));
        harness.app.count = 16;
        harness.advance(Duration::from_secs(2));
        harness.app.count = 9;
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
        .size(1100, 760)
        .min_size(640, 520)
        .centered();
    cpui::run(options, Lab::default())
}
