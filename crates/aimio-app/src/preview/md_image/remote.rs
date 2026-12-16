//! 远程图片会话（Phase-3 W3）：后台线程经 `aimio-update` 下载到磁盘缓存，
//! `mpsc` + `ui.waker()` 唤醒重绘；进入可见块触发；会话内失败/下载中各去重一次。
//!
//! 网络只在 `aimio-update`；本模块只调度缓存读取与解码消费。

use aimio_i18n::t;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use cpui::Ui;

use crate::preview::document_theme::ReadingStyle;
use crate::preview::lightbox::Lightbox;
use crate::preview::md_image::decode;
use crate::preview::md_image::gif::GifPlayer;
use crate::preview::md_image::{ImageContent, ImageOptions, draw_content, render_placeholder};

enum Entry {
    Pending(Receiver<Result<PathBuf, String>>),
    Ready(ImageContent),
    Failed(String),
}

/// 远程图片会话状态（App 字段，经 `CodeCtx.remote` 传入渲染链）。
#[derive(Default)]
pub(crate) struct RemoteImages {
    entries: HashMap<String, Entry>,
    proxy: Option<String>,
    cache_root: Option<PathBuf>,
    pruned_for: Option<PathBuf>,
}

impl RemoteImages {
    /// 每帧由调用方刷新当前代理与缓存根目录（配置改动当帧生效）；首次拿到缓存根时清理一次。
    pub(crate) fn configure(&mut self, proxy: Option<String>, cache_root: Option<PathBuf>) {
        if cache_root.is_some() && self.pruned_for != cache_root {
            if let Some(root) = &cache_root {
                aimio_update::prune_remote_image_cache(root);
            }
            self.pruned_for = cache_root.clone();
        }
        self.proxy = proxy;
        self.cache_root = cache_root;
    }

    /// 丢弃会话内全部条目（切文档 / 清文档时调用）：`Ready` 持有的是解码后的 RGBA
    /// 位图（可达下载文件体积的数倍），App 级只增不减会让内存随浏览单调增长
    /// （审计 13·22）。磁盘缓存（LRU）在,重新打开同一文档不费网络。
    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }
}

/// 渲染远程图片：可见块调用触发一次下载；完成唤醒重绘。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    ui: &mut Ui<'_>,
    url: &str,
    alt: &str,
    colors: &ReadingStyle,
    remote: &mut RemoteImages,
    options: ImageOptions,
    lightbox: &mut Lightbox,
    player: &mut GifPlayer,
) {
    if !remote.entries.contains_key(url) {
        let Some(cache_root) = remote.cache_root.clone() else {
            remote.entries.insert(
                url.to_owned(),
                Entry::Failed("cache dir unavailable".into()),
            );
            return render_state(ui, url, alt, colors, remote, options, lightbox, player);
        };
        if let Some(bytes) = aimio_update::read_cached_remote_image(&cache_root, url) {
            let entry = match decode::decode_bytes(&bytes) {
                Ok(content) => Entry::Ready(content),
                Err(error) => Entry::Failed(error.message()),
            };
            remote.entries.insert(url.to_owned(), entry);
        } else if colors.still {
            // 缩略静态渲染：只用已缓存图，未命中给占位，不起线程不联网。
            remote.entries.insert(
                url.to_owned(),
                Entry::Failed(t!("preview-image-offline").to_string()),
            );
        } else {
            let (tx, rx) = mpsc::channel();
            let waker = ui.waker();
            let target = url.to_owned();
            let proxy = remote.proxy.clone();
            let root = cache_root.clone();
            std::thread::spawn(move || {
                let result = aimio_update::fetch_remote_image(&target, &root, proxy.as_deref())
                    .map_err(|error| error.to_string());
                let _ = tx.send(result);
                waker.wake();
            });
            remote.entries.insert(url.to_owned(), Entry::Pending(rx));
        }
    }
    // 轮询在途下载（不阻塞）。
    let update = match remote.entries.get(url) {
        Some(Entry::Pending(rx)) => match rx.try_recv() {
            Ok(Ok(path)) => Some(match std::fs::read(&path) {
                Ok(bytes) => match decode::decode_bytes(&bytes) {
                    Ok(content) => Entry::Ready(content),
                    Err(error) => Entry::Failed(error.message()),
                },
                Err(error) => Entry::Failed(error.to_string()),
            }),
            Ok(Err(reason)) => Some(Entry::Failed(reason)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Entry::Failed("download interrupted".into())),
        },
        _ => None,
    };
    if let Some(entry) = update {
        remote.entries.insert(url.to_owned(), entry);
    }
    render_state(ui, url, alt, colors, remote, options, lightbox, player);
}

#[allow(clippy::too_many_arguments)]
fn render_state(
    ui: &mut Ui<'_>,
    url: &str,
    alt: &str,
    colors: &ReadingStyle,
    remote: &RemoteImages,
    options: ImageOptions,
    lightbox: &mut Lightbox,
    player: &mut GifPlayer,
) {
    match remote.entries.get(url) {
        Some(Entry::Ready(content)) => {
            draw_content(ui, content.clone(), alt, options, colors, lightbox, player)
        }
        Some(Entry::Pending(_)) => {
            let message = t!("preview-image-loading");
            render_placeholder(
                ui,
                colors,
                alt,
                url,
                Some(message.to_string()),
                options.compact,
            );
        }
        Some(Entry::Failed(reason)) => {
            let message = t!("preview-image-load-failed", reason = reason).to_string();
            render_placeholder(ui, colors, alt, url, Some(message), options.compact);
        }
        None => {
            // 理论上刚插入，不会走到；给出占位而不是静默。
            let message = t!("preview-image-loading");
            render_placeholder(
                ui,
                colors,
                alt,
                url,
                Some(message.to_string()),
                options.compact,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 审计 13·22:切文档清空会话缓存——Ready 位图(App 级只增不减会让内存随
    /// 浏览单调增长)必须在文档切换点整体释放。
    #[test]
    fn clear_drops_all_entries() {
        let mut remote = RemoteImages::default();
        remote.entries.insert(
            "https://example.com/a.png".to_owned(),
            Entry::Failed("stub".to_owned()),
        );
        remote.entries.insert(
            "https://example.com/b.png".to_owned(),
            Entry::Failed("stub".to_owned()),
        );
        remote.configure(None, None);
        remote.pruned_for = None;
        remote.clear();
        assert!(remote.entries.is_empty(), "session entries must be dropped");
    }

    /// Phase-7 A7：缩略静态模式未缓存的远程图直接占位，不起下载线程不联网。
    #[test]
    fn still_frames_show_cached_only_without_starting_downloads() {
        struct Probe {
            remote: RemoteImages,
            lightbox: Lightbox,
            player: GifPlayer,
            colors: ReadingStyle,
            url: String,
        }
        impl cpui::App for Probe {
            fn ui(&mut self, ui: &mut cpui::Ui<'_>) {
                crate::preview::md_image::remote::render(
                    ui,
                    &self.url,
                    "alt",
                    &self.colors,
                    &mut self.remote,
                    ImageOptions {
                        max_width: None,
                        caption: true,
                        compact: false,
                    },
                    &mut self.lightbox,
                    &mut self.player,
                );
            }
        }
        let root = std::env::temp_dir().join(format!(
            "aimio-thumb-offline-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temp dir");
        let url = "https://example.invalid/never-download.png".to_owned();
        let mut app = Probe {
            remote: RemoteImages::default(),
            lightbox: Lightbox::default(),
            player: GifPlayer::default(),
            colors: ReadingStyle::new(false, 16, 1.625),
            url: url.clone(),
        };
        app.colors.still = true;
        app.remote.configure(None, Some(root.clone()));
        let mut harness = cpui_test::Harness::with(cpui_test::Setup::new().size(400, 300), app);
        harness.settle();
        assert!(
            matches!(harness.app.remote.entries.get(&url), Some(Entry::Failed(_))),
            "still mode must fail-closed offline instead of spawning a download"
        );
        let leaked: Vec<_> = std::fs::read_dir(&root).expect("read cache").collect();
        assert!(leaked.is_empty(), "still mode must not write cache files");
        std::fs::remove_dir_all(&root).ok();
    }
}
