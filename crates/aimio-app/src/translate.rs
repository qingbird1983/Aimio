//! 翻译控制：单元重建、目标选取与会话入口（并发执行在 `translate_run.rs`，导出在 `translate_export.rs`）。

use std::collections::HashSet;
use std::ops::Range;

use aimio_i18n::{Text, tr};
use aimio_md::Document;
use aimio_translate::{TranslationCache, TranslationUnit, plan, split_units};
use gpui_kit::gpui::Context;

use crate::app::App;

/// 翻译目标：`Some(keys)` 只取这些单元（「翻译此段」/「重试失败段」），
/// `None` 取全部缓存未命中的待译单元。原文改动后失效的 key 自然被过滤掉。
fn translation_targets(
    units: &[TranslationUnit],
    cache: &TranslationCache,
    only_keys: Option<&[String]>,
) -> Vec<TranslationUnit> {
    match only_keys {
        Some(keys) => {
            let mut seen = HashSet::new();
            units
                .iter()
                .filter(|unit| {
                    unit.is_translatable()
                        && keys.iter().any(|key| key == unit.key())
                        && seen.insert(unit.key())
                })
                .cloned()
                .collect()
        }
        None => {
            let round = plan(units, cache);
            round
                .missing
                .iter()
                .map(|index| units[*index].clone())
                .collect()
        }
    }
}

/// 解析原文并切成翻译单元、收集大纲与顶层块范围；解析失败时都为空。
pub(crate) fn parse_units(
    source: &str,
) -> (
    Vec<TranslationUnit>,
    Vec<aimio_md::Heading>,
    Vec<Range<usize>>,
) {
    match Document::parse(source) {
        Ok(doc) => (
            split_units(&doc),
            aimio_md::outline(&doc),
            doc.blocks().iter().map(|block| block.range()).collect(),
        ),
        Err(_) => (Vec::new(), Vec::new(), Vec::new()),
    }
}

impl App {
    /// 编辑器内容稳定后调用：更新原文、在后台重算翻译单元、同步可见的那一侧视图。
    pub(crate) fn apply_source(&mut self, source: String, cx: &mut Context<Self>) {
        // 编辑器的 observe 也会因选区、焦点变化触发；内容没变就什么都不做，
        // 否则会顺手清掉刚设置的翻译提示。
        if source == self.source {
            return;
        }
        self.source = source;
        // 原文变了，上一轮的翻译结论（"已全部命中缓存"等）不再成立。
        self.message = None;
        self.reparse_units(cx);
        self.sync_visible_pane(cx);
        cx.notify();
    }

    /// 在后台重算翻译单元；序号对不上的结果直接丢弃（解析期间原文又变了）。
    ///
    /// 整篇解析在 10 万字文档上约 138ms，必须离开 UI 线程（Q-010）。
    pub(crate) fn reparse_units(&mut self, cx: &mut Context<Self>) {
        self.units_generation += 1;
        self.units_ready = false;
        let generation = self.units_generation;
        let text = self.source.clone();
        cx.spawn(async move |this, cx| {
            let (units, outline, blocks) = cx
                .background_executor()
                .spawn(async move { parse_units(&text) })
                .await;
            this.update(cx, |this, cx| {
                // 解析期间原文又变了：这份结果已经过期，丢弃（更新的任务会接手）。
                if this.units_generation != generation {
                    return;
                }
                this.units = units;
                this.outline = outline;
                this.block_ranges = blocks;
                this.units_ready = true;
                this.outline_list.invalidate();
                this.sync_visible_pane(cx);
            })
            .ok();
        })
        .detach();
    }

    /// 按译文开关同步右栏：开启时画译文，关闭时画原文预览；隐藏的一侧不刷新。
    pub(crate) fn sync_visible_pane(&mut self, cx: &mut Context<Self>) {
        self.outline_list.invalidate();
        if self.translation_on {
            self.refresh_view(cx);
        } else {
            self.preview_state
                .update(cx, |state, cx| state.set_text(&self.source, cx));
        }
        // 布局 / 文档 / 翻译开关都经过这里：分屏时顺手把滚动同步轮询拉起来（Q-069）。
        self.ensure_scroll_sync(cx);
    }

    /// 重试失败段：只重译顶栏列出的失败单元，不扩散到其它未译段。
    ///
    /// 原文在失败后又被编辑时，旧 key 可能已不在 units 里——`start_translation`
    /// 按 key 过滤，找不到的直接跳过。
    pub(crate) fn retry_failed(&mut self, cx: &mut Context<Self>) {
        if self.running || self.failures.is_empty() {
            return;
        }
        let keys: Vec<String> = self.failures.iter().map(|(key, _)| key.clone()).collect();
        self.start_translation(Some(keys), cx);
    }

    /// 开始翻译：`Some(keys)` 只译这些段（「翻译此段」/「重试失败段」）；
    /// `None` 按当前窗口取未译段（窗口化翻译）。
    ///
    /// 网络调用在后台执行器里跑（同步 provider，见 `translate_run.rs` 的并发调度），
    /// 结果按块序回到 UI 线程写缓存并刷新视图。
    pub(crate) fn start_translation(
        &mut self,
        only_keys: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        if self.running {
            return;
        }
        if !self.units_ready {
            self.message = Some(tr(self.locale, Text::Parsing).to_owned());
            cx.notify();
            return;
        }
        let targets = match only_keys {
            Some(keys) => translation_targets(&self.units, &self.cache, Some(&keys)),
            None => self.window_targets(cx),
        };
        self.spawn_translation(targets, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(source: &str) -> Vec<TranslationUnit> {
        split_units(&Document::parse(source).expect("parse"))
    }

    #[test]
    fn only_keys_narrow_targets_to_matching_units() {
        let units = units("# 标题\n\n第一段。\n\n```\ncode\n```\n\n第二段。\n");
        let second = units
            .iter()
            .find(|unit| unit.source().contains("第二段"))
            .expect("second paragraph");
        let targets = translation_targets(
            &units,
            &TranslationCache::new(),
            Some(&[second.key().to_owned()]),
        );
        assert_eq!(targets.len(), 1);
        assert!(targets[0].source().contains("第二段"));
    }

    #[test]
    fn stale_keys_are_skipped_not_substituted() {
        let units = units("第一段。\n");
        let targets = translation_targets(
            &units,
            &TranslationCache::new(),
            Some(&["not-a-real-key".to_owned()]),
        );
        assert!(targets.is_empty());
    }

    #[test]
    fn only_keys_deduplicates_identical_units() {
        let units = units("Same line.\n\nSame line.\n");
        assert_eq!(units.len(), 2);
        let key = units[0].key().to_owned();
        let targets = translation_targets(&units, &TranslationCache::new(), Some(&[key]));
        assert_eq!(targets.len(), 1);
    }
}
