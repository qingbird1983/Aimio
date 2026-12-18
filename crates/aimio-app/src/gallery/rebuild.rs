//! 宫格卡片缓存 + 缩略图按当前目录按需加载的帧首入口。
//!
//! 卡片数据全部派生自可见扫描树（纯内存、无 I/O），按 `(目录, scan_epoch, 语言)`
//! 缓存、键变时同步重建——不再有 1s 定时刷新/退避/后台线程（审计 20·7：旧实现的
//! `built_at` 每帧被 `store_cards` 续命导致那套机制永远不触发，而卡片已是纯内存派生）。

use crate::app::App;
use crate::gallery::data::{Card, card_data, current_dir, entries_for, store_cards};

/// 取当前目录的卡片：键命中直接复用缓存，否则同步重建并写回。
pub(crate) fn cards_for(app: &mut App) -> Vec<Card> {
    crate::workspace::filter::ensure_visible(app);
    let dir = current_dir(app);
    let fresh = match &app.gallery_cards {
        Some((cached_dir, epoch, locale, _)) => {
            Some(cached_dir.as_path()) == dir.as_deref()
                && *epoch == app.scan_epoch
                && *locale == aimio_i18n::locale()
        }
        None => false,
    };
    if fresh {
        return app
            .gallery_cards
            .take()
            .map(|(_, _, _, cards)| cards)
            .unwrap_or_default();
    }
    let cards: Vec<Card> = entries_for(app).iter().map(card_data).collect();
    store_cards(app, cards);
    app.gallery_cards
        .take()
        .map(|(_, _, _, cards)| cards)
        .unwrap_or_default()
}

/// 帧首收割缩略图按当前目录按需加载（Q-158）。
pub(crate) fn poll_rebuild(app: &mut App, ui: &mut cpui::Ui<'_>) {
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
        harness.settle();
        harness.frame();
        assert!(
            harness.app.gallery_cards.is_some(),
            "empty directory cards must stay cached between frames (audit 20.7)"
        );
        std::fs::remove_dir_all(&root).ok();
    }
}
