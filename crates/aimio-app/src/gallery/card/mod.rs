//! 宫格卡片绘制(canvas 全自绘:文件夹造型 / 文档纸 + 排版缩略)。
//!
//! 布局只负责给尺寸(见 `gallery::render` 的网格几何),这里按实际宽高等比画;
//! 形状与姿态数值的唯一规格 = [gallery-cards.md](docs/design/ui/gallery-cards.md)
//! (2026-12-13 定稿;主参考 plinth,差异裁决见其 §11)。
//!
//! 绘制结构:命中层 = 卡界本身的空 canvas;绘制层 = 四周扩 [`OVERHANG`] 的被动 canvas
//! (`pointer_events_none`),让口袋外扩 / 纸张旋转角 / 阴影 / 上浮溢出卡界而不被裁。
//! 动效:姿态由 [`crate::ui::motion::Spring`] 物理积分驱动(每卡独立弹簧组,§5.1);
//! 悬停按钮是元素树(§6),点击动作交回外层 `gallery::render` 处理。

use std::time::Duration;

use cpui::{Color, Painter, Rect, Sizing, Ui};

use super::Card;
mod folder;
mod paper;
mod thumb;

use folder::{FolderPose, paint_folder};
use thumb::paint_document;

/// 绘制区四周比卡界多出的余量:口袋外扩、纸张旋转角、阴影与整卡上浮的溢出空间(§2)。
const OVERHANG: f32 = 6.;
/// 悬停整卡上浮满值(§2.3 的 plinth pose.lift;-5px,由 flap 进度乘出)。
const HOVER_RISE: f32 = 5.;
/// 文档卡悬停上浮满值(§4;比文件夹轻,弹簧也更阻尼)。
const DOCUMENT_RISE: f32 = 4.;
/// 按下回弹的下压幅度(dip 满值 1 时;plinth lift 的 +3×dip 项)。
const DIP_PRESS: f32 = 3.;
/// 文档卡圆角(§4;Q-088 接 accent 悬停边框时一并启用)。
const CARD_RADIUS: f32 = 16.;
/// 悬停按钮(§6):20×20 圆 10;文档卡右上、文件夹卡右下,圆心对齐 16 圆角(距边 6);间距 8。
const BUTTON: f32 = 20.;
const BUTTON_INSET: f32 = CARD_RADIUS - BUTTON / 2.;
const BUTTON_GAP: f32 = 8.;

// ===== 卡片渲染 =====

/// 卡片的命中与按钮响应;动作(打开 / 菜单 / 新建)由外层 `gallery::render` 处理。
pub(super) struct CardHit {
    /// 卡本体:点击打开、右键菜单;悬停与按下在其上。
    pub(crate) hit: cpui::Response,
    /// 按下中(转场快照的意图登记口;§7.1)。
    pub(crate) pressed: bool,
    /// 「+」新建按钮(reveal ≥ 0.2 才可命中;§6)。
    pub(crate) new_doc: Option<cpui::Response>,
    /// 「⋯」按钮:点击程序化打开上下文菜单(同右键;§6)。
    pub(crate) more: Option<cpui::Response>,
}

/// 一张卡的弹簧组(§5.1;存 `ui.local`,每帧 advance)。
#[derive(Clone)]
struct CardSpring {
    flap: crate::ui::motion::Spring,
    /// 文件夹卡的三张纸(层 0 = 前);文档卡 None。
    papers: Option<[crate::ui::motion::Spring; 3]>,
    /// 文件夹卡的按压回弹;文档卡 None。
    dip: Option<crate::ui::motion::Spring>,
    /// 按下边沿检测(上一帧是否按下)。
    pressed_prev: bool,
    /// 上一帧时钟([`Ui::elapsed`];首帧兜底 1/120)。
    last: Option<Duration>,
}

impl CardSpring {
    fn new(dir: bool, hovered: bool) -> Self {
        let to = if hovered { 1. } else { 0. };
        // 文档卡用高阻尼常数(过冲 ≈4.6%),上浮与阴影回落不夸张(§5.1)。
        let flap = if dir {
            crate::ui::motion::GALLERY_FLAP
        } else {
            crate::ui::motion::GALLERY_DOCUMENT_FLAP
        };
        Self {
            flap: crate::ui::motion::Spring::settled(to, flap),
            papers: dir.then(|| {
                crate::ui::motion::GALLERY_PAPERS
                    .map(|constants| crate::ui::motion::Spring::settled(to, constants))
            }),
            dip: dir
                .then(|| crate::ui::motion::Spring::settled(0., crate::ui::motion::GALLERY_DIP)),
            pressed_prev: false,
            last: None,
        }
    }
}

/// 一张卡:命中区 = 卡界;绘制层扩出 [`OVERHANG`] 且被动(指针穿透);悬停按钮浮在卡内。
///
/// 悬停判定 = **几何包含**(指针是否在卡矩形内),不取框架的 `Response::hovered()`:
/// 指针落在卡内悬停按钮上时,框架 hot 归按钮,若按 hot 判定,卡会立刻收回 → 按钮随
/// reveal 消失 → 指针落回卡 → 再打开,无限振荡(实机纸张弹跳 bug)。plinth 的
/// library.rs 也是几何口径(自管命中表,按钮矩形与卡矩形不互斥)。
/// 弹簧 advance 放在命中层之后、绘制层之前:目标用**本帧**几何悬停,无滞后一帧,
/// 变化帧即动即 repaint,不依赖下一帧是否存在。
pub(super) fn card_view(ui: &mut Ui<'_>, card: &Card, width: f32, height: f32) -> CardHit {
    let theme = ui.theme();
    let mut pose = FolderPose {
        flap: 0.,
        papers: [0.; 3],
        dip: 0.,
    };

    let ((hit, buttons, moving), _) = ui.column().w(width).h(height).children_with_response(|ui| {
        // 1) 命中层(可访问名也在它上)。绘制层随后声明,画在其上但不抢命中(passive)。
        let hit = ui
            .canvas(Sizing::FILL, Sizing::FILL)
            .aria_role(cpui::accesskit::Role::Button)
            .aria_label(card.name.clone())
            .paint(|_| {});

        // 2) 几何悬停(本帧;rect 是上一帧布局值,布局静态时逐帧相同)。
        let hovered = ui.pointer().is_some_and(|(x, y)| hit.rect().contains(x, y));

        // 3) 弹簧组(§5.1):目标 = 本帧几何悬停,同帧 advance;按下边沿给 dip 冲量(§5.2)。
        let now = ui.elapsed();
        let (moving, pose_now) = ui.local_mut(
            ("gallery-spring", &card.path),
            || {
                super::debug_log(&format!("{}: spring REINIT (hovered={hovered})", card.name));
                CardSpring::new(card.dir, hovered)
            },
            |state| {
                let dt = state
                    .last
                    .map(|last| now.saturating_sub(last).as_secs_f32().clamp(0.001, 0.032))
                    .unwrap_or(1. / 120.);
                state.last = Some(now);
                let target = if hovered { 1. } else { 0. };
                if state.flap.to != target {
                    super::debug_log(&format!("{}: hover target -> {target}", card.name));
                }
                state.flap.retarget(target);
                let mut moving = state.flap.step(dt);
                if let Some(papers) = &mut state.papers {
                    for paper in papers {
                        paper.retarget(target);
                        moving |= paper.step(dt);
                    }
                }
                if let Some(dip) = &mut state.dip {
                    moving |= dip.step(dt);
                }
                let pressed = hit.pressed();
                if card.dir
                    && pressed
                    && !state.pressed_prev
                    && let Some(dip) = &mut state.dip
                {
                    dip.impulse(crate::ui::motion::GALLERY_DIP_IMPULSE);
                    moving = true;
                }
                state.pressed_prev = pressed;
                // 姿态直接取原始弹簧值,不 clamp:欠阻尼弹簧的过冲(尤其回落时
                // 越过目标的反向过冲)就是「纸张弹跳」的来源,plinth 的 paper() /
                // lift / lean 同样不 clamp;只有 alpha 类消费处在各自绘制处 clamp。
                let pose = FolderPose {
                    flap: state.flap.p,
                    papers: {
                        let mut values = [0.; 3];
                        if let Some(papers) = &state.papers {
                            for (index, paper) in papers.iter().enumerate() {
                                values[index] = paper.p;
                            }
                        }
                        values
                    },
                    dip: state.dip.as_ref().map(|s| s.p).unwrap_or(0.),
                };
                (moving, pose)
            },
        );
        // pose 供绘制闭包借用(渲染期执行,此时已是本帧值)。
        pose = pose_now;

        // 4) 绘制层:四周扩 OVERHANG 的被动 canvas,不被裁、不抢命中。
        ui.column()
            .absolute()
            .left(-OVERHANG)
            .top(-OVERHANG)
            .w(width + OVERHANG * 2.)
            .h(height + OVERHANG * 2.)
            .children(|ui| {
                ui.canvas(Sizing::FILL, Sizing::FILL)
                    .pointer_events_none()
                    .paint(|p| {
                        if card.dir {
                            paint_folder(p, card, &pose);
                        } else {
                            paint_document(p, card, pose.flap);
                        }
                    });
            });

        // 5) 悬停按钮(§6):20×20;文档卡 ⋯ 在右上,文件夹卡 + / ⋯ 在右下,
        //    圆心对齐圆角。透明度 = reveal(过冲值不进透明度),渲染阈值 0.01、
        //    命中阈值 0.2。
        let buttons = if pose.flap > 0.01 {
            let reveal = pose.flap.clamp(0., 1.);
            let scale = 0.7 + 0.3 * reveal;
            let icon = 11. * scale;
            // 纸张/整卡随悬停上浮,按钮跟着移动,圆心始终与圆角圆心对齐(§6)。
            let lift = if card.dir { HOVER_RISE } else { DOCUMENT_RISE } * pose.flap;
            // 文件夹卡在下端:bottom 边距随上浮增加;文档卡在上端:top 边距随上浮减少。
            let edge = if card.dir {
                BUTTON_INSET + lift
            } else {
                BUTTON_INSET - lift
            };
            let from_top = !card.dir;
            let more = hover_button(
                ui,
                ("gallery-btn-more", &card.path),
                (BUTTON_INSET, edge),
                from_top,
                reveal,
                |ui| {
                    // 官方 More 在 11px 图标下点半径不足 1px;按图标尺寸自绘三个实心点。
                    let ink = theme.foreground;
                    ui.canvas(icon, icon).paint(move |p| {
                        let (w, h) = p.size();
                        let (cx, cy) = (w / 2., h / 2.);
                        let gap = (icon * 0.30).max(2.2);
                        let radius = (icon * 0.11).max(1.15);
                        for dx in [-gap, 0., gap] {
                            p.rounded(
                                Rect::new(cx + dx - radius, cy - radius, radius * 2., radius * 2.),
                                radius,
                                ink,
                            );
                        }
                    });
                },
            );
            let new_doc = card.dir.then(|| {
                hover_button(
                    ui,
                    ("gallery-btn-new", &card.path),
                    (BUTTON_INSET + BUTTON + BUTTON_GAP, edge),
                    from_top,
                    reveal,
                    |ui| {
                        ui.icon(cpui::IconName::Plus)
                            .size(icon)
                            .text_color(theme.foreground);
                    },
                )
            });
            let armed = reveal >= 0.2;
            (new_doc.filter(|_| armed), armed.then_some(more))
        } else {
            (None, None)
        };
        (hit, buttons, moving)
    });
    let (new_doc, more) = buttons;
    if moving {
        ui.request_repaint();
    }
    CardHit {
        hit,
        pressed: hit.pressed(),
        new_doc,
        more,
    }
}

/// 一颗悬停按钮:圆形 + 阴影 + 图标;透明度 = reveal,底色悬停时叠一层 hover 色。
///
/// `at` = (距卡右, 距卡顶或底) 的边距;`from_top` 选择右上还是右下,圆心与圆角圆心对齐(§6)。
fn hover_button(
    ui: &mut Ui<'_>,
    key: (&'static str, &std::path::PathBuf),
    at: (f32, f32),
    from_top: bool,
    reveal: f32,
    icon: impl FnOnce(&mut Ui<'_>),
) -> cpui::Response {
    let theme = ui.theme();
    let hovered = ui.local_mut(key, || false, |state| *state);
    let row = ui.row().absolute().right(at.0);
    let row = if from_top {
        row.top(at.1)
    } else {
        row.bottom(at.1)
    };
    let (_, response) = row
        .w(BUTTON)
        .h(BUTTON)
        .rounded(BUTTON / 2.)
        .bg(if hovered {
            theme.secondary
        } else {
            theme.surface
        })
        .shadow(3., 1., Color::hex(0).alpha(0.22))
        .opacity(reveal)
        .items_center()
        .justify_center()
        .children_with_response(|ui| {
            icon(ui);
        });
    ui.local_mut(key, || false, |state| *state = response.hovered());
    if response.hovered() {
        ui.set_cursor(cpui::CursorIcon::Pointer);
    }
    response
}

/// 绘制区内的卡片矩形(绘制 canvas 比卡界大 [`OVERHANG`],原点偏移在这里归一)。
fn card_rect(p: &Painter<'_>) -> Rect {
    let (w, h) = p.size();
    Rect::new(OVERHANG, OVERHANG, w - OVERHANG * 2., h - OVERHANG * 2.)
}

// ===== 形状 / 纸张 / 缩略:三个子模块(folder / paper / thumb),见各自文件头。 =====
