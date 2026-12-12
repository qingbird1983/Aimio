//! 一张宫格卡是一个独立实体：悬停动效只重绘这一张，不拖累整行。
//!
//! 动效照 quiet-md：纸张逐张抬起（后纸慢、前纸快）、整体上浮、玻璃前片前缘向外张开、
//! 名称随之上移；文档卡的边框 / 阴影随悬停进度过渡，右下角浮出 `…` 操作按钮。
//! 过渡是**阻尼弹簧**（刚度 / 阻尼照 quiet-md `folder_card.rs`），逐帧积分，不是一个 notify 硬跳。

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use aimio_i18n::{Locale, Text, fill, tr};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, tooltip::Tooltip, v_flex};
use gpui_kit::gpui::{
    AnyElement, App as GpuiApp, Bounds, BoxShadow, Context as GpuiContext, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ObjectFit,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, WeakEntity, Window, canvas, div, hsla, img, point, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::App;
use crate::gallery_geometry::Grid;
use crate::gallery_paint::{FOLDER_RADIUS, front_paper_top};
use crate::gallery_thumb::{Card, thumb_text_view};
use crate::menu::MenuTarget;
use crate::sidebar::{ink, muted};

/// 缩略图字号系数（正文 15 × 0.28）。
const SCALE: f32 = 0.28;
/// 文档卡圆角：参考是 squircle 32，视觉半径约为卡宽 6%（≈18）。
const CARD_RADIUS: f32 = 18.;
/// `…` 按钮直径与「同心圆」内缩：按钮圆心就是卡片圆角弧的圆心，
/// 所以按钮距相邻两边的距离 = 圆角半径 − 按钮半径（不靠目测）。
const MORE_BUTTON: f32 = 24.;
const DOC_MORE_INSET: f32 = CARD_RADIUS - MORE_BUTTON / 2.;
const FOLDER_MORE_INSET: f32 = FOLDER_RADIUS - MORE_BUTTON / 2.;
/// 每帧推进的间隔。
const FRAME: Duration = Duration::from_millis(16);
/// 纸张弹簧（后 → 前）：刚度 / 阻尼照 quiet-md `folder_card.rs`；欠阻尼带一点回弹。
const PAPER_SPRING: [(f32, f32); 3] = [(170., 15.5), (230., 18.), (320., 21.)];
/// 玻璃前片的弹簧（quiet-md 的 open）。
const FRONT_SPRING: (f32, f32) = (260., 21.);
/// `…` 按钮淡入（quiet-md 的 QUICK）。
const BUTTON_SPRING: (f32, f32) = (520., 46.);

/// 一维阻尼弹簧：`k` 刚度、`c` 阻尼；每帧切 4 个子步积分。
#[derive(Clone, Copy)]
struct Spring {
    p: f32,
    v: f32,
    to: f32,
    k: f32,
    c: f32,
}

impl Spring {
    const fn new((k, c): (f32, f32)) -> Self {
        Self {
            p: 0.,
            v: 0.,
            to: 0.,
            k,
            c,
        }
    }

    fn step(&mut self, dt: f32) -> bool {
        if self.p == self.to && self.v == 0. {
            return false;
        }
        for _ in 0..4 {
            self.v += (self.k * (self.to - self.p) - self.c * self.v) * dt / 4.;
            self.p += self.v * dt / 4.;
        }
        if (self.p - self.to).abs() < 0.002 && self.v.abs() < 0.02 {
            self.p = self.to;
            self.v = 0.;
            false
        } else {
            true
        }
    }
}

/// 一张卡的可变状态；`Card` 是它展示的数据。
pub(crate) struct GalleryCard {
    pub(crate) model: Card,
    grid: Grid,
    locale: Locale,
    app: WeakEntity<App>,
    hovered: bool,
    /// 三张纸的弹簧（后 → 前）。
    papers: [Spring; 3],
    /// 玻璃前片的张开弹簧（同时驱动整体上浮与标签）。
    front: Spring,
    /// 操作按钮的淡入弹簧。
    button: Spring,
    last: Instant,
    animating: bool,
    /// 卡片在本帧的窗口 bounds：行尾「…」区域的点击判定用。
    bounds: Rc<Cell<Option<Bounds<gpui_kit::gpui::Pixels>>>>,
}

impl GalleryCard {
    pub(crate) fn new(model: Card, grid: Grid, locale: Locale, app: WeakEntity<App>) -> Self {
        Self {
            model,
            grid,
            locale,
            app,
            hovered: false,
            papers: [
                Spring::new(PAPER_SPRING[0]),
                Spring::new(PAPER_SPRING[1]),
                Spring::new(PAPER_SPRING[2]),
            ],
            front: Spring::new(FRONT_SPRING),
            button: Spring::new(BUTTON_SPRING),
            last: Instant::now(),
            animating: false,
            bounds: Rc::new(Cell::new(None)),
        }
    }

    fn set_hover(&mut self, on: bool, cx: &mut GpuiContext<Self>) {
        if self.hovered == on {
            return;
        }
        self.hovered = on;
        self.last = Instant::now();
        if !self.animating {
            self.animating = true;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(FRAME).await;
                    let moving = this
                        .update(cx, |this, cx| {
                            let now = Instant::now();
                            let dt = now
                                .duration_since(this.last)
                                .as_secs_f32()
                                .clamp(0.001, 0.032);
                            this.last = now;
                            let moving = this.step(dt);
                            if moving {
                                cx.notify();
                            }
                            moving
                        })
                        .unwrap_or(false);
                    if !moving {
                        break;
                    }
                }
            })
            .detach();
        }
        cx.notify();
    }

    /// 一帧：每个弹簧独立积分，全部收敛后返回 `false` 停止循环。
    fn step(&mut self, dt: f32) -> bool {
        let target = if self.hovered { 1. } else { 0. };
        let mut moving = false;
        for spring in &mut self.papers {
            spring.to = target;
            moving |= spring.step(dt);
        }
        self.front.to = target;
        moving |= self.front.step(dt);
        self.button.to = target;
        moving |= self.button.step(dt);
        if !moving {
            self.animating = false;
        }
        moving
    }

    fn folder(&self, cx: &mut GpuiContext<Self>) -> AnyElement {
        let theme = cx.theme();
        let (w, h) = (self.grid.col_w, self.grid.card_h);
        let dark = theme.background.l < 0.5;
        // 亮色背板取 border（#E4E4E7），暗色取 muted：与参考的深浅两级对应。
        let plate = if dark { theme.muted } else { theme.border };
        let paper = theme.background;
        let edge = theme.border;
        let shadow = hsla(0., 0., 0., if dark { 0.28 } else { 0.05 });
        // 玻璃基色照 quiet-md 的 `raised(bg_body)`：亮色为底色白，暗色固定 #2C2C2E。
        let glass_face = if dark {
            hsla(240., 0.04, 0.18, 1.)
        } else {
            theme.background
        };
        let colors = [
            plate,
            paper,
            edge,
            shadow,
            glass_face,
            glass_face,
            hsla(0., 0., 1., if dark { 0.12 } else { 0.85 }),
        ];
        let papers = self.model.papers;
        let paper_t = [self.papers[0].p, self.papers[1].p, self.papers[2].p];
        let front_t = self.front.p;
        let button_t = self.button.p.clamp(0., 1.);
        let count = fill(
            tr(self.locale, Text::GalleryItemCount),
            &[(
                "count",
                &self.model.folder_items.unwrap_or_default().to_string(),
            )],
        );
        let lift = 5. * front_t;

        let mut el = div()
            .w(px(w))
            .h(px(h))
            .flex_none()
            .relative()
            .cursor_pointer()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        crate::gallery_paint::paint_folder(
                            bounds.origin,
                            w,
                            h,
                            papers,
                            paper_t,
                            front_t,
                            colors,
                            window,
                        );
                    },
                )
                .absolute()
                .size_full(),
            );
        // 前纸内容：真实缩略；夹在两层 canvas 之间，让玻璃前片盖住下半。
        if let (Some(title), Some(state)) = (&self.model.front_title, &self.model.front_state) {
            el = el.child(
                div()
                    .absolute()
                    .left(px(w * 0.1 + 12.))
                    .top(px(front_paper_top(paper_t[2]) * h + 10.))
                    .w(px(w * 0.8 - 24.))
                    .overflow_hidden()
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink(cx))
                            .truncate()
                            .child(SharedString::from(title.clone())),
                    )
                    .child(
                        div()
                            .mt(px(8.))
                            .max_h(px(h * 0.64 - 30.))
                            .overflow_hidden()
                            .text_size(px(15. * SCALE))
                            // 前纸缩略的是文件夹里的子文档，图片相对路径以文件夹为基准。
                            .child(thumb_text_view(state, &self.model.path, dark, SCALE, 20)),
                    ),
            );
        }
        el.child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    crate::gallery_paint::paint_glass(bounds.origin, w, h, front_t, colors, window);
                },
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .left(px(16.))
                .right(px(if button_t > 0.01 {
                    FOLDER_MORE_INSET + 2. * MORE_BUTTON + 12.
                } else {
                    14.
                }))
                .bottom(px(14. + lift))
                .child(
                    div()
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink(cx))
                        .truncate()
                        .child(SharedString::from(self.model.name.clone())),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(muted(cx))
                        .child(count),
                ),
        )
        .child(self.more_button(
            true,
            FOLDER_MORE_INSET + MORE_BUTTON + 4.,
            FOLDER_MORE_INSET,
            cx,
        ))
        .child(self.plus_button(true, FOLDER_MORE_INSET, cx))
        .into_any_element()
    }

    fn document(&self, cx: &mut GpuiContext<Self>) -> AnyElement {
        let theme = cx.theme();
        let dark = theme.background.l < 0.5;
        let hover = self.button.p.clamp(0., 1.);
        let border = theme.border;
        let hover_border = theme.foreground.alpha(0.22);
        let border_color = border.blend(hover_border.opacity(hover));
        let shadow = |base: f32, hot: f32| base + (hot - base) * hover;
        let mut el = v_flex()
            .w(px(self.grid.col_w))
            .h(px(self.grid.card_h))
            .flex_none()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(border_color)
            .bg(theme.background)
            .overflow_hidden()
            .cursor_pointer()
            .p(px(18.))
            .shadow(vec![BoxShadow {
                color: hsla(
                    0.,
                    0.,
                    0.,
                    shadow(if dark { 0.3 } else { 0.05 }, if dark { 0.42 } else { 0.1 }),
                ),
                offset: point(px(0.), px(shadow(2., 4.))),
                blur_radius: px(shadow(8., 14.)),
                spread_radius: px(0.),
                inset: false,
            }])
            .child(
                // 文件名就是缩略页的首行标题（隐藏扩展名，不缩放）。
                div()
                    .flex_none()
                    .mb(px(8.))
                    .pr(px(MORE_BUTTON + DOC_MORE_INSET))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink(cx))
                    .truncate()
                    .child(SharedString::from(self.model.name.clone())),
            );
        if let Some(snapshot) = &self.model.snapshot {
            // 快照命中（Q-075）：直接贴文档首页栅格图，比例与预览同源（结构正确）。
            // 图片源必须是 ImageSource::from(PathBuf)（文件系统路径）；字符串会被
            // 当作资源 URI 交给资产系统，加载失败显示空白。
            el = el.child(
                div().flex_1().min_h_0().overflow_hidden().child(
                    img(gpui_kit::gpui::ImageSource::from(snapshot.clone()))
                        .max_w_full()
                        .max_h_full()
                        .object_fit(ObjectFit::ScaleDown),
                ),
            );
        } else if let Some(state) = &self.model.state {
            // 兜底：快照未生成时沿用文本微缩（Q-074 链路）。
            el = el.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .text_size(px(15. * SCALE))
                    // 图片相对路径以文档自身目录为基准（Q-074）。
                    .child(thumb_text_view(
                        state,
                        self.model
                            .path
                            .parent()
                            .unwrap_or(self.model.path.as_path()),
                        dark,
                        SCALE,
                        36,
                    )),
            );
        }
        el.child(self.more_button(false, DOC_MORE_INSET, DOC_MORE_INSET, cx))
            .into_any_element()
    }

    /// 右下（文件夹）或右上（文档）的 `…` 操作按钮：随悬停淡入。
    /// `right` / `edge` 是距卡片右缘与上 / 下缘的同心圆内缩（两个方向分开传：
    /// 文件夹卡右下角的「…」为了给「+」让位，右缘要额外内缩，垂直位置不动）。
    ///
    /// 点它打开与右键同一份菜单（Q-051）：菜单从指针处展开，按钮保持高亮。
    fn more_button(
        &self,
        bottom: bool,
        right: f32,
        edge: f32,
        cx: &mut GpuiContext<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let path = self.model.path.clone();
        let key = format!("gallery-more-{}", path.display());
        let open = self
            .app
            .upgrade()
            .map(|app| app.read(cx).menu_open_from(&key))
            .unwrap_or(false);
        let fade = self.button.p.clamp(0., 1.);
        let button = div()
            .id(SharedString::from(key.clone()))
            .absolute()
            .right(px(right))
            .when(bottom, |this| this.bottom(px(edge)))
            .when(!bottom, |this| this.top(px(edge)))
            .w(px(MORE_BUTTON))
            .h(px(MORE_BUTTON))
            .rounded_full()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .flex()
            .items_center()
            .justify_center()
            .opacity(if open { 1. } else { fade })
            .when(open, |this| this.border_color(theme.foreground.alpha(0.22)))
            .when(fade > 0.05 || open, |this| this.cursor_pointer())
            .child(
                gpui_kit::component::Icon::default()
                    .path(IconName::Ellipsis.path())
                    .size(px(14.))
                    .text_color(ink(cx)),
            );
        button.into_any_element()
    }

    /// 文件夹卡右下角的「+」：与「…」同一套显隐，点开只有「新建文档 / 新建文件夹」。
    fn plus_button(&self, bottom: bool, inset: f32, cx: &mut GpuiContext<Self>) -> AnyElement {
        let theme = cx.theme();
        let path = self.model.path.clone();
        let key = format!("gallery-new-{}", path.display());
        let open = self
            .app
            .upgrade()
            .map(|app| app.read(cx).menu_open_from(&key))
            .unwrap_or(false);
        let fade = self.button.p.clamp(0., 1.);
        let hint = tr(self.locale, Text::MenuNew);
        div()
            .id(SharedString::from(key.clone()))
            .absolute()
            .right(px(inset))
            .when(bottom, |this| this.bottom(px(inset)))
            .when(!bottom, |this| this.top(px(inset)))
            .w(px(MORE_BUTTON))
            .h(px(MORE_BUTTON))
            .rounded_full()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .flex()
            .items_center()
            .justify_center()
            .opacity(if open { 1. } else { fade })
            .when(open, |this| this.border_color(theme.foreground.alpha(0.22)))
            .when(fade > 0.05 || open, |this| this.cursor_pointer())
            .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
            .child(
                gpui_kit::component::Icon::default()
                    .path(IconName::Plus.path())
                    .size(px(14.))
                    .text_color(ink(cx)),
            )
            .into_any_element()
    }
}

impl Render for GalleryCard {
    fn render(&mut self, _window: &mut Window, cx: &mut GpuiContext<Self>) -> impl IntoElement {
        let weak = self.app.clone();
        let path = self.model.path.clone();
        let folder = self.model.folder_items.is_some();
        let (w, h) = (self.grid.col_w, self.grid.card_h);
        let bounds = self.bounds.clone();
        let card = if folder {
            self.folder(cx)
        } else {
            self.document(cx)
        };
        let right_app = self.app.clone();
        let right_path = self.model.path.clone();
        let more_app = self.app.clone();
        let more_path = self.model.path.clone();
        let more_bounds = self.bounds.clone();
        let more_key = format!("gallery-more-{}", path.display());
        let new_key = format!("gallery-new-{}", path.display());
        div()
            .id(SharedString::from(format!(
                "gallery-card-{}",
                path.display()
            )))
            .on_hover(cx.listener(move |this, on, _, cx| {
                this.set_hover(*on, cx);
            }))
            // 右键与「…」同一份菜单（Q-051）：不打开文档，也不改选中。
            .on_mouse_down(
                MouseButton::Right,
                move |event: &MouseDownEvent, window, cx: &mut GpuiApp| {
                    cx.stop_propagation();
                    let target = if folder {
                        MenuTarget::Folder(right_path.clone())
                    } else {
                        MenuTarget::Document(right_path.clone())
                    };
                    right_app
                        .update(cx, |app, cx| {
                            app.open_menu_at(target, event.position, None, window, cx)
                        })
                        .ok();
                },
            )
            // 「…」区域（文档卡右上、文件夹卡右下）的点击在卡级判定：
            // 按钮自己的点击会被卡片的打开动作覆盖（与侧栏行同一问题）。
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, window, cx: &mut GpuiApp| {
                    let Some(origin) = more_bounds.get() else {
                        return;
                    };
                    let lx = f32::from(event.position.x - origin.origin.x);
                    let ly = f32::from(event.position.y - origin.origin.y);
                    let bottom_band = ly > h - FOLDER_MORE_INSET - MORE_BUTTON;
                    // 文件夹卡右下角两个按钮：最右「+」，左邻「…」。
                    let plus_hit =
                        folder && bottom_band && lx > w - FOLDER_MORE_INSET - MORE_BUTTON;
                    let dots_hit = if folder {
                        bottom_band
                            && lx > w - FOLDER_MORE_INSET - 2. * MORE_BUTTON - 4.
                            && lx <= w - FOLDER_MORE_INSET - MORE_BUTTON
                    } else {
                        lx > w - DOC_MORE_INSET - MORE_BUTTON && ly < DOC_MORE_INSET + MORE_BUTTON
                    };
                    if !(plus_hit || dots_hit) {
                        return;
                    }
                    cx.stop_propagation();
                    let target = if folder {
                        MenuTarget::Folder(more_path.clone())
                    } else {
                        MenuTarget::Document(more_path.clone())
                    };
                    let key = if plus_hit {
                        new_key.clone()
                    } else {
                        more_key.clone()
                    };
                    more_app
                        .update(cx, |app, cx| {
                            if plus_hit {
                                app.open_new_menu_at(
                                    target,
                                    event.position,
                                    Some(key.into()),
                                    window,
                                    cx,
                                );
                            } else {
                                app.open_menu_at(
                                    target,
                                    event.position,
                                    Some(key.into()),
                                    window,
                                    cx,
                                );
                            }
                        })
                        .ok();
                },
            )
            .on_click(move |_, _, cx| {
                // 点「…」打开菜单的那一次 click 不再打开卡片。
                if weak
                    .upgrade()
                    .is_some_and(|app| app.read(cx).menu_just_opened())
                {
                    return;
                }
                cx.stop_propagation();
                if folder {
                    let path = path.clone();
                    let _ = weak.update(cx, move |app, cx| {
                        app.open_gallery_dir(path, cx);
                    });
                } else {
                    let path = path.clone();
                    let _ = weak.update(cx, move |app, cx| {
                        app.pending_gallery_document = Some(path);
                        cx.notify();
                    });
                }
            })
            // 卡片本帧 bounds：卡级「…」区域判定用（滚动后位置每帧变化）。
            .child(
                canvas(
                    move |recorded, _, _| bounds.set(Some(recorded)),
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(card)
    }
}
