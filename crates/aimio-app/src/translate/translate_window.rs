//! 窗口化翻译:可见块 → 顶层块窗口 → 只译窗口内段落(ADR-0005 口径)。
//!
//! 滚动位置轮询从 gpui 定时器改为 **request_repaint_after(400ms) 节拍 + 每帧读视图的
//! 可见块**:译文视图每帧把 `ui.list` 的可见行写入 `App.visible_blocks`,滚到哪就续译到哪
//! (`App::poll_scroll_window`)。没有滚动信息(刚进入)时按首屏若干块起步。

use aimio_i18n::t;
use std::collections::HashSet;
use std::ops::Range;
use std::time::Duration;

use aimio_translate::{CancelToken, TranslationUnit};

use crate::app::App;
use crate::app::Layout;
use crate::workspace::document::Document;

/// 滚动轮询节拍(400ms;原版 SCROLL_WATCH 口径)。
const SCROLL_WATCH: Duration = Duration::from_millis(400);

impl App {
    /// 取消进行中的翻译(顶栏停止按钮与快捷键 Ctrl+T 共用)。
    pub(crate) fn cancel_translation(&mut self) {
        self.cancel.cancel();
        // UI 立即收尾并解冻编辑器；阻塞在读上的旧 worker 返回后事件通道已丢弃，结果不会落地。
        if self.running {
            self.finish_translation(0.0);
        } else {
            self.message = Some(t!("commands-cancelling").to_string());
        }
    }

    /// 更多菜单里的「译文 / 对照」:点已勾选的模式回原文,否则切入该模式。
    /// 源码布局没有译文区域,与菜单冻结/快捷键口径一致直接忽略。
    pub(crate) fn set_translation_view(&mut self, side: bool, ui: &mut cpui::Ui<'_>) {
        if self.layout == Layout::Source {
            return;
        }
        if self.is_editing_page() {
            self.message = Some(t!("richtext-translation-disabled").to_string());
            return;
        }
        if self.translation_on && self.translation_side_by_side == side {
            self.translation_on = false;
            self.visible_blocks = None;
            self.scroll_jump = None;
            self.jump_row = None;
            return;
        }
        let was_on = self.translation_on;
        self.translation_side_by_side = side;
        self.scroll_jump = None;
        self.jump_row = None;
        if was_on {
            // 对照 / 仅译文换了渲染模式:行数据要按新模式重建。
            self.rebuild_translation_rows();
        } else {
            self.toggle_translation(ui);
        }
    }

    /// 顶栏「翻译」开关 / 快捷键 Ctrl+T:运行中则中断;已开启回原文;
    /// 未开启则在有右栏且已加载文档时进入译文并按**当前窗口**翻译。
    pub(crate) fn toggle_translation(&mut self, ui: &mut cpui::Ui<'_>) {
        if self.running {
            self.cancel_translation();
            return;
        }
        if self.layout == Layout::Source {
            return;
        }
        if self.is_editing_page() {
            self.message = Some(t!("richtext-translation-disabled").to_string());
            return;
        }
        if self.translation_on {
            self.translation_on = false;
            self.visible_blocks = None;
            self.scroll_jump = None;
            self.jump_row = None;
            return;
        }
        if !matches!(self.document, Document::Loaded { .. }) {
            return;
        }
        if self.provider.is_none() {
            self.message = Some(t!("commands-translate-needs-provider").to_string());
            return;
        }
        self.cancel = CancelToken::new();
        self.translation_on = true;
        self.visible_blocks = None;
        self.scroll_jump = None;
        self.jump_row = None;
        // 进入译文视图先按当前缓存建行:未译段落回落原文 + 「翻译此段」,不白板等第一批。
        self.rebuild_translation_rows();
        if !self.units_ready {
            self.message = Some(t!("commands-parsing").to_string());
            return;
        }
        let targets = self.window_targets();
        if targets.is_empty() {
            self.message = Some(t!("commands-nothing-to-translate").to_string());
            return;
        }
        self.spawn_translation(targets, ui);
    }

    /// 滚动 / 一批译完后:窗口内还有未译段就继续,否则暂停。
    pub(crate) fn pump_window_translation(&mut self, ui: &mut cpui::Ui<'_>) {
        // 失败段不自动重试(Q-023 决策):等用户点「重试失败段」或重新点翻译。
        if !should_pump_window(
            self.translation_on,
            self.running,
            self.units_ready,
            !self.failures.is_empty(),
            self.cancel.is_cancelled(),
        ) {
            return;
        }
        let targets = self.window_targets();
        if !targets.is_empty() {
            self.spawn_translation(targets, ui);
        }
    }

    /// 窗口内的未译单元:按当前视图的可见块换算到顶层块,再取覆盖的单元,前后各预取一块。
    pub(crate) fn window_targets(&self) -> Vec<TranslationUnit> {
        let source_total = self.block_ranges.len();
        if source_total == 0 {
            return Vec::new();
        }
        // 渲染块总数与可见范围由 M4 的译文/预览视图写入;M3 先按顶层块 1:1 看待,
        // 没有滚动信息(刚打开 / 刚进入译文)时按首屏若干块起步——与原版一致。
        let blocks = visible_source_blocks(
            self.block_ranges.len(),
            source_total,
            self.visible_blocks.as_ref(),
        );
        if blocks.is_empty() {
            return Vec::new();
        }
        let span = self.block_ranges[blocks.start].start..self.block_ranges[blocks.end - 1].end;
        select_window_targets(&self.units, &self.cache, span)
    }

    /// 滚动轮询节拍:进入译文期间每 400ms 醒一次;可见窗口变了才续译(原版同)。
    pub(crate) fn poll_scroll_window(&mut self, ui: &mut cpui::Ui<'_>) {
        if !self.translation_on {
            return;
        }
        ui.request_repaint_after(SCROLL_WATCH);
        if self.running {
            return;
        }
        // 窗口没变就不重扫单元(每帧扫一遍 units 对长文档是白费)。
        if self.visible_blocks == self.pumped_window {
            return;
        }
        self.pumped_window = self.visible_blocks.clone();
        self.pump_window_translation(ui);
    }
}

/// 选出窗口范围内未命中缓存的待译单元(按内容键去重,同段不重复送译)。
pub(crate) fn select_window_targets(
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

/// 是否允许自动续译当前窗口(停止或有失败段时必须暂停,等用户显式重开)。
fn should_pump_window(
    translation_on: bool,
    running: bool,
    units_ready: bool,
    has_failures: bool,
    cancelled: bool,
) -> bool {
    translation_on && !running && units_ready && !has_failures && !cancelled
}

/// 可见渲染块范围 → 顶层块范围(含前后各一块预取)。
///
/// 原文预览与译文列表的渲染块都与顶层块一一对应,比例通常是 1:1;这里保留比例换算
/// 作为总数不一致时的兜底,预取一块覆盖误差。
pub(crate) fn visible_source_blocks(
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
        // 还没有滚动事件(刚打开 / 刚进入译文):按首屏若干块起步。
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
        // 渲染块是源块的两倍:可见 100..110 → 源 50..56(含预取 49..56)。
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
