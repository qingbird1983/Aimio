//! 失效判定：哪些单元命中缓存、哪些需要翻译。

use std::collections::HashSet;

use crate::cache::TranslationCache;
use crate::unit::TranslationUnit;

/// 一轮翻译计划（下标指向 `units`）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// 缓存已命中、可直接用译文的单元。
    pub hits: Vec<usize>,
    /// 缓存未命中、需要送译的单元；同一内容键只出现一次（指向首次出现的单元），
    /// 译文写回缓存后重复单元自然命中——同段不重复翻译。
    pub missing: Vec<usize>,
}

/// 对照缓存判定每个可翻译单元的处置；原样保留的单元不出现在计划里。
pub fn plan(units: &[TranslationUnit], cache: &TranslationCache) -> Plan {
    let mut plan = Plan::default();
    let mut queued: HashSet<&str> = HashSet::new();
    for (index, unit) in units.iter().enumerate() {
        if !unit.is_translatable() {
            continue;
        }
        if cache.get(unit.key()).is_some() {
            plan.hits.push(index);
        } else if queued.insert(unit.key()) {
            plan.missing.push(index);
        }
    }
    plan
}
