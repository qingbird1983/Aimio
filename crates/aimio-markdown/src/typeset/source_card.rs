//! 源码卡静态内容缓存与纵向平移辅助（动画帧只裁剪/平移缓存结果，不重排/重高亮）。

use std::collections::HashMap;
use std::hash::Hash;

use super::layout::{BuiltBlock, Ctx};
use super::types::{BlockUiState, Item};

/// 源码卡静态内容缓存（按内容/宽度/样式键）。
#[derive(Default)]
pub(super) struct SourceCardCache {
    pub(super) entries: HashMap<u64, CachedSourceCard>,
}

impl SourceCardCache {
    pub(super) fn clear(&mut self) {
        self.entries.clear();
    }
}

#[derive(Clone)]
pub(super) struct CachedSourceCard {
    pub(super) temp: BuiltBlock,
    pub(super) full_h: f32,
    pub(super) btn_top: f32,
}

pub(super) fn perf_key_tail(
    ctx: &Ctx<'_>,
    ui: &BlockUiState,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    ctx.options.mark_visibility.hash(hasher);
    if let Some(caret) = &ui.caret {
        caret.block.hash(hasher);
        caret.offset.hash(hasher);
    }
}

pub(super) fn shift_item_y(item: &mut Item, delta: f32) {
    if delta == 0.0 {
        return;
    }
    match item {
        Item::Text { baseline_y, .. } => *baseline_y += delta,
        Item::Fill { rect, .. }
        | Item::FillCorners { rect, .. }
        | Item::Border { rect, .. }
        | Item::Link { rect, .. }
        | Item::Image { rect, .. }
        | Item::Task { rect, .. }
        | Item::Checkbox { rect, .. }
        | Item::Icon { rect, .. }
        | Item::NativeIcon { rect, .. }
        | Item::Label { rect, .. }
        | Item::A11yImage { rect, .. }
        | Item::Action { rect, .. } => rect.y += delta,
        Item::Math {
            baseline_y, rect, ..
        } => {
            *baseline_y += delta;
            rect.y += delta;
        }
        Item::Mermaid { y, .. } => *y += delta,
        Item::Ring { center, .. } => center.1 += delta,
    }
}
