//! 窗口化翻译：可见块 → 顶层块窗口 → 只译窗口内段落。
//!
//! 原文预览与译文列表的 `item_count()` 都等于 Markdown 顶层块数（译文列表就是按顶层块
//! 建的），所以窗口按顶层块索引直接映射；可见位置用 400ms 轮询。

use std::collections::HashSet;
use std::ops::Range;
use std::time::Duration;

use aimio_i18n::{Text, tr};
use aimio_translate::{CancelToken, TranslationUnit};
use gpui_kit::gpui::Context;

use crate::app::App;
use crate::document::Document;
use crate::panes::Layout;

impl App {
    /// 取消进行中的翻译（顶栏停止按钮与快捷键 `Ctrl+T` 共用）。
    pub(crate) fn cancel_translation(&mut self, cx: &mut Context<Self>) {
        self.cancel.cancel();
        self.message = Some(tr(self.locale, Text::Cancelling).to_owned());
        cx.notify();
    }

    /// 顶栏「翻译」开关 / 快捷键 `Ctrl+T`：运行中则中断；已开启回原文；
    /// 未开启则在有右栏且已加载文档时进入译文并按**当前窗口**翻译。
    pub(crate) fn toggle_translation(&mut self, cx: &mut Context<Self>) {
        if self.running {
            self.cancel_translation(cx);
            return;
        }
        if self.layout == Layout::Source {
            return;
        }
        if self.translation_on {
            self.translation_on = false;
            self.scroll_watch = None;
            self.sync_visible_pane(cx);
            cx.notify();
            return;
        }
        if !matches!(self.document, Document::Loaded { .. }) {
            return;
        }
        if self.provider.is_none() {
            self.message = Some(tr(self.locale, Text::TranslateNeedsProvider).to_owned());
            cx.notify();
            return;
        }
        self.cancel = CancelToken::new();
        self.translation_on = true;
        self.visible_blocks = None;
        self.sync_visible_pane(cx);
        self.start_scroll_watch(cx);
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            cx.notify();
            return;
        }
        let targets = self.window_targets(cx);
        if targets.is_empty() {
            self.message = Some(tr(self.locale, Text::NothingToTranslate).to_owned());
            cx.notify();
            return;
        }
        self.spawn_translation(targets, cx);
    }

    /// 滚动 / 一批译完后：窗口内还有未译段就继续，否则暂停。
    pub(crate) fn pump_window_translation(&mut self, cx: &mut Context<Self>) {
        // 失败段不自动重试（Q-023 决策）：等用户点「重试失败段」或重新点翻译。
        if !should_pump_window(
            self.translation_on,
            self.running,
            self.units_ready,
            !self.failures.is_empty(),
            self.cancel.is_cancelled(),
        ) {
            return;
        }
        let targets = self.window_targets(cx);
        if !targets.is_empty() {
            self.spawn_translation(targets, cx);
        }
    }

    /// 窗口内的未译单元：按当前视图的可见块换算到顶层块，再取覆盖的单元，前后各预取一块。
    pub(crate) fn window_targets(&self, cx: &Context<Self>) -> Vec<TranslationUnit> {
        let source_total = self.block_ranges.len();
        if source_total == 0 {
            return Vec::new();
        }
        let (render_total, visible) = if self.translation_on {
            (
                self.translation.list.item_count(),
                self.visible_blocks.clone(),
            )
        } else {
            let list = self.preview_state.read(cx).list_state();
            (list.item_count(), self.visible_blocks.clone())
        };
        let blocks = visible_source_blocks(render_total, source_total, visible.as_ref());
        if blocks.is_empty() {
            return Vec::new();
        }
        let span = self.block_ranges[blocks.start].start..self.block_ranges[blocks.end - 1].end;
        select_window_targets(&self.units, &self.cache, span)
    }

    /// 进入译文后启动滚动轮询：每 400ms 读当前视图的可见块，变化就调度窗口翻译。
    ///
    /// `TextView` 的滚轮事件不经过 `ListState::set_scroll_handler`（实测不回调），
    /// 轮询 `logical_scroll_top()` 是唯一稳定的可见位置来源。
    fn start_scroll_watch(&mut self, cx: &mut Context<Self>) {
        self.scroll_watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
                let keep = this
                    .update(cx, |this, cx| {
                        if !this.translation_on {
                            return false;
                        }
                        this.refresh_visible_window(cx);
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        }));
    }

    fn refresh_visible_window(&mut self, cx: &mut Context<Self>) {
        let (top, total) = if self.translation_on {
            let list = &self.translation.list;
            (list.logical_scroll_top().item_ix, list.item_count())
        } else {
            let list = self.preview_state.read(cx).list_state();
            (list.logical_scroll_top().item_ix, list.item_count())
        };
        if total == 0 {
            return;
        }
        let end = (top + 8).min(total);
        let visible = top..end;
        if self.visible_blocks.as_ref() == Some(&visible) {
            return;
        }
        self.visible_blocks = Some(visible);
        self.pump_window_translation(cx);
    }
}

/// 选出窗口范围内未命中缓存的待译单元（按内容键去重，同段不重复送译）。
fn select_window_targets(
    units: &[TranslationUnit],
    cache: &aimio_translate::TranslationCache,
    span: Range<usize>,
) -> Vec<TranslationUnit> {
    let mut seen = HashSet::new();
    units
        .iter()
        .filter(|unit| {
            unit.is_translatable()
                && cache.get(unit.key()).is_none()
                && span.contains(&unit.range().start)
                && seen.insert(unit.key())
        })
        .cloned()
        .collect()
}

/// 是否允许自动续译当前窗口（停止或有失败段时必须暂停，等用户显式重开）。
fn should_pump_window(
    translation_on: bool,
    running: bool,
    units_ready: bool,
    has_failures: bool,
    cancelled: bool,
) -> bool {
    translation_on && !running && units_ready && !has_failures && !cancelled
}

/// 可见渲染块范围 → 顶层块范围（含前后各一块预取）。
///
/// 原文预览与译文列表的渲染块都与顶层块一一对应，比例通常是 1:1；这里保留比例换算
/// 作为总数不一致时的兜底，预取一块覆盖误差。
fn visible_source_blocks(
    render_total: usize,
    source_total: usize,
    visible: Option<&Range<usize>>,
) -> Range<usize> {
    if source_total == 0 {
        return 0..0;
    }
    let (lo, hi) = match visible {
        Some(range) if render_total > 0 => {
            let start = range.start.min(render_total) * source_total / render_total;
            let end = range.end.min(render_total) * source_total / render_total;
            (start.saturating_sub(1), (end + 1).min(source_total))
        }
        // 还没有滚动事件（刚打开 / 刚进入译文）：按首屏若干块起步。
        _ => (0, 8.min(source_total)),
    };
    lo.min(hi)..hi
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_window_is_identity_for_source_view() {
        assert_eq!(visible_source_blocks(10, 10, Some(&(0..3))), 0..4);
        assert_eq!(visible_source_blocks(10, 10, Some(&(5..7))), 4..8);
    }

    #[test]
    fn source_window_scales_for_translated_view() {
        // 渲染块是源块的两倍：可见 100..110 → 源 50..56（含预取 49..56）。
        assert_eq!(visible_source_blocks(200, 100, Some(&(100..110))), 49..56);
    }

    #[test]
    fn source_window_falls_back_to_the_first_blocks() {
        assert_eq!(visible_source_blocks(0, 100, None), 0..8);
        assert_eq!(visible_source_blocks(10, 3, None), 0..3);
    }

    #[test]
    fn cancelled_translation_does_not_auto_pump() {
        assert!(!should_pump_window(true, false, true, false, true));
        assert!(should_pump_window(true, false, true, false, false));
    }

    #[test]
    fn window_targets_deduplicates_identical_units() {
        let source = "Repeated.\n\nRepeated.\n";
        let doc = aimio_md::Document::parse(source).expect("parse");
        let units = aimio_translate::split_units(&doc);
        let targets = select_window_targets(
            &units,
            &aimio_translate::TranslationCache::new(),
            0..source.len(),
        );
        assert_eq!(targets.len(), 1);
    }
}
