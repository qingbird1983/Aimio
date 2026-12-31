//! 宫格卡片绘制(canvas 全自绘:文件夹造型 / 文档纸 + 排版缩略)。
//!
//! 布局只负责给尺寸(见 `gallery::render` 的网格几何),这里按实际宽高等比画;
//! 形状与姿态数值的唯一规格 = [gallery-cards.md](docs/design/ui/gallery-cards.md)
//! (2026-12-13 定稿;主参考 plinth,差异裁决见其 §11)。
//!
//! 绘制结构:命中层 = 卡界本身的空 canvas;绘制层 = 四周扩 [`OVERHANG`] 的被动 canvas
//! (`pointer_events_none`),让口袋外扩 / 纸张旋转角 / 阴影 / 上浮溢出卡界而不被裁。
//! 动效:姿态由 [`super::motion::CardSpring`] 物理积分驱动(每卡独立弹簧组,§5.1);
//! 悬停按钮是元素树(§6),点击动作交回外层 `gallery::render` 处理。

use cpui::{Color, Painter, Rect, Sizing, Ui};

use self::paper::{PAPER_H, PAPER_POSE, PAPER_W, PAPER_X};
use super::Card;
use super::motion::{CardSpring, GALLERY_DIP_IMPULSE};
use super::thumb as gallery_thumb;
mod folder;
mod paper;
mod thumb;

use folder::{FolderPose, paint_folder_base, paint_folder_front};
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

/// 悬停按钮动作集合(§6;W2 参数化):场景决定卡片上出现哪些按钮;两个字段都 false
/// = 空集,不画任何悬停按钮(第二场景可自备按钮集合)。
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct CardButtons {
    /// 「+」新建(文件夹卡右下左侧;文档卡默认没有)。
    pub(crate) new: bool,
    /// 「⋯」更多菜单(文档卡右上 / 文件夹卡右下)。
    pub(crate) more: bool,
}

impl CardButtons {
    /// 浏览宫格默认:文件夹 = 新建 + 更多,文档 = 仅更多。
    pub(super) fn for_card(dir: bool) -> Self {
        Self {
            new: dir,
            more: true,
        }
    }
}

/// 卡片的命中与按钮响应;动作(打开 / 菜单 / 新建)由外层 `gallery::render` 处理。
pub(super) struct CardHit {
    /// 卡本体:点击打开、右键菜单;悬停与按下在其上。
    pub(crate) hit: cpui::Response,
    /// 卡片点击（命中层画布或缩略内图片装饰的穿透点击都算）。
    pub(crate) clicked: bool,
    /// 按下中(转场快照的意图登记口;§7.1)。
    pub(crate) pressed: bool,
    /// 「+」新建按钮(reveal ≥ 0.2 才可命中;§6)。
    pub(crate) new_doc: Option<cpui::Response>,
    /// 「⋯」按钮:点击程序化打开上下文菜单(同右键;§6)。
    pub(crate) more: Option<cpui::Response>,
}

/// 一张卡的姿态(绘制层消费;从弹簧组提取,过冲原样保留)。
fn card_pose(state: &CardSpring) -> FolderPose {
    FolderPose {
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
        dip: state.dip.as_ref().map(|spring| spring.p).unwrap_or(0.),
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
#[allow(clippy::too_many_arguments)]
pub(super) fn card_view(
    ui: &mut Ui<'_>,
    card: &Card,
    width: f32,
    height: f32,
    reduced: bool,
    buttons: CardButtons,
    thumbs: Option<&mut gallery_thumb::ThumbLayer<'_>>,
    menus: &mut crate::ui::menu_system::MenuSystem,
) -> CardHit {
    let theme = ui.theme();
    let mut pose = FolderPose {
        flap: 0.,
        papers: [0.; 3],
        dip: 0.,
    };

    let ((hit, hover, moving), r) = ui.column().w(width).h(height).children_with_response(|ui| {
        // 几何取上一帧命中层矩形（Q-244：命中层压到缩略层之上，稳定整卡命中目标）。
        let last_rect = ui.local(("gallery-card-rect", &card.path), || None::<Rect>);
        let last_pressed = ui.local(("gallery-card-pressed", &card.path), || false);

        // 2) 几何悬停(本帧)。
        let hovered = ui
            .pointer()
            .is_some_and(|(x, y)| last_rect.is_some_and(|rect| rect.contains(x, y)));

        // 3) 弹簧组(§5.1):目标 = 本帧几何悬停,同帧 advance;按下边沿给 dip 冲量(§5.2)。
        let now = ui.elapsed();
        let (moving, pose_now) = ui.local_mut(
            ("gallery-spring", &card.path),
            || {
                super::debug_log(|| format!("{}: spring REINIT (hovered={hovered})", card.name));
                CardSpring::new(card.dir, hovered)
            },
            |state| {
                let pressed = last_pressed;
                // reduce_motion:弹簧直接到目标姿态,不积分也不播按下回弹。
                if reduced {
                    state.last = Some(now);
                    state.snap(hovered, pressed);
                    return (false, card_pose(state));
                }
                let dt = state
                    .last
                    .map(|last| now.saturating_sub(last).as_secs_f32().clamp(0.001, 0.032))
                    .unwrap_or(1. / 120.);
                state.last = Some(now);
                let target = if hovered { 1. } else { 0. };
                if state.flap.to != target {
                    super::debug_log(|| format!("{}: hover target -> {target}", card.name));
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
                if card.dir
                    && pressed
                    && !state.pressed_prev
                    && let Some(dip) = &mut state.dip
                {
                    dip.impulse(GALLERY_DIP_IMPULSE);
                    moving = true;
                }
                state.pressed_prev = pressed;
                // 姿态直接取原始弹簧值,不 clamp:欠阻尼弹簧的过冲(尤其回落时
                // 越过目标的反向过冲)就是「纸张弹跳」的来源,plinth 的 paper() /
                // lift / lean 同样不 clamp;只有 alpha 类消费处在各自绘制处 clamp。
                (moving, card_pose(state))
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
                            paint_folder_base(p, card, &pose);
                        } else {
                            paint_document(p, card, pose.flap);
                        }
                    });
            });

        // 4b) 统一缩略位图/骨架（Q-244 缩略图部门）：卡纸缩略区叠只读位图，
        //     纸仍由 canvas 自绘。
        if let Some(layer) = thumbs {
            let now = layer.now;
            let animate = layer.animate;
            let defer = layer.defer;
            let params = layer.params;
            if card.dir {
                let state = &mut *layer.state;
                if let Some(front) = card.front.as_ref()
                    && let Some(area) = folder_thumb_area(width, height, &pose)
                    && !state.render_doc(
                        ui,
                        &front.path,
                        gallery_thumb::scale::ThumbVariant::FolderFront,
                        area,
                        params,
                        now,
                        animate,
                        defer,
                        layer.allow_raster,
                        layer.remote.as_deref_mut(),
                    )
                {
                    gallery_thumb::render_placeholder(ui, area);
                }
            } else {
                let area = document_thumb_area(width, height, pose.flap);
                match aimio_config::ContentFormat::of_path(&card.path) {
                    // 图片卡：后台固定 256 宽解码（GIF 首帧），未就绪画图片类型占位。
                    Some(aimio_config::ContentFormat::Image) => {
                        layer.state.render_image(ui, &card.path, area, defer);
                    }
                    // Markdown：离屏栅格化低清位图（一次性），只贴图。
                    Some(aimio_config::ContentFormat::Md) | None => {
                        let state = &mut *layer.state;
                        if !state.render_doc(
                            ui,
                            &card.path,
                            gallery_thumb::scale::ThumbVariant::Doc,
                            area,
                            params,
                            now,
                            animate,
                            defer,
                            layer.allow_raster,
                            layer.remote.as_deref_mut(),
                        ) {
                            gallery_thumb::render_placeholder(ui, area);
                        }
                    }
                    // 文本 / 代码：类型占位卡（file_kind 图标 + 卡片标题）。
                    Some(_) => {
                        gallery_thumb::render_placeholder_kind(
                            ui,
                            area,
                            aimio_workspace::file_kind(&card.name),
                        );
                    }
                }
            }
        }

        // 4b2) 文件夹上层（口袋 / 高光 / 名称计数）：压在缩略层之上，半透明口袋透出
        //     下方前纸内容（原版双层 canvas 口径，§2.3 层序）。
        if card.dir {
            ui.column()
                .absolute()
                .left(-OVERHANG)
                .top(-OVERHANG)
                .w(width + OVERHANG * 2.)
                .h(height + OVERHANG * 2.)
                .children(|ui| {
                    ui.canvas(Sizing::FILL, Sizing::FILL)
                        .pointer_events_none()
                        .paint(|p| paint_folder_front(p, card, &pose));
                });
        }

        // 4c) 命中层（可访问名也在它上）：声明在缩略层之上、悬停按钮之下——缩略位图
        //     （`ui.image` 装饰）就绪后若在命中层之上，会把按下/释放目标换成图片装饰，
        //     就绪切换那几帧按下与释放落在不同 id 会丢点击；压在缩略层之上则整卡命中
        //     目标恒为同一画布（悬停按钮声明在其后仍优先命中）。
        let hit = ui
            .canvas(Sizing::FILL, Sizing::FILL)
            .aria_role(cpui::accesskit::Role::Button)
            .aria_label(card.name.clone())
            .paint(|_| {});
        ui.local_mut(
            ("gallery-card-rect", &card.path),
            || None::<Rect>,
            |slot| *slot = Some(hit.rect()),
        );
        ui.local_mut(
            ("gallery-card-pressed", &card.path),
            || false,
            |slot| *slot = hit.pressed(),
        );

        // 5) 悬停按钮(§6):20×20;动作集合由场景给(空集不画);文档卡 ⋯ 在右上,
        //    文件夹卡 + / ⋯ 在右下,圆心对齐圆角。透明度 = reveal(过冲值不进透明度),
        //    渲染阈值 0.01、命中阈值 0.2。
        let hover = if pose.flap > 0.01 && (buttons.new || buttons.more) {
            let reveal = pose.flap.clamp(0., 1.);
            let scale = 0.7 + 0.3 * reveal;
            // 图标 13 小档（小字号 + 2，随 reveal 缩放；Q-235 收敛，禁止 11 私有值）。
            let icon = (theme.font_size_sm + 2.0) * scale;
            // 纸张/整卡随悬停上浮,按钮跟着移动,圆心始终与圆角圆心对齐(§6)。
            let lift = if card.dir { HOVER_RISE } else { DOCUMENT_RISE } * pose.flap;
            // 文件夹卡在下端:bottom 边距随上浮增加;文档卡在上端:top 边距随上浮减少。
            let edge = if card.dir {
                BUTTON_INSET + lift
            } else {
                BUTTON_INSET - lift
            };
            let from_top = !card.dir;
            let more = buttons.more.then(|| {
                hover_button(ui, (BUTTON_INSET, edge), from_top, reveal, |ui, pointer| {
                    // 三点走自绘白名单唯一公式（icon-system §3.2）；内层画布必须被动，
                    // 否则点击中心被它吃掉，只有容器边缘能触发按钮。
                    ui.canvas(icon, icon).pointer_events_none().paint(move |p| {
                        let ink = crate::ui::button_glyphs::hover_button_ink(p, pointer, BUTTON);
                        crate::ui::button_glyphs::paint_more(p, icon, icon, icon, ink);
                    });
                })
            });
            let new_doc = buttons.new.then(|| {
                hover_button(
                    ui,
                    (BUTTON_INSET + BUTTON + BUTTON_GAP, edge),
                    from_top,
                    reveal,
                    |ui, pointer| {
                        ui.canvas(icon, icon).pointer_events_none().paint(move |p| {
                            let ink =
                                crate::ui::button_glyphs::hover_button_ink(p, pointer, BUTTON);
                            crate::ui::icons::paint(
                                p,
                                cpui::IconName::Plus,
                                Rect::new(0., 0., icon, icon),
                                ink,
                                1.,
                            );
                        });
                    },
                )
            });
            let armed = reveal >= 0.2;
            (new_doc.filter(|_| armed), more.filter(|_| armed))
        } else {
            (None, None)
        };
        (hit, hover, moving)
    });
    let (new_doc, more) = hover;
    if moving {
        ui.request_repaint();
    }
    // 命中层画布 id 保持稳定（转场/菜单挂其上）；右键命中它或外层容器都手动以画布
    // 为目标开菜单。
    if hit.secondary_clicked() || r.secondary_clicked() {
        let at = ui.pointer().unwrap_or_else(|| {
            let rect = hit.rect();
            (rect.x + rect.w / 2., rect.y + rect.h / 2.)
        });
        menus.open_at(&hit, at);
    }
    CardHit {
        clicked: hit.clicked() || r.clicked(),
        pressed: hit.pressed() || r.pressed(),
        hit,
        new_doc,
        more,
    }
}

/// 一颗悬停按钮:圆形 + 阴影 + 图标;透明度 = reveal,底色悬停时叠一层 hover 色。
///
/// `at` = (距卡右, 距卡顶或底) 的边距;`from_top` 选择右上还是右下,圆心与圆角圆心对齐(§6)。
/// 图标闭包拿到全局指针坐标:画布被动、悬停墨色由指针几何判定(`buttons::hover_button_ink`)。
fn hover_button(
    ui: &mut Ui<'_>,
    at: (f32, f32),
    from_top: bool,
    reveal: f32,
    icon: impl FnOnce(&mut Ui<'_>, Option<(f32, f32)>),
) -> cpui::Response {
    let theme = ui.theme();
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
        .bg(theme.surface)
        .hover(|style| style.bg(theme.secondary))
        .shadow(3., 1., Color::hex(0).alpha(0.22))
        .opacity(reveal)
        .items_center()
        .justify_center()
        .children_with_response(|ui| {
            let pointer = ui.pointer();
            icon(ui, pointer);
        });
    if response.hovered() {
        ui.set_cursor(cpui::CursorIcon::Pointer);
    }
    response
}

/// 文档卡的缩略区（卡界坐标，与 `paint_document` 的缩略区同几何；随悬停上浮）。
fn document_thumb_area(width: f32, height: f32, flap: f32) -> Rect {
    let y = -DOCUMENT_RISE * flap;
    Rect::new(16., y + 42., (width - 32.).max(1.), (height - 56.).max(1.))
}

/// 文件夹卡前纸的缩略区（卡界坐标）：前纸恒不倾斜，取标题下整块正文区；下半由
/// 上层半透明口袋盖住透出内容（§2.3 层序；不再裁到口袋上缘）。
fn folder_thumb_area(width: f32, height: f32, pose: &FolderPose) -> Option<Rect> {
    let rect = Rect::new(
        0.,
        -HOVER_RISE * pose.flap + DIP_PRESS * pose.dip,
        width,
        height,
    );
    let [rest, rise] = PAPER_POSE[0];
    let progress = pose.papers[0];
    let dx = (rest.0 + rise.0 * progress) * rect.w;
    let top = rest.1 + rise.1 * progress;
    let sheet = Rect::new(
        rect.x + PAPER_X * rect.w + dx,
        rect.y + top * rect.h,
        PAPER_W * rect.w,
        PAPER_H * rect.h,
    );
    let body = Rect::new(
        sheet.x + 12.,
        sheet.y + 12. + 16. + 8.,
        (sheet.w - 24.).max(1.),
        (sheet.h - 36.).max(1.),
    );
    (body.w > 8. && body.h > 8.).then_some(body)
}

/// 绘制区内的卡片矩形(绘制 canvas 比卡界大 [`OVERHANG`],原点偏移在这里归一)。
fn card_rect(p: &Painter<'_>) -> Rect {
    let (w, h) = p.size();
    Rect::new(OVERHANG, OVERHANG, w - OVERHANG * 2., h - OVERHANG * 2.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gallery::data::Card;

    /// 前纸缩略区必须伸到口袋上缘以下，半透明口袋才有内容可透出（§2.3 层序回归）。
    #[test]
    fn folder_thumb_area_reaches_under_the_pocket() {
        let pose = FolderPose {
            flap: 0.,
            papers: [0.; 3],
            dip: 0.,
        };
        let area = folder_thumb_area(200., 240., &pose).expect("front paper thumb area");
        assert!(
            area.y + area.h > 0.49 * 240.,
            "thumb bottom {} must pass the pocket top",
            area.y + area.h
        );
    }

    /// 空按钮集合:不声明任何悬停按钮,卡片本体仍可渲染并接收点击(W2 第二场景前置)。
    #[test]
    fn empty_button_set_keeps_the_card_rendered_and_clickable() {
        struct Probe {
            clicked: bool,
        }
        impl Drop for Probe {
            fn drop(&mut self) {
                assert!(self.clicked, "card hit must still receive clicks");
            }
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                let card = Card {
                    path: "repo".into(),
                    dir: true,
                    name: "repo".into(),
                    count_label: "0 项".into(),
                    front: None,
                    layers: 0,
                };
                let mut menus = crate::ui::menu_system::MenuSystem::default();
                let hit = card_view(
                    ui,
                    &card,
                    200.,
                    240.,
                    true,
                    CardButtons::default(),
                    None,
                    &mut menus,
                );
                assert!(hit.new_doc.is_none() && hit.more.is_none());
                if hit.clicked {
                    self.clicked = true;
                }
            }
        }
        let mut harness = cpui_test::Harness::with(
            cpui_test::Setup::new().size(220, 260),
            Probe { clicked: false },
        );
        let rect = harness.get(cpui_test::Role::Button, "repo").rect();
        harness.click_at((rect.x + rect.w / 2., rect.y + rect.h / 2.));
        harness.settle();
    }
}

// ===== 形状 / 纸张 / 缩略:三个子模块(folder / paper / thumb),见各自文件头。 =====
