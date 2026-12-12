//! 按块序提交缓冲（Q-068 翻译并发）：N 路并发乱序完成后，只有序号连续的前缀才放行。
//!
//! 回填（写缓存、刷新视图、进度计数）必须按文档块序进行——译文视图假设「已回填的段
//! 是文档前缀」，进度「已译 N 段」也只在按序计数时与缓存条数一致。并发 worker 各自
//! 完成后把结果交给 [`OrderedCommitter`]，由它决定哪些结果可以落账。

use std::collections::BTreeMap;

/// 乱序完成 → 按序提交的缓冲区。
///
/// worker 完成一段就调 [`push`](Self::push)；返回值是因这次到达**新解锁**的连续前缀
/// （序号升序），调用方只对返回值执行回填，观察顺序即与文档块序一致。取消或换文档时
/// 直接丢弃整个缓冲：未解锁的结果不落账，语义与「保留已译 N 段」一致。
pub struct OrderedCommitter<T> {
    next: usize,
    slots: BTreeMap<usize, T>,
}

impl<T> Default for OrderedCommitter<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> OrderedCommitter<T> {
    /// 从序号 0 起等待结果。
    pub fn new() -> Self {
        Self {
            next: 0,
            slots: BTreeMap::new(),
        }
    }

    /// 存入序号 `index` 的结果；返回新解锁的连续前缀（升序），可能为空。
    pub fn push(&mut self, index: usize, item: T) -> Vec<(usize, T)> {
        self.slots.insert(index, item);
        let mut ready = Vec::new();
        while let Some(item) = self.slots.remove(&self.next) {
            ready.push((self.next, item));
            self.next += 1;
        }
        ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_order_results_are_released_in_block_order() {
        let mut committer = OrderedCommitter::new();
        assert!(committer.push(2, "丙").is_empty());
        assert_eq!(committer.push(0, "甲"), vec![(0, "甲")]);
        // 1 到位后，2 随之前缀一起解锁。
        assert_eq!(committer.push(1, "乙"), vec![(1, "乙"), (2, "丙")]);
    }

    #[test]
    fn gap_blocks_everything_beyond_it() {
        let mut committer = OrderedCommitter::new();
        assert!(committer.push(1, "乙").is_empty());
        assert!(committer.push(3, "丁").is_empty());
        // 0 到位只解锁 0、1；2 仍是缺口，3 继续压着。
        assert_eq!(committer.push(0, "甲"), vec![(0, "甲"), (1, "乙")]);
        assert_eq!(committer.push(2, "丙"), vec![(2, "丙"), (3, "丁")]);
    }

    #[test]
    fn first_arrival_starts_the_prefix() {
        let mut committer = OrderedCommitter::new();
        assert_eq!(committer.push(0, "甲"), vec![(0, "甲")]);
    }
}
