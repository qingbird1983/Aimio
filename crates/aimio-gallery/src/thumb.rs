//! 缩略图预算与任务选择纯逻辑（Q-158/Q-166）。

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use crate::index::Card;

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

/// 返回 `[first_row, end_row)` 行内卡片对应的缩略路径（文件夹卡取前纸、文档卡取自身），
/// 行内按列序，去重并共用预算（超出停在骨架）。
fn row_tasks(cards: &[Card], cols: usize, first_row: usize, end_row: usize) -> Vec<PathBuf> {
    if cols == 0 || cards.is_empty() || end_row <= first_row {
        return Vec::new();
    }
    let estimate = estimate_doc_bytes(PREFIX_BYTES);
    let start = first_row.saturating_mul(cols).min(cards.len());
    let end = end_row.saturating_mul(cols).min(cards.len());
    let mut tasks: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut bytes = 0usize;
    for card in &cards[start..end] {
        let path = if card.dir {
            let Some(front) = card.front.as_ref() else {
                continue;
            };
            front.path.clone()
        } else {
            card.path.clone()
        };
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

/// 视口窗口内的缩略加载任务：可见行（`first_row` 起 `visible_rows` 行）+ 向下预加载一行；
/// 只加载窗口内卡片，窗口外不加载/不计算（[规范 12]）。
pub fn thumb_tasks_in_rows(
    cards: &[Card],
    cols: usize,
    first_row: usize,
    visible_rows: usize,
) -> Vec<PathBuf> {
    if visible_rows == 0 {
        return Vec::new();
    }
    let end_row = first_row.saturating_add(visible_rows).saturating_add(1);
    row_tasks(cards, cols, first_row, end_row)
}

/// 缩略缓存保留缓冲（Q-211 内存回收）：加载窗口 + 上方一行已加载缓冲；
/// 滚动后只回收缓冲外的旧行（离当前页最远先回收），避免页面附近缩略抖动。
/// 注意：这里只用来说明“哪些已加载缓存可保留”，不用于新增加载（加载仍以
/// [`thumb_tasks_in_rows`] 为界）。
pub fn thumb_keep_tasks_in_rows(
    cards: &[Card],
    cols: usize,
    first_row: usize,
    visible_rows: usize,
) -> Vec<PathBuf> {
    if visible_rows == 0 {
        return Vec::new();
    }
    let end_row = first_row.saturating_add(visible_rows).saturating_add(1);
    row_tasks(cards, cols, first_row.saturating_sub(1), end_row)
}

/// 加载窗口（可见行 + 向下预加载一行）内文件夹卡的路径（有序去重）；
/// 仅供可见文件夹卡按需补摘要，不代表遍历整个目录。
pub fn folder_paths_in_rows(
    cards: &[Card],
    cols: usize,
    first_row: usize,
    visible_rows: usize,
) -> Vec<PathBuf> {
    if cols == 0 || visible_rows == 0 || cards.is_empty() {
        return Vec::new();
    }
    let end_row = first_row.saturating_add(visible_rows).saturating_add(1);
    let start = first_row.saturating_mul(cols).min(cards.len());
    let end = end_row.saturating_mul(cols).min(cards.len());
    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    for card in &cards[start..end] {
        if card.dir && seen.insert(card.path.clone()) {
            paths.push(card.path.clone());
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::FolderDoc;

    fn doc_card(name: &str) -> Card {
        Card {
            path: PathBuf::from(format!("{name}.md")),
            dir: false,
            name: name.to_owned(),
            count_label: String::new(),
            front: None,
            layers: 0,
        }
    }

    fn folder_card(name: &str, front: Option<&str>) -> Card {
        Card {
            path: PathBuf::from(name),
            dir: true,
            name: name.to_owned(),
            count_label: String::new(),
            front: front.map(|front| FolderDoc {
                path: PathBuf::from(format!("{name}/{front}.md")),
                title: front.to_owned(),
            }),
            layers: 1,
        }
    }

    #[test]
    fn viewport_tasks_cover_visible_rows_and_one_preload_row_only() {
        // 3 列 × 4 行：第 0..2 行可见 + 第 2 行向下预加载一行；第 3 行不加载。
        let cards = vec![
            folder_card("f0", Some("front")),
            doc_card("a"),
            doc_card("b"), // row 0
            doc_card("c"),
            folder_card("empty", None),
            doc_card("d"), // row 1
            doc_card("e"),
            doc_card("f"),
            doc_card("g"), // row 2 (preload row)
            doc_card("h"),
            doc_card("i"),
            doc_card("j"), // row 3: outside window
        ];
        let tasks = thumb_tasks_in_rows(&cards, 3, 0, 2);
        assert_eq!(
            tasks,
            vec![
                PathBuf::from("f0/front.md"),
                PathBuf::from("a.md"),
                PathBuf::from("b.md"),
                PathBuf::from("c.md"),
                PathBuf::from("d.md"),
                PathBuf::from("e.md"),
                PathBuf::from("f.md"),
                PathBuf::from("g.md"),
            ],
            "visible rows + one below; empty folder and far rows skipped"
        );
        let far = tasks.iter().any(|p| {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            matches!(name, "h.md" | "i.md" | "j.md")
        });
        assert!(!far, "rows below the preload row must not be loaded");

        // 从第二行开始可见：只含第 2、3 行（+ 无下一行）。
        let scrolled = thumb_tasks_in_rows(&cards, 3, 2, 2);
        assert_eq!(
            scrolled,
            vec![
                PathBuf::from("e.md"),
                PathBuf::from("f.md"),
                PathBuf::from("g.md"),
                PathBuf::from("h.md"),
                PathBuf::from("i.md"),
                PathBuf::from("j.md"),
            ]
        );
    }

    #[test]
    fn keep_tasks_add_one_loaded_row_above_the_load_window() {
        let cards: Vec<Card> = (0..18)
            .map(|index| doc_card(&format!("c{index}")))
            .collect();
        // 可见第 3 行 1 行：加载第 3、4 行（含向下预加载）；保留第 2、3、4 行（上方一行缓冲）。
        let load = thumb_tasks_in_rows(&cards, 3, 3, 1);
        let keep = thumb_keep_tasks_in_rows(&cards, 3, 3, 1);
        assert_eq!(
            load,
            vec![
                PathBuf::from("c9.md"),
                PathBuf::from("c10.md"),
                PathBuf::from("c11.md"),
                PathBuf::from("c12.md"),
                PathBuf::from("c13.md"),
                PathBuf::from("c14.md"),
            ]
        );
        assert!(keep.contains(&PathBuf::from("c6.md")));
        assert!(keep.contains(&PathBuf::from("c8.md")));
        assert!(
            !keep.contains(&PathBuf::from("c5.md")),
            "rows beyond the one-row buffer are reclaimable"
        );
        assert!(
            !load.contains(&PathBuf::from("c6.md")),
            "keep buffer must not widen the load window"
        );
    }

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
