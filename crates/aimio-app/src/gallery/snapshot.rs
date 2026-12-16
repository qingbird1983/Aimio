//! 宫格快照来源(转场骨架的场景实现;gallery-cards §7.1)。
//!
//! 转场骨架(`transition.rs`)只做「意图 → 快照 → 双位图合成 → 降级」;本文件向它提供
//! 宫格场景的视图键(当前目录栈顶)、主区矩形与快照渲染函数(离屏渲染当前宫格页)。
//! 第二场景(项目仓库管理)接入时自备同款 [`ViewSource`],不改骨架内部。
//!
//! 快照实现采用「窄状态克隆」:cpui 的 `App: 'static` 约束不允许借用 App 做离屏渲染,
//! 帧首(&mut App 独占)把卡片数据克隆进全局槽,零字段的一次性 App 用与真实页同一条
//! [`crate::gallery::render_grid`] 管线画进 Offscreen(drag_out 的 Chip 是同款机制)。

use std::sync::Mutex;

use cpui::{Bitmap, Context, Offscreen, Ui};

use crate::app::App;
use crate::gallery::transition::{ViewKey, ViewSource};

/// 宫格当前视图键:导航 = 目录栈顶变化。栈空(尚未进入任何目录)返回 `ViewKey::none`。
pub(crate) fn view_key(app: &App) -> ViewKey {
    match app.gallery_stack.last() {
        Some(top) => ViewKey::new(format!("gallery:{}", top.display())),
        None => ViewKey::none(),
    }
}

/// 宫格场景的转场视图来源:视图键 + 主区矩形 + 快照渲染函数。
pub(crate) fn view_source(app: &App, ui: &Ui<'_>) -> ViewSource {
    ViewSource {
        key: view_key(app),
        main: main_rect(app, ui),
        capture,
    }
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

/// 离屏渲染当前宫格页(窄状态克隆,§7.1),转 RGBA 位图。
pub(crate) fn capture(app: &mut App, ui: &Ui<'_>, main: (f32, f32, f32, f32)) -> Option<Bitmap> {
    let (mw, mh) = (main.2, main.3);
    let scale = ui.scale_factor();
    if mw <= 0. || mh <= 0. || scale <= 0. {
        return None;
    }
    // 复用同一块离屏 target：保留字形/文本光栅缓存，否则每次导航都要冷建字体图集
    // （实测首帧 18ms → 复用后 ~3ms）；尺寸/缩放变化时重建。
    let mut cached = SNAPSHOT_TARGET.with(|slot| slot.borrow_mut().take());
    let mut target = match cached.take() {
        Some((w, h, s, target)) if (w - mw).abs() < 0.5 && (h - mh).abs() < 0.5 && s == scale => {
            target
        }
        _ => Offscreen::with_fonts(mw, mh, scale, &crate::preview::fonts::document_fonts()).ok()?,
    };
    let mut ctx = Context::new(ui.theme());
    // 渲染两帧让文本测量/布局稳定(首帧 rect 未定),但 SnapshotApp 每帧 take 一次槽:
    // 第一帧就把状态取空,第二帧渲染的是纯白背景——snapshot 取最后一帧,位图整张白。
    // 填一次槽(离屏 Context 首帧 relayout 多 pass,SnapshotApp 按 clone 读取,
    // 不消耗槽;此前 take 式读取让最后一 pass 拿到空,快照整张白)。
    let style = app.reading_style(ui.theme().is_dark());
    let column = crate::preview::body_width::column_width(app.config.body_width)
        .unwrap_or(crate::preview::body_width::STANDARD);
    let thumb = crate::gallery::thumb::ThumbParams { style, column };
    // 快照与实时宫格共享同一份常驻缩略状态（克隆 Rc，不 take、不清缓存）。
    let thumbs = std::rc::Rc::clone(&app.gallery_thumbs);
    SNAPSHOT_THUMBS.with(|slot| *slot.borrow_mut() = Some(thumbs));
    *SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(crate::gallery::data::snapshot_state(app, (mw, mh), thumb));
    let mut snapshot_app = SnapshotApp;
    ctx.frame(&mut target, &mut snapshot_app);
    ctx.frame(&mut target, &mut snapshot_app);
    *SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    SNAPSHOT_THUMBS.with(|slot| *slot.borrow_mut() = None);
    let (width, height, rgba) = {
        let shot = target.snapshot();
        let count = (shot.width as usize) * (shot.height as usize);
        let mut rgba = Vec::with_capacity(count * 4);
        for &pixel in &shot.pixels[..count] {
            // 快照像素 = (A<<24)|(R<<16)|(G<<8)|B(ADR-0002 管线)。
            rgba.push((pixel >> 16) as u8);
            rgba.push((pixel >> 8) as u8);
            rgba.push(pixel as u8);
            rgba.push((pixel >> 24) as u8);
        }
        (shot.width, shot.height, rgba)
    };
    SNAPSHOT_TARGET.with(|slot| *slot.borrow_mut() = Some((mw, mh, scale, target)));
    Bitmap::from_rgba(width, height, rgba)
}

/// 快照渲染的状态槽(帧首写入,离屏渲染帧内取走;不跨帧持有锁)。
static SNAPSHOT: Mutex<Option<crate::gallery::data::SnapshotState>> = Mutex::new(None);

// 快照渲染期间共享的缩略状态（克隆 Rc；同 UI 线程，渲染结束即释放引用）。
thread_local! {
    static SNAPSHOT_THUMBS: std::cell::RefCell<
        Option<std::rc::Rc<std::cell::RefCell<crate::gallery::thumb::ThumbStore>>>,
    > = const { std::cell::RefCell::new(None) };
    /// 复用的离屏 target（尺寸, 缩放, renderer 字形缓存）；同一 UI 线程。
    static SNAPSHOT_TARGET: std::cell::RefCell<Option<(f32, f32, f32, Offscreen)>> =
        const { std::cell::RefCell::new(None) };
}

/// 离屏渲染用的一次性 App:状态来自全局槽。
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
                let state = SNAPSHOT.lock().ok().and_then(|slot| slot.clone());
                match &state {
                    Some(state) => crate::gallery::debug_log(&format!(
                        "snapshot: cards={} body={:.0}",
                        state.cards.len(),
                        state.body
                    )),
                    None => crate::gallery::debug_log("snapshot: EMPTY STATE"),
                }
                if let Some(state) = state {
                    SNAPSHOT_THUMBS.with(|slot| {
                        let thumbs = slot.borrow().clone();
                        if let Some(thumbs) = thumbs {
                            let mut store = thumbs.borrow_mut();
                            let mut layer = crate::gallery::thumb::ThumbLayer {
                                state: &mut store,
                                params: &state.thumb,
                            };
                            crate::gallery::render_grid(
                                ui,
                                &state.cards,
                                state.body,
                                Some(state.main_h),
                                Some(&mut layer),
                            );
                        } else {
                            crate::gallery::render_grid(
                                ui,
                                &state.cards,
                                state.body,
                                Some(state.main_h),
                                None,
                            );
                        }
                    });
                }
            });
    }
}
