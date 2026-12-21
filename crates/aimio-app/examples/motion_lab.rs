//! 布局过渡手感原型(Phase-2 W3;architecture/03-motion-library「布局过渡」)。
//!
//! 独立 cpui 窗口 + 简化方块卡,不接真实宫格;所有者在这里调弹簧参数与缩放策略,
//! 定稿后参数提炼进 `ui/motion/layout.rs` 并接宫格。
//!
//! **无限画布式槽位重排(2026-12-15 所有者定调)**:
//! - 固定 9 张卡,与真实宫格同套列数几何(宽度决定列数/卡宽,高度只影响可见行数/滚动);
//! - 窗口拉宽:同列数内卡片持续放大;跨列数阈值时 **既有槽位一起回缩/放大**(网格尺寸弹簧),
//!   新出现的槽位从右侧滑入,旧槽位向右侧滑出;不做卡片按 id 飞越网格;
//! - 槽位内容直接按当前尺寸绘制(固定字号,不缩放字形):排序变化时内容瞬时替换;
//!   仅当同一槽位从「文件夹卡」切到「文档卡」时做淡入淡出;
//! - 列数切换带滞后带:加宽即时切列,缩窄需低于阈值 − 滞后带才回退(滑杆可调)。
//!
//! ```text
//! cargo run --release -p aimio-app --example motion_lab
//! cargo run --release -p aimio-app --example motion_lab -- --shot tmp/shots/motion_lab.png
//! ```
//!
//! 试这些场景:
//! - 从约 520 宽/930 高缓慢拉宽(可同时拉高):2 列槽位放大 → 过阈值既有卡回缩、右侧新槽位滑入
//!   (槽位 (1,0) 的文件夹卡淡出、文档卡淡入)→ 3×3;再拉宽到 ≥896 → 4 列;
//! - 停在阈值附近左右抖:滞后带避免列数反复横跳;
//! - 切「第二调用者(仓库卡)」:另一组几何(正方形/间距 24)与强调色;
//! - 「慢放 ×0.25」观察收敛;滑杆调 k / c / 滞后带;滚轮上下看余下槽位。

use std::time::Duration;

use cpui::{Color, Font, Options, Painter, Rect, Sizing, Ui};

/// 控件区固定高度(窗口高度 = 控件区 + 画布区)。
const CONTROLS_H: f32 = 88.;
/// 行级左右内边距(与宫格 ROW_PAD 一致:24)。
const ROW_PAD: f32 = 24.;
/// 网格顶部内边距。
const GRID_PAD_Y: f32 = 16.;
/// 固定卡片数(3×3 时即 9 张)。
const CARD_COUNT: usize = 9;
/// 文件夹卡 ↔ 文档卡切换的淡入淡出时长(秒)。
const TYPE_FADE_SECONDS: f32 = 0.18;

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

/// 槽位内容(固定数据源):前 3 张是文件夹卡,其余是文档卡。
#[derive(Clone, Copy)]
struct CardData {
    id: usize,
    dir: bool,
}

fn card_data(index: usize) -> CardData {
    CardData {
        id: index,
        dir: index < 3,
    }
}

/// 一个网格槽位(按 `(col, row)` 坐标存活,不随卡片排序移动,保证「无限画布」观感)。
struct Cell {
    col: usize,
    row: usize,
    /// 当前槽位内容(排序变化瞬时替换;文件夹↔文档切换时由 `fade_from` 做交叉淡化)。
    card: CardData,
    /// 类型切换的旧内容与进度(0..1)。
    fade_from: Option<(CardData, f32)>,
    /// 出现 / 移除滑动进度:0 = 从右侧一格处滑入/滑出,1 = 就位。
    slide: Spring,
    exiting: bool,
}

#[derive(Clone, Copy)]
struct Palette {
    surface: Color,
    border: Color,
    ink: Color,
    muted: Color,
    accent: Color,
}

/// 直接按当前槽位矩形绘制内容(固定字号,随拉大拉小重排而非缩放字形;观感近乎瞬时替换)。
fn paint_card(
    p: &mut Painter<'_>,
    rect: Rect,
    card: CardData,
    palette: Palette,
    second: bool,
    alpha: f32,
) {
    let alpha = alpha.clamp(0., 1.);
    if alpha <= 0.001 || rect.w <= 2. || rect.h <= 2. {
        return;
    }
    let accent = if card.dir {
        Color::hex(0xd97706)
    } else if second {
        Color::hex(0x0d9488)
    } else {
        palette.accent
    };
    p.rounded(rect, 14., palette.border.alpha(alpha));
    let inner = Rect::new(
        rect.x + 1.5,
        rect.y + 1.5,
        (rect.w - 3.).max(0.),
        (rect.h - 3.).max(0.),
    );
    p.rounded(inner, 12.5, palette.surface.alpha(alpha));
    // 文件夹卡加一个小 tab 形状区分类型(与文档卡切换时交叉淡化看得出变化)。
    if card.dir {
        let tab = Rect::new(rect.x + 14., rect.y + 10., (rect.w * 0.34).min(96.), 12.);
        p.rounded(tab, 4., accent.alpha(alpha));
    } else {
        p.rounded(
            Rect::new(rect.x + 14., rect.y + 12., (rect.w - 28.).max(0.), 4.),
            2.,
            accent.alpha(alpha),
        );
    }
    let title = if card.dir {
        format!("文件夹 {:02}", card.id + 1)
    } else {
        format!("文档 {:02}", card.id + 1)
    };
    let title_y = if card.dir { rect.y + 26. } else { rect.y + 24. };
    p.text(
        Font::ui(15.).bold(),
        (rect.x + 14., title_y),
        &title,
        palette.ink.alpha(alpha),
    );
    let inner_w = (rect.w - 28.).max(0.);
    for line in 0..3 {
        let frac = [0.86, 0.64, 0.44][line];
        let line_y = rect.y + 52. + line as f32 * 15.;
        if line_y + 5. > rect.bottom() - 8. {
            break;
        }
        p.rounded(
            Rect::new(rect.x + 14., line_y, inner_w * frac, 5.),
            2.5,
            palette.muted.alpha(0.35 * alpha),
        );
    }
}

struct Lab {
    stiffness: f32,
    damping: f32,
    /// 列数滞后带(像素):加宽即时切列,缩窄需低于阈值 − 滞后带。
    hysteresis: f32,
    /// 慢放 ×0.25(只缩 dt,方便观察收敛与回弹节奏)。
    slow: bool,
    /// 第二调用者:另一组数据(仓库卡,正方形目标矩形 + 另一种强调色 + 24 间距)。
    second_caller: bool,
    /// 当前列数(None = 首帧按窗口宽初始化);由窗口宽度与滞后带更新。
    cols: Option<usize>,
    /// 已同步槽位内容的列数(列数变化时才重排槽位 / 触发类型淡化)。
    synced_cols: Option<usize>,
    /// 网格卡宽的弹簧(所有既有槽位共用 → 整体一起回缩/放大,不是逐卡飞行)。
    grid_w: Spring,
    grid_h: Spring,
    /// 滚动偏移(只平移绘制,不触发槽位矩形过渡)。
    scroll: f32,
    cells: Vec<Cell>,
    last: Option<Duration>,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            stiffness: 300.,
            // 2026-12-21 所有者修订 c 40→30(拖影偏慢:k=300 临界阻尼约 34.6,30 略欠阻尼、更快)。
            damping: 30.,
            hysteresis: 24.,
            slow: false,
            second_caller: false,
            cols: None,
            synced_cols: None,
            grid_w: Spring::new(0.),
            grid_h: Spring::new(0.),
            scroll: 0.,
            cells: Vec::new(),
            last: None,
        }
    }
}

impl Lab {
    fn gap(&self) -> f32 {
        if self.second_caller { 24. } else { 16. }
    }

    fn aspect(&self) -> f32 {
        if self.second_caller { 1.0 } else { 1.2 }
    }

    fn body_width(width: f32) -> f32 {
        (width - ROW_PAD * 2.).max(160.)
    }

    /// 宫格同一套列数公式(`gallery::grid_geometry`):宽 ≥4 列走 240 目标宽,否则 160 目标宽 1~3 列。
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

    /// 列数变化时重建槽位:同名 `(col,row)` 槽位保留(一起回缩/放大);新增槽位从右侧滑入;
    /// 不再需要的槽位向右侧滑出;槽位内容按新排序瞬时替换,仅文件夹↔文档切换时触发交叉淡化。
    fn sync_cells(&mut self, cols: usize, first: bool) {
        let rows = CARD_COUNT.div_ceil(cols);
        let mut wanted: Vec<(usize, usize, CardData)> = Vec::new();
        for row in 0..rows {
            for col in 0..cols {
                let index = row * cols + col;
                if index < CARD_COUNT {
                    wanted.push((col, row, card_data(index)));
                }
            }
        }
        for &(col, row, card) in &wanted {
            if let Some(cell) = self
                .cells
                .iter_mut()
                .find(|cell| cell.col == col && cell.row == row)
            {
                if cell.exiting {
                    cell.exiting = false;
                    cell.slide.retarget(1.);
                }
                if cell.card.id != card.id {
                    if cell.card.dir != card.dir {
                        cell.fade_from = Some((cell.card, 0.));
                    } else {
                        cell.fade_from = None;
                    }
                    cell.card = card;
                }
            } else {
                let mut slide = Spring::new(if first { 1. } else { 0. });
                if !first {
                    slide.retarget(1.);
                }
                self.cells.push(Cell {
                    col,
                    row,
                    card,
                    fade_from: None,
                    slide,
                    exiting: false,
                });
            }
        }
        for cell in &mut self.cells {
            let keep = wanted
                .iter()
                .any(|&(col, row, _)| cell.col == col && cell.row == row);
            if !keep && !cell.exiting {
                cell.exiting = true;
                cell.slide.retarget(0.);
            }
        }
    }

    /// 推进弹簧与交叉淡化并绘制;返回是否仍在动(需要下一帧)。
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
        let gap = self.gap();
        let aspect = self.aspect();
        let first = self.cells.is_empty();
        if self.synced_cols != Some(cols) {
            self.sync_cells(cols, first);
            self.synced_cols = Some(cols);
        }

        // 网格尺寸弹簧:既有槽位共用同一卡宽/卡高 → 一起回缩/放大;窗口连续拉伸时追当前目标。
        let target_w = self.card_width(cw, cols);
        let target_h = target_w * aspect;
        if first {
            self.grid_w = Spring::new(target_w);
            self.grid_h = Spring::new(target_h);
        } else {
            self.grid_w.retarget(target_w);
            self.grid_h.retarget(target_h);
        }
        let mut moving = self.grid_w.step(dt, k, c, 0.05, 0.5);
        moving |= self.grid_h.step(dt, k, c, 0.05, 0.5);
        let card_w = self.grid_w.p.max(1.);
        let card_h = self.grid_h.p.max(1.);

        let rows = CARD_COUNT.div_ceil(cols);
        let content_h =
            GRID_PAD_Y * 2. + rows as f32 * card_h + rows.saturating_sub(1) as f32 * gap;
        let max_scroll = (content_h - ch).max(0.);
        self.scroll = (self.scroll - scroll_delta).clamp(0., max_scroll);

        // 槽位滑动 + 类型交叉淡化推进。
        for cell in &mut self.cells {
            moving |= cell.slide.step(dt, k, c, 0.002, 0.02);
            if let Some((_, t)) = &mut cell.fade_from {
                *t = (*t + dt / TYPE_FADE_SECONDS).min(1.);
                if *t >= 1. {
                    cell.fade_from = None;
                } else {
                    moving = true;
                }
            }
        }
        self.cells
            .retain(|cell| !cell.exiting || cell.slide.p > 0.001);

        // 绘制:先画滑出中的槽位,再画现有/滑入槽位(避免退出卡盖住新卡)。
        let theme = p.theme();
        let palette = Palette {
            surface: theme.surface,
            border: theme.border,
            ink: theme.foreground,
            muted: theme.muted_foreground,
            accent: theme.accent,
        };
        for pass in [true, false] {
            for cell in self.cells.iter().filter(|cell| cell.exiting == pass) {
                let s = cell.slide.p.clamp(0., 1.);
                // 侧滑:新增从右侧一格处进入,移出向右侧一格滑出;同时轻微淡入/淡出。
                let slide_dx = (1. - s) * (card_w + gap);
                let rect = Rect::new(
                    ROW_PAD + cell.col as f32 * (card_w + gap) + slide_dx,
                    GRID_PAD_Y + cell.row as f32 * (card_h + gap) - self.scroll,
                    card_w,
                    card_h,
                );
                if let Some((old, t)) = cell.fade_from {
                    paint_card(p, rect, old, palette, self.second_caller, s * (1. - t));
                    paint_card(p, rect, cell.card, palette, self.second_caller, s * t);
                } else {
                    paint_card(p, rect, cell.card, palette, self.second_caller, s);
                }
            }
        }
        moving
    }
}

impl cpui::App for Lab {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let width = ui.window_size().0;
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
                    ui.row().w_fill().items_center().gap(10.).children(|ui| {
                        ui.checkbox(&mut self.second_caller, "第二调用者（仓库卡）");
                        ui.checkbox(&mut self.slow, "慢放 ×0.25");
                        let source = if self.second_caller {
                            "仓库卡(方/距24)"
                        } else {
                            "浏览卡(1.2/距16)"
                        };
                        ui.text(format!(
                            "宽 {width:.0} · {cols} 列 · 卡宽 {card_w:.0} · {source}"
                        ))
                        .muted();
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
                        ui.text("拉窗口试重排 · 滚轮滚动").muted();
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
        // 拉宽跨阈值:2 → 3 列;短暂推进后应出现滑入/滑出与文件夹→文档交叉淡化。
        harness.resize(700, 930);
        harness.advance(Duration::from_millis(70));
        assert_eq!(harness.app.cols, Some(3), "700 宽应落 3 列(3×3)");
        assert!(
            harness
                .app
                .cells
                .iter()
                .any(|cell| cell.fade_from.is_some()),
            "槽位 (1,0) 应从文件夹卡交叉淡化到文档卡"
        );
        assert!(
            harness.app.cells.iter().any(|cell| cell.exiting),
            "旧槽位应处于滑出中"
        );
        assert!(
            harness
                .app
                .cells
                .iter()
                .any(|cell| cell.col == 2 && cell.slide.p < 1.),
            "新列槽位应从右侧滑入"
        );
        harness.advance(Duration::from_secs(2));
        assert_eq!(harness.app.cells.len(), 9, "3×3 槽位数");
        assert!(
            harness
                .app
                .cells
                .iter()
                .all(|cell| !cell.exiting && cell.fade_from.is_none()),
            "过渡结束后旧槽位与交叉淡化应清完"
        );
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
