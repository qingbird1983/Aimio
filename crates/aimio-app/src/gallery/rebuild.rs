//! 宫格周期刷新(审计 13·28):过期卡片续用 + 后台线程全量重建,落地帧替换。
//!
//! 此前缓存过期后在**渲染帧内**同步重建,大目录上每秒一次几十毫秒的帧尖刺;
//! 现在过期后 stale-while-revalidate:先返回旧卡,后台线程做纯 IO(目录纸源),
//! 帧首 [`poll_rebuild`] 收割落地。卡片缩略正文由 `gallery/thumb/` 按需
//! 从磁盘解析渲染(Phase-7:旧文件头文本缩略链路已移除)。

use aimio_config::ContentFormat;
use aimio_i18n::t;
use std::path::{Path, PathBuf};

use crate::app::App;
use crate::gallery::data::{
    Card, FolderDoc, GalleryEntry, card_data, current_dir, display_name, entries_for, store_cards,
};
use crate::workspace::Kind;

/// 卡片列表刷新间隔：文件内容变化不必每帧 stat，1 秒一次足够。
const CARD_REFRESH_SECS: f64 = 1.0;

/// 刷新间隔退避（审计 18·12）：重建结果连续无变化时 1s→2s→…→16s 封顶——
/// 稳态停在宫格页不再每秒 spawn 一轮全量 walk（网络盘上每轮多次 RTT 的持续 IO）。
/// 目录 / 代次 / 语言一变即回到 1s。
fn refresh_backoff(idle_rebuilds: u32) -> f64 {
    CARD_REFRESH_SECS * (1u32 << idle_rebuilds.min(4)) as f64
}

/// 一次后台重建的落地结果:`(目录, 扫描代次, 语言, 卡片)`。
pub(crate) type RebuildResult = (PathBuf, u64, aimio_i18n::Locale, Vec<Card>);

/// 取当前目录的卡片；命中缓存直接复用，避免每帧 stat 与重建。
///
/// 缓存过期后不再在渲染帧内同步全量重建（大目录上每秒一次几十毫秒的帧尖刺，
/// 审计 13·28）：有过期卡片就**续用**并发起后台重建，落地帧首替换；无卡片可
/// 续用（首次进目录 / 换目录 / 换语言）才同步构建一次。
pub(crate) fn cards_for(app: &mut App, now: f64, waker: cpui::Waker) -> Vec<Card> {
    crate::workspace::filter::ensure_visible(app);
    let dir = current_dir(app);
    let fresh = match &app.gallery_cards {
        Some((cached_dir, epoch, locale, built_at, _)) => {
            Some(cached_dir.as_path()) == dir.as_deref()
                && *epoch == app.scan_epoch
                && *locale == aimio_i18n::locale()
                && now - *built_at < refresh_backoff(app.gallery_idle_rebuilds)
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
    // stale 基准随通道携带:落地时比对是否「无变化」驱动退避(审计 18·12)。
    if app.gallery_rebuild_rx.is_none()
        && let Some(dir) = dir
    {
        let entries = entries_for(app);
        let (epoch, locale) = (app.scan_epoch, aimio_i18n::locale());
        let formats = app.config.display.library.formats.clone();
        let (tx, rx) = std::sync::mpsc::channel::<RebuildResult>();
        let baseline = stale.clone().unwrap_or_default();
        std::thread::spawn(move || {
            let cards = rebuild_cards_offline(&entries, &formats);
            let _ = tx.send((dir, epoch, locale, cards));
            waker.wake();
        });
        app.gallery_rebuild_rx = Some((rx, baseline));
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

/// 帧首收割后台重建结果 + 缩略图按需预取/空闲释放（Q-145）。
pub(crate) fn poll_rebuild(app: &mut App, ui: &mut cpui::Ui<'_>) {
    let now = ui.elapsed().as_secs_f64();
    crate::gallery::thumb::prefetch::poll(app, ui);
    poll_cards(app, now);
}

/// 收割后台重建结果:目录 / 扫描代次 / 语言仍匹配才替换缓存;线程异常退出
/// 自愈释放通道(不卡后续重建)。
fn poll_cards(app: &mut App, now: f64) {
    let Some((rx, _)) = app.gallery_rebuild_rx.as_ref() else {
        return;
    };
    match rx.try_recv() {
        Ok((dir, epoch, locale, cards)) => {
            // take 掉整个 tuple(通道 + 续用基准);Ok 分支才需要基准做退避比较。
            let baseline = app
                .gallery_rebuild_rx
                .take()
                .map(|(_, baseline)| baseline)
                .unwrap_or_default();
            if Some(&dir) == current_dir(app).as_ref()
                && epoch == app.scan_epoch
                && locale == aimio_i18n::locale()
            {
                // 后台 walk 的纸源回填 folder_docs 缓存（审计 16·14）：否则
                // snapshot_state 的同步路径仍要在帧内递归 walk 一遍。
                for card in &cards {
                    if card.dir {
                        app.folder_docs
                            .insert(card.path.clone(), (epoch, card.papers.clone()));
                    }
                }
                // 与续用基准一致 = 本轮无变化：退避加档；有变化回 1s（审计 18·12）。
                // 冷启动（无基准）视作有变化。
                app.gallery_idle_rebuilds = if !baseline.is_empty() && baseline == cards {
                    app.gallery_idle_rebuilds.saturating_add(1)
                } else {
                    0
                };
                app.gallery_cards = Some((dir, epoch, locale, now, cards));
            }
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => {}
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            app.gallery_rebuild_rx = None;
        }
    }
}

/// 后台重建:纯 IO + 纯函数,不碰 `App`。与 `card_data` 同语义。
fn rebuild_cards_offline(entries: &[GalleryEntry], formats: &[ContentFormat]) -> Vec<Card> {
    entries
        .iter()
        .map(|entry| {
            let (dir, count, papers) = match entry.kind {
                Kind::Directory => (
                    true,
                    entry.child_count,
                    walk_folder_docs(&entry.path, formats),
                ),
                Kind::File => (false, 0, Vec::new()),
            };
            let count_label = t!("workspace-gallery-item-count", count = count).to_string();
            Card {
                path: entry.path.clone(),
                dir,
                name: display_name(entry),
                count_label,
                papers,
            }
        })
        .collect()
}

/// 不依赖 `App` 的文件夹纸源收集：与同步路径共用一份实现（审计 16·20）。
fn walk_folder_docs(dir: &Path, formats: &[ContentFormat]) -> Vec<FolderDoc> {
    crate::gallery::data::folder_docs_from_walk(dir, formats)
}
