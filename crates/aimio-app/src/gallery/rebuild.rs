//! 宫格卡片缓存 + 缩略图按当前目录按需加载的帧首入口。
//!
//! 卡片数据全部派生自可见扫描树（纯内存、无 I/O），按 `(目录, scan_epoch, 语言, 排序)`
//! 缓存、键变时同步重建——不再有 1s 定时刷新/退避/后台线程（审计 20·7：旧实现的
//! `built_at` 每帧被 `store_cards` 续命导致那套机制永远不触发，而卡片已是纯内存派生）。
//! Phase-16：列表行缓存同款键（`rows_for`）。

use crate::app::App;
use crate::gallery::data::{
    Card, card_data, current_dir, entries_for, sort_spec, store_cards, store_rows,
};

/// 取当前目录的卡片：键命中直接复用缓存，否则同步重建并写回。
pub(crate) fn cards_for(app: &mut App) -> Vec<Card> {
    let dir = current_dir(app);
    if let Some(dir) = &dir {
        crate::workspace::sidebar::ensure_dir_loaded(app, dir);
    }
    let sort = sort_spec(app);
    let fresh = match &app.gallery_cards {
        Some((cached_dir, epoch, locale, cached_sort, _)) => {
            Some(cached_dir.as_path()) == dir.as_deref()
                && *epoch == app.scan_epoch
                && *locale == aimio_i18n::locale()
                && *cached_sort == sort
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
    let (cards, elapsed_ms) = {
        let started = std::time::Instant::now();
        let cards: Vec<Card> = entries_for(app).iter().map(card_data).collect();
        (cards, started.elapsed().as_secs_f64() * 1000.0)
    };
    let card_count = cards.len();
    crate::gallery::debug_log(|| {
        format!(
            "cards_for: rebuilt {} cards in {:.2}ms (dir cache entries {})",
            card_count,
            elapsed_ms,
            app.dir_cache.len()
        )
    });
    store_cards(app, cards);
    app.gallery_cards
        .take()
        .map(|(_, _, _, _, cards)| cards)
        .unwrap_or_default()
}

/// 取当前目录的列表行：键命中直接复用缓存，否则同步重建并写回（Phase-16）。
pub(crate) fn rows_for(app: &mut App) -> Vec<aimio_gallery::ListRow> {
    let dir = current_dir(app);
    if let Some(dir) = &dir {
        crate::workspace::sidebar::ensure_dir_loaded(app, dir);
    }
    let sort = sort_spec(app);
    let fresh = match &app.gallery_rows {
        Some((cached_dir, epoch, locale, cached_sort, _)) => {
            Some(cached_dir.as_path()) == dir.as_deref()
                && *epoch == app.scan_epoch
                && *locale == aimio_i18n::locale()
                && *cached_sort == sort
        }
        None => false,
    };
    if fresh {
        return app
            .gallery_rows
            .take()
            .map(|(_, _, _, _, rows)| rows)
            .unwrap_or_default();
    }
    let rows = crate::gallery::data::rows_for_listing(app).unwrap_or_default();
    store_rows(app, rows);
    app.gallery_rows
        .take()
        .map(|(_, _, _, _, rows)| rows)
        .unwrap_or_default()
}

/// 帧首收割缩略图按当前目录按需加载（Q-158）。
///
/// 转场播放期间暂停：实时页缩略内容此时也只画骨架，转场结束再按需加载/淡入；
/// 避免动画每帧重绘整页矢量缩略图掉帧，也避免后台解析与转场抢 CPU。
pub(crate) fn poll_rebuild(app: &mut App, ui: &mut cpui::Ui<'_>) {
    if app.transition.running.is_some() {
        return;
    }
    crate::gallery::folder_summary::poll(app, ui);
    crate::gallery::thumb::prefetch::poll(app, ui);
}

#[cfg(test)]
mod tests {
    #[test]
    fn empty_gallery_keeps_its_card_cache_between_frames() {
        let root = std::env::temp_dir().join(format!(
            "aimio-empty-gallery-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).expect("temp dir");
        let mut harness = cpui_test::Harness::with(
            cpui_test::Setup::new().size(900, 700),
            crate::boot::offscreen("gallery", Some(root.clone()), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.settle();
        harness.frame();
        assert!(
            harness.app.gallery_cards.is_some(),
            "empty directory cards must stay cached between frames (audit 20.7)"
        );
        std::fs::remove_dir_all(&root).ok();
    }
}
