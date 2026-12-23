//! 窗口化翻译纯逻辑：可见范围换算到源块范围、窗口目标选择、自动续译门控。

use std::collections::HashSet;
use std::ops::Range;

use crate::cache::TranslationCache;
use crate::plan::plan;
use crate::unit::TranslationUnit;

/// 是否自动续译当前窗口(停止、失败或取消后暂停,等用户显式动作)。
pub fn should_pump_window(
    translation_on: bool,
    running: bool,
    units_ready: bool,
    has_failures: bool,
    cancelled: bool,
) -> bool {
    translation_on && !running && units_ready && !has_failures && !cancelled
}

/// 可见渲染块范围 → 顶层块范围(前后各预取一块)。
///
/// 原版预取按块列表与渲染块一一对应;这里按比例缩放,1:1 时等价。
pub fn visible_source_blocks(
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
        // 没有滚动信息(刚打开 / 刚进入译文):按首屏若干块起步。
        _ => (0, 8.min(source_total)),
    };
    lo.min(hi)..hi
}

/// 选定窗口范围内未命中的可译单元(按内容键去重,同轮不重复请求)。
pub fn select_window_targets(
    units: &[TranslationUnit],
    cache: &TranslationCache,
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

/// 翻译目标:`Some(keys)` 只取这些单元(重试失败段/翻译指定段),
/// `None` 取全部尚未译的代码单元(原文改动的失效 key 自然不在其中)。
pub fn translation_targets(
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
        assert_eq!(visible_source_blocks(200, 100, Some(&(100..110))), 49..56);
    }

    #[test]
    fn source_window_falls_back_to_the_first_blocks() {
        assert_eq!(visible_source_blocks(0, 100, None), 0..8);
        assert_eq!(visible_source_blocks(10, 3, None), 0..3);
        assert_eq!(visible_source_blocks(10, 0, None), 0..0);
    }

    #[test]
    fn cancelled_translation_does_not_auto_pump() {
        assert!(!should_pump_window(true, false, true, false, true));
        assert!(should_pump_window(true, false, true, false, false));
        assert!(!should_pump_window(true, true, true, false, false));
        assert!(!should_pump_window(true, false, true, true, false));
    }

    #[test]
    fn window_targets_deduplicate_identical_units() {
        let source = "Repeated.\n\nRepeated.\n";
        let doc = aimio_markdown::parse::Document::parse(source).expect("parse");
        let units = crate::split_units(&doc);
        let targets = select_window_targets(&units, &TranslationCache::new(), 0..source.len());
        assert_eq!(targets.len(), 1);
    }

    #[test]
    fn translation_targets_narrow_to_keys_or_plan_missing() {
        let source = "One.\n\nTwo.\n";
        let doc = aimio_markdown::parse::Document::parse(source).expect("parse");
        let units = crate::split_units(&doc);
        let mut cache = TranslationCache::new();
        let all = translation_targets(&units, &cache, None);
        assert_eq!(all.len(), units.len());
        let key = units[0].key().to_owned();
        cache.insert(&key, "一");
        let narrowed = translation_targets(&units, &cache, Some(std::slice::from_ref(&key)));
        assert_eq!(narrowed.len(), 1);
        let missing = translation_targets(&units, &cache, None);
        assert_eq!(missing.len(), units.len() - 1);
        assert_eq!(
            translation_targets(&units, &cache, Some(&["stale".into()])).len(),
            0
        );
    }
}
