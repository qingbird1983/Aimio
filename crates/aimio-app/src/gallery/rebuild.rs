//! 宫格周期刷新(审计 13·28):过期卡片续用 + 后台线程全量重建,落地帧替换。
//!
//! 此前缓存过期后在**渲染帧内**同步重建,大目录上每秒一次几十毫秒的帧尖刺;
//! 现在过期后 stale-while-revalidate:先返回旧卡,后台线程做纯 IO(目录纸源 +
//! 缩略行),帧首 [`poll_rebuild`] 收割落地。预览缓存经 [`SharedPreviewCache`]
//! 由 UI 与后台线程共享(mtime 键复用,不重读未变的文件)。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use aimio_i18n::{Locale, Text, fill, tr};

use crate::app::App;
use crate::gallery::data::{
    Card, FolderDoc, GalleryEntry, PreviewLine, card_data, current_dir, display_name, entries_for,
    read_preview, store_cards, walk_md_files,
};
use crate::workspace::Kind;

/// 卡片列表刷新间隔：文件内容变化不必每帧 stat，1 秒一次足够。
const CARD_REFRESH_SECS: f64 = 1.0;

/// 宫格预览缓存(UI 线程与后台重建线程共享;mtime 键复用)。
pub(crate) type PreviewCache = Mutex<HashMap<PathBuf, (Option<SystemTime>, Vec<PreviewLine>)>>;
/// [`PreviewCache`] 的共享形态(App 持有,后台线程克隆 Arc)。
pub(crate) type SharedPreviewCache = Arc<PreviewCache>;

/// 一次后台重建的落地结果:`(目录, 扫描代次, 语言, 卡片)`。
pub(crate) type RebuildResult = (PathBuf, u64, Locale, Vec<Card>);

/// 取当前目录的卡片；命中缓存直接复用，避免每帧 stat 与重建。
///
/// 缓存过期后不再在渲染帧内同步全量重建（大目录上每秒一次几十毫秒的帧尖刺，
/// 审计 13·28）：有过期卡片就**续用**并发起后台重建，落地帧首替换；无卡片可
/// 续用（首次进目录 / 换目录 / 换语言）才同步构建一次。
pub(crate) fn cards_for(app: &mut App, now: f64, waker: cpui::Waker) -> Vec<Card> {
    let dir = current_dir(app);
    let fresh = match &app.gallery_cards {
        Some((cached_dir, epoch, locale, built_at, _)) => {
            Some(cached_dir.as_path()) == dir.as_deref()
                && *epoch == app.scan_epoch
                && *locale == app.locale
                && now - *built_at < CARD_REFRESH_SECS
        }
        None => false,
    };
    if fresh {
        return app
            .gallery_cards
            .take()
            .map(|(_, _, _, _, cards)| cards)
            .unwrap_or_default();
    }
    let stale = app.gallery_cards.take().map(|(_, _, _, _, cards)| cards);
    // 后台重建单在途;目录 / 代次 / 语言在 spawn 与落地两处校验,不匹配的结果丢弃。
    if app.gallery_rebuild_rx.is_none()
        && let Some(dir) = dir
    {
        let entries = entries_for(app);
        let (epoch, locale) = (app.scan_epoch, app.locale);
        let previews = Arc::clone(&app.gallery_previews);
        let (tx, rx) = std::sync::mpsc::channel::<RebuildResult>();
        std::thread::spawn(move || {
            let cards = rebuild_cards_offline(&entries, locale, &previews);
            let _ = tx.send((dir, epoch, locale, cards));
            waker.wake();
        });
        app.gallery_rebuild_rx = Some(rx);
    }
    match stale {
        Some(cards) => cards,
        None => {
            // 冷启动:同步构建一次(首帧一次性成本;周期刷新都走后台)。
            let cards = {
                let entries = entries_for(app);
                entries.iter().map(|entry| card_data(app, entry)).collect()
            };
            store_cards(app, cards, now);
            app.gallery_cards
                .take()
                .map(|(_, _, _, _, cards)| cards)
                .unwrap_or_default()
        }
    }
}

/// 帧首收割后台重建结果:目录 / 扫描代次 / 语言仍匹配才替换缓存;线程异常退出
/// 自愈释放通道(不卡后续重建)。
pub(crate) fn poll_rebuild(app: &mut App, now: f64) {
    let Some(rx) = app.gallery_rebuild_rx.as_ref() else {
        return;
    };
    match rx.try_recv() {
        Ok((dir, epoch, locale, cards)) => {
            app.gallery_rebuild_rx = None;
            if Some(&dir) == current_dir(app).as_ref()
                && epoch == app.scan_epoch
                && locale == app.locale
            {
                app.gallery_cards = Some((dir, epoch, locale, now, cards));
            }
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            app.gallery_rebuild_rx = None;
        }
    }
}

/// 后台重建:纯 IO + 纯函数,不碰 `App`。与 `card_data` 同语义,预览缓存经
/// [`SharedPreviewCache`] 共享读写(线程里查 mtime 命中就不重读文件)。
fn rebuild_cards_offline(
    entries: &[GalleryEntry],
    locale: Locale,
    previews: &PreviewCache,
) -> Vec<Card> {
    entries
        .iter()
        .map(|entry| {
            let (dir, count, papers) = match entry.kind {
                Kind::Directory => (true, entry.child_count, walk_folder_docs(&entry.path)),
                Kind::File => (false, 0, Vec::new()),
            };
            let front = papers
                .first()
                .map(|doc| doc.path.clone())
                .or_else(|| matches!(entry.kind, Kind::File).then(|| entry.path.clone()));
            let lines = front
                .map(|path| cached_preview_shared(&path, previews))
                .unwrap_or_default();
            let count_label = fill(
                tr(locale, Text::GalleryItemCount),
                &[("count", &count.to_string())],
            );
            Card {
                path: entry.path.clone(),
                dir,
                name: display_name(entry),
                count_label,
                papers,
                lines,
            }
        })
        .collect()
}

/// 不依赖 `App` 的文件夹纸源收集:每次全量 `walk_md_files`(上限内 IO,在后台线程)。
fn walk_folder_docs(dir: &Path) -> Vec<FolderDoc> {
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    let mut dirs_left = 32usize;
    walk_md_files(dir, 0, &mut dirs_left, &mut files);
    files.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    files
        .into_iter()
        .take(3)
        .map(|(_, path)| FolderDoc {
            title: path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("")
                .to_owned(),
            path,
        })
        .collect()
}

/// `cached_preview` 的共享缓存版(后台线程用):锁内查 mtime,命中复用,未命中读文件。
fn cached_preview_shared(path: &Path, previews: &PreviewCache) -> Vec<PreviewLine> {
    let modified: Option<SystemTime> = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok();
    let mut cache = previews.lock().expect("preview cache");
    if let Some((stamp, lines)) = cache.get(path)
        && *stamp == modified
    {
        return lines.clone();
    }
    let lines = read_preview(path);
    cache.insert(path.to_owned(), (modified, lines.clone()));
    lines
}
