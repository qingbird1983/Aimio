//! 缩略图部门 · 文档缩略离屏栅格化（Q-244）：`RichDoc` → 固定低清档位图。
//!
//! 用 cpui `Offscreen` 复用转场快照同一套离屏机制（固定 target 保留字形/文本光栅缓存）；
//! 文档缩略只在离屏栅格化时走一次正文同管线排版（`base_render::render_document`），
//! 卡片渲染只贴产出的位图。`cpui::App` 要求 `'static`，故 job/远程会话经线程本地槽传递
//! （同 `snapshot.rs` 模式），栅格化结束同步取回。

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::time::Duration;

use aimio_markdown::document::RichDoc;
use aimio_markdown::scene::A11yNode;
use cpui::{Context, Offscreen, Ui};

use super::base_render;
use super::scale::{FontsKey, ThumbParams, ThumbScale, ThumbVariant};
use crate::md_base::LayoutCache;
use crate::md_base::remote::RemoteImages;

struct DocTarget {
    variant: ThumbVariant,
    fonts_key: FontsKey,
    target: Offscreen,
}

struct DocJob {
    rich: RichDoc,
    cache: RefCell<LayoutCache>,
    scale: ThumbScale,
}

thread_local! {
    /// 复用的离屏文档缩略 target（文档卡 256×288 / 文件夹前纸 256×160，各一槽，同 UI 线程专用）。
    static DOC_TARGETS: RefCell<Vec<DocTarget>> = const { RefCell::new(Vec::new()) };
    /// 本次栅格化的文档 job（`'static` App 经线程本地槽读取）。
    static DOC_JOB: RefCell<Option<DocJob>> = const { RefCell::new(None) };
    /// 本次栅格化借用的远程图片会话（同步归还宿主 `RemoteImages`）。
    static DOC_REMOTE: RefCell<Option<RemoteImages>> = const { RefCell::new(None) };
    static DOC_REMOTE_PENDING: Cell<bool> = const { Cell::new(false) };
    static DOC_REMOTE_BACKOFF: RefCell<Option<Duration>> = const { RefCell::new(None) };
    static DOC_A11Y: RefCell<Vec<A11yNode>> = const { RefCell::new(Vec::new()) };
}

fn with_target<R>(
    variant: ThumbVariant,
    fonts_key: &FontsKey,
    run: impl FnOnce(&mut Offscreen) -> R,
) -> Option<R> {
    DOC_TARGETS.with(|slot| {
        let mut slot = slot.borrow_mut();
        let index = slot
            .iter()
            .position(|entry| entry.variant == variant && entry.fonts_key == *fonts_key);
        let index = match index {
            Some(index) => index,
            None => {
                let (w, h) = variant.size();
                let fonts = crate::preview::fonts::document_fonts_for(
                    fonts_key.0.as_deref(),
                    fonts_key.1.as_deref(),
                );
                let target = Offscreen::with_fonts(w as f32, h as f32, 1.0, &fonts).ok()?;
                slot.retain(|entry| entry.variant != variant);
                slot.push(DocTarget {
                    variant,
                    fonts_key: fonts_key.clone(),
                    target,
                });
                slot.len() - 1
            }
        };
        Some(run(&mut slot[index].target))
    })
}

struct DocRasterApp;

impl cpui::App for DocRasterApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        DOC_JOB.with(|slot| {
            let job = slot.borrow();
            let Some(job) = job.as_ref() else {
                return;
            };
            DOC_REMOTE.with(|remote| {
                let mut guard = remote.borrow_mut();
                let mut pending = false;
                // 文档卡片纸面底色（`render_document` 用 `theme.surface`）；位图不透明，直接贴回纸面。
                ui.column()
                    .w_fill()
                    .h_fill()
                    .bg(theme.surface)
                    .children(|ui| {
                        let (remote, backoff, a11y) = base_render::render_document(
                            ui,
                            &job.cache,
                            &job.rich,
                            &job.scale,
                            guard.as_mut(),
                        );
                        pending = remote;
                        DOC_REMOTE_BACKOFF.with(|slot| *slot.borrow_mut() = backoff);
                        DOC_A11Y.with(|slot| *slot.borrow_mut() = a11y);
                    });
                DOC_REMOTE_PENDING.with(|flag| flag.set(pending));
            });
        });
    }
}

/// `rasterize_doc` 结果：位图 / 远程未决 / 退避等待 / 归还 RichDoc / a11y。
pub(super) type RasterizeResult = (cpui::Bitmap, bool, Option<Duration>, RichDoc, Vec<A11yNode>);

/// 把 `rich` 按 `variant` 栅格化为固定低清档位图（文档 256×288 / 前纸 256×160）；
/// 返回 `(位图, 远程图片仍未决需重试, 退避等待剩余时长, 归还的 RichDoc, 缩略内无障碍节点)`；
/// 失败返回 None（`RichDoc` 随之丢弃）。`waker` 为主窗唤醒器：离屏 Context 自身默认
/// no-op waker 会让后台下载完成无人唤醒（审计 45·12），这里继承主窗 waker。
#[allow(clippy::too_many_arguments)]
pub(super) fn rasterize_doc(
    rich: RichDoc,
    base: &Path,
    params: &ThumbParams,
    variant: ThumbVariant,
    theme: cpui::Theme,
    remote: Option<&mut RemoteImages>,
    fonts_key: &FontsKey,
    waker: cpui::Waker,
) -> Option<RasterizeResult> {
    let mut cache = LayoutCache::default();
    cache.set_base_path(Some(base.to_path_buf()));
    let scale = variant.scale(params);
    let mut remote_ref = remote;
    let taken_remote = remote_ref.as_mut().map(|r| std::mem::take(&mut **r));
    DOC_REMOTE.with(|slot| *slot.borrow_mut() = taken_remote);
    DOC_A11Y.with(|slot| slot.borrow_mut().clear());
    DOC_JOB.with(|slot| {
        *slot.borrow_mut() = Some(DocJob {
            rich,
            cache: RefCell::new(cache),
            scale,
        });
    });
    let rendered: Option<(cpui::Bitmap, bool, Option<Duration>)> =
        with_target(variant, fonts_key, |target| {
            let mut app = DocRasterApp;
            let mut ctx = Context::new(theme);
            ctx.set_waker(waker);
            // 首帧布局（rect 未定），第二帧稳定后取快照（同转场快照口径）。
            ctx.frame(target, &mut app);
            ctx.frame(target, &mut app);
            let pending = DOC_REMOTE_PENDING.with(|flag| flag.replace(false));
            let backoff = DOC_REMOTE_BACKOFF.with(|slot| slot.borrow_mut().take());
            let shot = target.snapshot();
            let count = (shot.width as usize) * (shot.height as usize);
            if shot.pixels.len() < count {
                return None;
            }
            let mut rgba = vec![0u8; count * 4];
            for (&pixel, out) in shot.pixels[..count].iter().zip(rgba.as_chunks_mut::<4>().0) {
                // 离屏像素 = (A<<24)|(R<<16)|(G<<8)|B（ADR-0002 管线）。
                out[0] = (pixel >> 16) as u8;
                out[1] = (pixel >> 8) as u8;
                out[2] = pixel as u8;
                out[3] = (pixel >> 24) as u8;
            }
            let bitmap = cpui::Bitmap::from_rgba(shot.width, shot.height, rgba)?;
            Some((bitmap, pending, backoff))
        })
        .flatten();
    let rich = DOC_JOB
        .with(|slot| slot.borrow_mut().take().map(|job| job.rich))
        .expect("doc raster job present");
    let a11y = DOC_A11Y.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
    if let Some(target) = remote_ref.as_mut() {
        **target = DOC_REMOTE
            .with(|slot| slot.borrow_mut().take())
            .unwrap_or_default();
    }
    let (bitmap, pending, backoff) = rendered?;
    Some((bitmap, pending, backoff, rich, a11y))
}
