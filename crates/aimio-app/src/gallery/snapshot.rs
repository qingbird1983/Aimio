//! 页面转场快照来源(转场骨架的场景实现;gallery-cards §7.1 / Q-146)。
//!
//! 转场骨架(`transition.rs`)只做「意图 → 快照 → 双位图合成 → 降级」;本文件向它提供
//! 当前视图键、主区矩形与快照渲染函数。可离屏快照的轻表面:主页、资料库根视图、宫格;
//! 文档正文渲染态重,不克隆进离屏 App(`capture` 返回 None,由骨架走新画面进场/实时淡入)。
//!
//! 快照实现采用「窄状态克隆」:cpui 的 `App: 'static` 约束不允许借用 App 做离屏渲染,
//! 帧首(&mut App 独占)把状态克隆进全局槽,零字段的一次性 App 用与真实页同一条渲染管线
//! 画进 Offscreen(drag_out 的 Chip 是同款机制)。

use std::time::{Duration, Instant};

use cpui::{Bitmap, Context, Offscreen, Ui};

use crate::app::{ActiveSurface, App, MainView};
use crate::gallery::transition::{Dir, Target, ViewKey, ViewSource};

/// 离屏快照可渲染的视图状态(按当前 active_surface 选择)。
#[derive(Clone)]
pub(crate) enum SnapshotView {
    Home(crate::workspace::home::SnapshotState),
    Gallery(Box<crate::gallery::data::SnapshotState>),
}

/// 当前视图键:表面 / 宫格栈顶 / 文档路径;设置页也接入页面转场(Q-189)。
pub(crate) fn view_key(app: &App) -> ViewKey {
    match app.active_surface() {
        ActiveSurface::Home => ViewKey::new("home"),
        ActiveSurface::LibraryRoots => ViewKey::new("library-roots"),
        ActiveSurface::LibraryContent => match app.main_view {
            MainView::Gallery => match app.gallery_stack.last() {
                Some(top) => ViewKey::new(format!("gallery:{}", top.display())),
                None => ViewKey::new("gallery:empty"),
            },
            MainView::Document => match app.document_path.as_deref() {
                Some(path) => ViewKey::new(format!("document:{}", path.display())),
                None => ViewKey::new("document:none"),
            },
            MainView::Settings => ViewKey::new("settings"),
        },
        ActiveSurface::Settings => ViewKey::new("settings"),
    }
}

/// 当前视图能否离屏捕获(文档正文与设置页不捕获)。
pub(crate) fn can_capture(app: &App) -> bool {
    match app.active_surface() {
        ActiveSurface::Home | ActiveSurface::LibraryRoots => true,
        ActiveSurface::LibraryContent => app.main_view == MainView::Gallery,
        ActiveSurface::Settings => false,
    }
}

/// 场景的转场视图来源:视图键 + 主区矩形 + 快照渲染函数。
///
/// 离屏 target 在资料库/宫格浏览期间保持热态（Phase-21）：点击前空闲超过 2s 不再
/// 释放并重建 Offscreen/字体缓存，避免每次进入子目录的第一帧卡顿；离开资料库表面
/// 后仍按 Q-158 的空闲超时回收（文档/设置页不保留像素缓冲）。
pub(crate) fn view_source(app: &App, ui: &mut Ui<'_>) -> ViewSource {
    let browsing = matches!(
        app.active_surface(),
        ActiveSurface::LibraryRoots | ActiveSurface::LibraryContent
    );
    if !browsing {
        release_idle_target();
        schedule_release_if_retained(ui);
    } else {
        touch_retained_target();
    }
    ViewSource {
        key: view_key(app),
        main: main_rect(app, ui),
        capture,
    }
}

/// 刷新已驻留离屏 target 的最后使用时刻（浏览期间不触发空闲回收）。
fn touch_retained_target() {
    SNAPSHOT_TARGET.with(|slot| {
        if let Some((_, _, _, _, last)) = slot.borrow_mut().as_mut() {
            *last = Instant::now();
        }
    });
}

/// 登记一次页面导航的按下意图(侧栏/最近打开/文档面包屑共用)。
///
/// 旧画面可快照 → `Live`(旧画面淡出覆盖实时新页);旧画面不可快照且新画面可快照 →
/// `Snapshot`(新画面单向下场);两者都不可快照(文档→文档)→ `Live`(实时内容淡入)。
pub(crate) fn press_nav(app: &mut App, ui: &Ui<'_>, dir: Dir, new_snapshotable: bool) {
    let target = if can_capture(app) || !new_snapshotable {
        Target::Live
    } else {
        Target::Snapshot
    };
    crate::gallery::transition::press(app, view_key(app), dir, main_center(app, ui), target);
}

/// 设置页进入/返回的页面转场(Q-189):在逻辑 `main_view` 切换前捕获旧画面/武装转场,
/// 切换后 `start`;设置页本身不可快照,走骨架既有 Live/Snapshot 降级路径。
pub(crate) fn toggle_settings_with_transition(app: &mut App, ui: &mut Ui<'_>) {
    if app.main_view == MainView::Settings {
        close_settings_with_transition(app, ui);
    } else {
        open_settings_with_transition(app, ui);
    }
}

/// 进入设置页:旧页可快照走旧画面淡出(Live);文档走实时设置页淡入(Live old=None)。
pub(crate) fn open_settings_with_transition(app: &mut App, ui: &mut Ui<'_>) {
    if app.main_view == MainView::Settings {
        return;
    }
    if app.config.reduce_motion {
        app.open_settings();
        return;
    }
    let view = view_source(app, ui);
    let anchor = main_anchor(view.main);
    let old = capture(app, ui, view.main);
    app.open_settings();
    crate::gallery::transition::arm_now(
        app,
        Dir::Enter,
        Target::Live,
        anchor,
        view.main,
        old,
        view.key,
    );
    crate::gallery::transition::start(app);
}

/// 返回原视图:设置页不可快照;返回页可快照则新画面进场(Snapshot),否则实时内容淡入(Live)。
pub(crate) fn close_settings_with_transition(app: &mut App, ui: &mut Ui<'_>) {
    if app.main_view != MainView::Settings {
        return;
    }
    if app.config.reduce_motion {
        app.close_settings();
        return;
    }
    let view = view_source(app, ui);
    let anchor = main_anchor(view.main);
    app.close_settings();
    let target = if can_capture(app) {
        Target::Snapshot
    } else {
        Target::Live
    };
    crate::gallery::transition::arm_now(app, Dir::Exit, target, anchor, view.main, None, view.key);
    crate::gallery::transition::start(app);
}

fn main_anchor(main: (f32, f32, f32, f32)) -> (f32, f32) {
    (main.0 + main.2 / 2., main.1 + main.3 / 2.)
}

/// 主区矩形中心(侧栏之外、顶栏之下;Switch/Exit 锚点口径)。
fn main_center(app: &App, ui: &Ui<'_>) -> (f32, f32) {
    main_anchor(main_rect(app, ui))
}

/// 主区矩形(逻辑):侧栏之外、顶栏之下。
fn main_rect(app: &App, ui: &Ui<'_>) -> (f32, f32, f32, f32) {
    let (width, height) = ui.window_size();
    let rail = if app.sidebar_visible(width) {
        app.sidebar_width
    } else {
        0.
    };
    (
        rail,
        crate::shell::title_bar::BAR_HEIGHT,
        width - rail,
        height - crate::shell::title_bar::BAR_HEIGHT,
    )
}

/// 按当前表面克隆窄渲染状态(主区尺寸为逻辑像素)。
fn capture_state(
    app: &mut App,
    main_size: (f32, f32),
    thumb: crate::gallery::thumb::ThumbParams,
    now: Duration,
) -> Option<SnapshotView> {
    match app.active_surface() {
        ActiveSurface::Home => Some(SnapshotView::Home(crate::workspace::home::snapshot_state(
            app,
            main_size.1,
        ))),
        // 资料库根视图与工作区宫格/列表共用同一份快照状态(当前视图模式决定卡片或列表行)。
        ActiveSurface::LibraryRoots => Some(SnapshotView::Gallery(Box::new(
            crate::gallery::data::snapshot_state(app, main_size, thumb, now),
        ))),
        ActiveSurface::LibraryContent if app.main_view == MainView::Gallery => {
            Some(SnapshotView::Gallery(Box::new(
                crate::gallery::data::snapshot_state(app, main_size, thumb, now),
            )))
        }
        _ => None,
    }
}

/// 离屏渲染当前页(窄状态克隆,§7.1),转 RGBA 位图。
pub(crate) fn capture(
    app: &mut App,
    ui: &mut Ui<'_>,
    main: (f32, f32, f32, f32),
) -> Option<Bitmap> {
    let (mw, mh) = (main.2, main.3);
    let scale = ui.scale_factor();
    if mw <= 0. || mh <= 0. || scale <= 0. || !can_capture(app) {
        return None;
    }
    // 复用同一块离屏 target：保留字形/文本光栅缓存，否则每次导航都要冷建字体图集
    // （实测首帧 18ms → 复用后 ~3ms）；尺寸/缩放变化时重建。空闲超时由
    // `release_idle_target` 在帧首释放（Q-158）。
    let cached = SNAPSHOT_TARGET.with(|slot| slot.borrow_mut().take());
    let mut target = match cached {
        Some((w, h, s, target, _))
            if (w - mw).abs() < 0.5 && (h - mh).abs() < 0.5 && s == scale =>
        {
            target
        }
        _ => Offscreen::with_fonts(mw, mh, scale, &crate::preview::fonts::document_fonts()).ok()?,
    };
    let mut ctx = Context::new(ui.theme());
    // 渲染两帧让文本测量/布局稳定(首帧 rect 未定),但 SnapshotApp 每帧 take 一次槽:
    // 第一帧就把状态取空,第二帧渲染的是纯白背景——snapshot 取最后一帧,位图整张白。
    // 填一次槽(离屏 Context 首帧 relayout 多 pass,SnapshotApp 按 clone 读取,
    // 不消耗槽;此前 take 式读取让最后一 pass 拿到空,快照整张白)。
    let now = ui.elapsed();
    let style = app.reading_style(ui.theme().is_dark());
    let column = aimio_markdown::render::reading::column_width(aimio_config::ColumnWidth::from(
        app.config.body_width,
    ))
    .unwrap_or(aimio_markdown::render::reading::STANDARD);
    let thumb = crate::gallery::thumb::ThumbParams { style, column };
    // 快照与实时宫格共享同一份常驻缩略状态（克隆 Rc，不 take、不清缓存）。
    let thumbs = std::rc::Rc::clone(&app.gallery_thumbs);
    SNAPSHOT_THUMBS.with(|slot| *slot.borrow_mut() = Some(thumbs));
    SNAPSHOT.with(|slot| *slot.borrow_mut() = capture_state(app, (mw, mh), thumb, now));
    let mut snapshot_app = SnapshotApp;
    ctx.frame(&mut target, &mut snapshot_app);
    ctx.frame(&mut target, &mut snapshot_app);
    SNAPSHOT.with(|slot| *slot.borrow_mut() = None);
    SNAPSHOT_THUMBS.with(|slot| *slot.borrow_mut() = None);
    let (width, height, rgba) = {
        let shot = target.snapshot();
        let count = (shot.width as usize) * (shot.height as usize);
        let mut rgba = vec![0u8; count * 4];
        for (&pixel, out) in shot.pixels[..count].iter().zip(rgba.as_chunks_mut::<4>().0) {
            // 快照像素 = (A<<24)|(R<<16)|(G<<8)|B(ADR-0002 管线)。
            out[0] = (pixel >> 16) as u8;
            out[1] = (pixel >> 8) as u8;
            out[2] = pixel as u8;
            out[3] = (pixel >> 24) as u8;
        }
        (shot.width, shot.height, rgba)
    };
    SNAPSHOT_TARGET.with(|slot| {
        *slot.borrow_mut() = Some((mw, mh, scale, target, Instant::now()));
    });
    ui.request_repaint_after(SNAPSHOT_IDLE);
    Bitmap::from_rgba(width, height, rgba)
}

/// 离屏 target 空闲超时（Q-158）：转场结束保留 2 s 供连续导航复用，之后释放
/// 主区像素缓冲与独立 FontSystem/字形缓存。
const SNAPSHOT_IDLE: Duration = Duration::from_secs(2);

/// 帧首回收空闲超时的离屏 target（释放 ~3.9 MB 像素 + 离屏字体缓存）。
pub(crate) fn release_idle_target() {
    SNAPSHOT_TARGET.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot
            .as_ref()
            .is_some_and(|(_, _, _, _, last)| last.elapsed() >= SNAPSHOT_IDLE)
        {
            *slot = None;
        }
    });
}

/// 离屏 target 仍驻留时预约 2 s 后一帧执行回收（cpui 的 `request_repaint_after`
/// 只在本帧生效：收尾帧/动画帧每帧续约，最后一帧之后的 2 s 唤醒清理）。
pub(crate) fn schedule_release_if_retained(ui: &mut Ui<'_>) {
    if SNAPSHOT_TARGET.with(|slot| slot.borrow().is_some()) {
        ui.request_repaint_after(SNAPSHOT_IDLE);
    }
}

/// 复用的离屏 target：(宽, 高, 缩放, 渲染器, 最后使用时刻)。
type SnapshotTarget = (f32, f32, f32, Offscreen, Instant);

// 快照渲染期间的窄状态（克隆 Rc；同 UI 线程同步写读，捕获结束即清空）。
// 不能放进程级 static：并行测试的多线程 Harness 会互相覆盖/取空快照槽（Q-223）。
thread_local! {
    static SNAPSHOT: std::cell::RefCell<Option<SnapshotView>> =
        const { std::cell::RefCell::new(None) };
    static SNAPSHOT_THUMBS: std::cell::RefCell<
        Option<std::rc::Rc<std::cell::RefCell<crate::gallery::thumb::ThumbStore>>>,
    > = const { std::cell::RefCell::new(None) };
    /// 复用的离屏 target（尺寸, 缩放, renderer 字形缓存, 最后使用时刻）；同一 UI 线程。
    static SNAPSHOT_TARGET: std::cell::RefCell<Option<SnapshotTarget>> =
        const { std::cell::RefCell::new(None) };
}

/// 离屏渲染用的一次性 App:状态来自线程本地槽。
struct SnapshotApp;

impl cpui::App for SnapshotApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        // 顶层铺主题底色(Offscreen 的 clear 色固定白,暗色主题靠这层盖住)。
        ui.column()
            .w_fill()
            .h_fill()
            .bg(theme.background)
            .children(|ui| {
                let state = SNAPSHOT.with(|slot| slot.borrow().clone());
                if let Some(state) = state {
                    match state {
                        SnapshotView::Home(state) => {
                            crate::workspace::home::snapshot(&state, ui);
                        }
                        SnapshotView::Gallery(state) => {
                            crate::gallery::debug_log(|| {
                                format!(
                                    "snapshot: cards={} rows={} body={:.0}",
                                    state.cards.len(),
                                    state.rows.len(),
                                    state.body
                                )
                            });
                            if state.list {
                                crate::gallery::list_snapshot::render_snapshot(
                                    ui,
                                    &state.rows,
                                    state.body,
                                    state.main_h,
                                    state.sort,
                                    state.scroll_off,
                                );
                            } else {
                                SNAPSHOT_THUMBS.with(|slot| {
                                    // 转场快照只画静态外观，不接菜单；用临时菜单状态满足卡片签名。
                                    let mut menus = crate::ui::menu_system::MenuSystem::default();
                                    let thumbs = slot.borrow().clone();
                                    if let Some(thumbs) = thumbs {
                                        let mut store = thumbs.borrow_mut();
                                        let mut layer = crate::gallery::thumb::ThumbLayer {
                                            state: &mut store,
                                            params: &state.thumb,
                                            now: state.now,
                                            animate: state.animate,
                                            defer: false,
                                            allow_raster: false,
                                            remote: None,
                                        };
                                        crate::gallery::render_grid(
                                            ui,
                                            &state.cards,
                                            state.body,
                                            state.scroll_off,
                                            Some(state.main_h),
                                            Some(&mut layer),
                                            &mut menus,
                                        );
                                    } else {
                                        crate::gallery::render_grid(
                                            ui,
                                            &state.cards,
                                            state.body,
                                            state.scroll_off,
                                            Some(state.main_h),
                                            None,
                                            &mut menus,
                                        );
                                    }
                                });
                            }
                        }
                    }
                } else {
                    crate::gallery::debug_log(|| "snapshot: EMPTY STATE".to_owned());
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsing_touch_keeps_target_alive_past_idle_timeout() {
        let target = Offscreen::new(8., 8., 1.).expect("offscreen");
        SNAPSHOT_TARGET.with(|slot| {
            *slot.borrow_mut() = Some((
                8.,
                8.,
                1.,
                target,
                Instant::now() - SNAPSHOT_IDLE - Duration::from_millis(100),
            ));
        });
        // 资料库/宫格浏览期间每帧刷新最后使用时刻：空闲超时不再释放热 target。
        touch_retained_target();
        release_idle_target();
        assert!(
            SNAPSHOT_TARGET.with(|slot| slot.borrow().is_some()),
            "browsing touch keeps the offscreen target warm"
        );
        SNAPSHOT_TARGET.with(|slot| {
            *slot.borrow_mut() = None;
        });
    }

    #[test]
    fn idle_snapshot_target_is_released_while_fresh_target_is_kept() {
        let target = Offscreen::new(8., 8., 1.).expect("offscreen");
        SNAPSHOT_TARGET.with(|slot| {
            *slot.borrow_mut() = Some((
                8.,
                8.,
                1.,
                target,
                Instant::now() - SNAPSHOT_IDLE - Duration::from_millis(100),
            ));
        });
        release_idle_target();
        assert!(
            SNAPSHOT_TARGET.with(|slot| slot.borrow().is_none()),
            "idle offscreen target must be released"
        );

        let target = Offscreen::new(8., 8., 1.).expect("offscreen");
        SNAPSHOT_TARGET.with(|slot| {
            *slot.borrow_mut() = Some((8., 8., 1., target, Instant::now()));
        });
        release_idle_target();
        assert!(
            SNAPSHOT_TARGET.with(|slot| slot.borrow().is_some()),
            "fresh offscreen target stays for consecutive transitions"
        );
        SNAPSHOT_TARGET.with(|slot| {
            *slot.borrow_mut() = None;
        });
    }
}

#[cfg(test)]
#[path = "settings_transition_tests.rs"]
mod settings_transition_tests;
