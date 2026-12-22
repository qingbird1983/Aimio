//! 缩略图预算与任务选择纯逻辑（Q-158/Q-166）。

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

/// 当前目录缓存条数上限（单目录直接子项；超出部分停在骨架）。
pub const MAX_DOCS: usize = 128;
/// 当前目录缓存估算字节上限；任务队列与缓存共用同一预算。
pub const MAX_BYTES: usize = 12 * 1024 * 1024;
/// 缩略只解析文档前缀：页首一屏排版内容远小于此，避免长文档冷启动整篇解析。
pub const PREFIX_BYTES: usize = 64 * 1024;
/// 单篇估算固定开销（AST/脚注/路径等）。
pub const DOC_FIXED_BYTES: usize = 2048;
/// 源码到缩略缓存（RichDoc + 排版缓存）的实测膨胀系数（Q-166）。
pub const DOC_ESTIMATE_FACTOR: usize = 8;
/// 就绪后的交叉淡化时长（Q-158）。
pub const REVEAL: Duration = Duration::from_millis(180);

/// 按源码字节数估算缩略缓存占用（任务列表最坏估算与落库计费共用同一口径）。
pub fn estimate_doc_bytes(source_len: usize) -> usize {
    source_len
        .saturating_mul(DOC_ESTIMATE_FACTOR)
        .saturating_add(DOC_FIXED_BYTES)
}

/// 当前目录缩略任务：根文档（当前排序）→ 文件卡前纸（当前排序）；只取直接子项；
/// 预算（条数 `MAX_DOCS` / 估算字节 `MAX_BYTES`）内截断，超出停在固定骨架。
pub fn plan_tasks(
    root_docs: impl IntoIterator<Item = PathBuf>,
    folder_fronts: impl IntoIterator<Item = PathBuf>,
) -> Vec<PathBuf> {
    let estimate = estimate_doc_bytes(PREFIX_BYTES);
    let mut tasks: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut bytes = 0usize;
    for path in root_docs.into_iter().chain(folder_fronts) {
        if tasks.len() >= MAX_DOCS {
            break;
        }
        if !seen.insert(path.clone()) {
            continue;
        }
        if bytes.saturating_add(estimate) > MAX_BYTES && !tasks.is_empty() {
            break;
        }
        bytes = bytes.saturating_add(estimate);
        tasks.push(path);
    }
    tasks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_uses_fixed_factor_and_overhead() {
        assert_eq!(estimate_doc_bytes(0), DOC_FIXED_BYTES);
        assert_eq!(
            estimate_doc_bytes(10),
            10 * DOC_ESTIMATE_FACTOR + DOC_FIXED_BYTES
        );
    }

    #[test]
    fn plan_tasks_dedupes_and_stops_at_doc_budget() {
        let roots = vec![PathBuf::from("a.md"), PathBuf::from("a.md")];
        let fronts = vec![PathBuf::from("f.md"), PathBuf::from("a.md")];
        let tasks = plan_tasks(roots, fronts);
        assert_eq!(tasks, vec![PathBuf::from("a.md"), PathBuf::from("f.md")]);

        let many: Vec<PathBuf> = (0..MAX_DOCS + 10)
            .map(|i| PathBuf::from(format!("{i}.md")))
            .collect();
        let tasks = plan_tasks(many, Vec::new());
        let byte_cap = (MAX_BYTES / estimate_doc_bytes(PREFIX_BYTES)).max(1);
        assert!(tasks.len() <= MAX_DOCS);
        assert!(tasks.len() <= byte_cap.max(1), "byte budget caps task list");
    }
}
