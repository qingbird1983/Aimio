//! quick_open 匹配/收集单测（随源码拆出守单文件体积上限）。

use super::*;
use crate::recent::RecentEntry;

fn entry(kind: QuickOpenKind, path: &str, name: &str, location: &str) -> QuickOpenEntry {
    QuickOpenEntry {
        kind,
        path: PathBuf::from(path),
        name: name.to_owned(),
        location: location.to_owned(),
    }
}

fn doc(path: &str, name: &str, location: &str) -> QuickOpenEntry {
    entry(QuickOpenKind::Document, path, name, location)
}

fn names(results: &QuickOpenResults) -> Vec<&str> {
    results
        .hits
        .iter()
        .map(|hit| hit.entry.name.as_str())
        .collect()
}

#[test]
fn blank_query_returns_nothing() {
    let entries = vec![doc(r"C:\docs\a.md", "a.md", r"C:\docs")];
    assert_eq!(search(&entries, "", 50), QuickOpenResults::default());
    assert_eq!(search(&entries, "   \t", 50), QuickOpenResults::default());
    assert_eq!(search(&entries, "a", 0), QuickOpenResults::default());
}

#[test]
fn tokens_are_anded_and_case_insensitive() {
    let entries = vec![doc(r"C:\docs\alpha.md", "Alpha.md", r"C:\Docs")];
    assert_eq!(names(&search(&entries, "ALP", 50)), ["Alpha.md"]);
    assert_eq!(names(&search(&entries, "alp docs", 50)), ["Alpha.md"]);
    assert!(search(&entries, "alp missing", 50).hits.is_empty());
    assert!(search(&entries, "zzz", 50).hits.is_empty());
}

#[test]
fn name_matches_rank_before_location_and_consecutive_before_scattered() {
    let entries = vec![
        doc(r"C:\x\notes.md", "notes.md", r"C:\x\board"),
        doc(r"C:\x\a-b-c.md", "a-b-c.md", r"C:\x"),
        doc(r"C:\x\abc.md", "abc.md", r"C:\x"),
        doc(r"C:\x\board.md", "board.md", r"C:\x\notes"),
    ];
    let hit = search(&entries, "board", 50);
    assert_eq!(&names(&hit)[..2], ["board.md", "notes.md"]);
    let hit = search(&entries, "abc", 50);
    assert_eq!(&names(&hit)[..2], ["abc.md", "a-b-c.md"]);
}

#[test]
fn multi_word_rank_prefers_higher_tier_then_scores() {
    // 查询 "ab"：ab.md 连续命中（tier 0），axb.md 分散命中（tier 1）→ 连续在前。
    let entries = vec![
        doc(r"C:\x\axb.md", "axb.md", r"C:\x"),
        doc(r"C:\x\ab.md", "ab.md", r"C:\x"),
    ];
    let hit = search(&entries, "ab", 50);
    assert_eq!(names(&hit), ["ab.md", "axb.md"]);
    // 所有词 AND：只有第一个词命中不保留。
    let hit = search(&entries, "ab zzz", 50);
    assert!(hit.hits.is_empty());
}

#[test]
fn limit_truncates_and_sets_truncated_flag() {
    let entries: Vec<QuickOpenEntry> = (0..5)
        .map(|i| {
            doc(
                &format!(r"C:\docs\match-{i}.md"),
                &format!("match-{i}.md"),
                r"C:\docs",
            )
        })
        .collect();
    let full = search(&entries, "match", 50);
    assert_eq!(full.hits.len(), 5);
    assert!(!full.truncated);
    let cut = search(&entries, "match", 2);
    assert_eq!(cut.hits.len(), 2);
    assert!(cut.truncated);
    assert_eq!(names(&cut), ["match-0.md", "match-1.md"]);
}

#[test]
fn name_ranges_are_byte_ranges_merged_and_only_for_name_hits() {
    let entries = vec![
        doc(r"C:\docs\alpha.md", "Alpha.md", r"C:\Docs"),
        doc(r"C:\docs\a-b-d.md", "a-b-d.md", r"C:\Docs"),
        doc(r"C:\docs\board.md", "board.md", r"C:\Docs"),
    ];
    // 连续命中：首 3 字节着色。
    let hit = search(&entries, "ALP", 50);
    assert_eq!(hit.hits[0].entry.name, "Alpha.md");
    assert_eq!(hit.hits[0].name_ranges, vec![0..3]);
    // 分散命中：逐字符区间（a 在 0、d 在 4）。
    let hit = search(&entries, "ad", 50);
    let row = hit
        .hits
        .iter()
        .find(|h| h.entry.name == "a-b-d.md")
        .unwrap();
    assert_eq!(row.name_ranges, vec![0..1, 4..5]);
    // 多 token 区间合并相邻：a + b → 0..2（"board.md" 中 b 在 0、a? 无；用 a-b-d 验证）。
    let hit = search(&entries, "a b", 50);
    let row = hit
        .hits
        .iter()
        .find(|h| h.entry.name == "a-b-d.md")
        .unwrap();
    assert_eq!(row.name_ranges, vec![0..1, 2..3]);
    // 只命中 location 时不标色。
    let only_path = vec![doc(r"C:\notes\readme.md", "zzz.md", r"C:\notes")];
    let hit = search(&only_path, "notes", 50);
    assert_eq!(hit.hits.len(), 1);
    assert!(hit.hits[0].name_ranges.is_empty());
}

#[test]
fn cjk_text_matches_by_character_and_maps_byte_ranges() {
    let entries = vec![doc(r"C:\docs\笔记.md", "笔记.md", r"C:\docs")];
    let hit = search(&entries, "笔记", 50);
    assert_eq!(hit.hits.len(), 1);
    assert_eq!(hit.hits[0].name_ranges, vec![0..6]);
    let hit = search(&entries, "记", 50);
    assert_eq!(hit.hits[0].name_ranges, vec![3..6]);
    assert!(search(&entries, "笔记x", 50).hits.is_empty());
}

#[test]
fn collect_entries_lists_workspaces_then_open_format_files_and_dedupes() {
    let file = |path: &str, name: &str| Entry {
        path: PathBuf::from(path),
        name: name.to_owned(),
        kind: Kind::File,
        children: Vec::new(),
        modified: None,
        created: None,
        unloaded: false,
    };
    let dir = |path: &str, name: &str, children: Vec<Entry>| Entry {
        path: PathBuf::from(path),
        name: name.to_owned(),
        kind: Kind::Directory,
        children,
        modified: None,
        created: None,
        unloaded: false,
    };
    let ws1 = PathBuf::from(r"C:\ws1");
    let ws2 = PathBuf::from(r"C:\ws2");
    let scanned = vec![
        (
            ws1.clone(),
            ScanOutcome {
                entries: vec![
                    file(r"C:\ws1\one.md", "one.md"),
                    file(r"C:\ws1\skip.bin", "skip.bin"),
                    file(r"C:\ws1\notes.txt", "notes.txt"),
                    file(r"C:\ws1\cover.png", "cover.png"),
                    dir(
                        r"C:\ws1\sub",
                        "sub",
                        vec![file(r"C:\ws1\sub\two.md", "two.md")],
                    ),
                ],
                truncated: false,
            },
        ),
        (
            ws2.clone(),
            ScanOutcome {
                entries: vec![file(r"C:\ws2\three.md", "three.md")],
                truncated: false,
            },
        ),
    ];
    let entries = collect_entries(&[ws1.clone(), ws2.clone()], &scanned);
    let got: Vec<(QuickOpenKind, String)> =
        entries.iter().map(|e| (e.kind, e.name.clone())).collect();
    assert_eq!(
        got,
        vec![
            (QuickOpenKind::Workspace, "ws1".to_owned()),
            (QuickOpenKind::Document, "one.md".to_owned()),
            (QuickOpenKind::Document, "notes.txt".to_owned()),
            (QuickOpenKind::Document, "cover.png".to_owned()),
            (QuickOpenKind::Document, "two.md".to_owned()),
            (QuickOpenKind::Workspace, "ws2".to_owned()),
            (QuickOpenKind::Document, "three.md".to_owned()),
        ]
    );
    assert_eq!(entries[0].location, r"C:\ws1");
    assert_eq!(entries[4].location, r"C:\ws1\sub");

    // 工作区缺扫描结果时仍列工作区条目。
    let only_ws = collect_entries(std::slice::from_ref(&ws1), &[]);
    assert_eq!(only_ws.len(), 1);
    assert_eq!(only_ws[0].kind, QuickOpenKind::Workspace);
}

#[test]
fn search_50k_entries_stays_within_budget() {
    // 性能守卫（宽松上限避免慢机抖动；实测值记入阶段报告）。
    let entries: Vec<QuickOpenEntry> = (0..50_000)
        .map(|i| {
            doc(
                &format!(r"C:\docs\folder-{}\file-{i}.md", i % 500),
                &format!("file-{i}.md"),
                &format!(r"C:\docs\folder-{}", i % 500),
            )
        })
        .collect();
    let mut best = std::time::Duration::MAX;
    let mut total = std::time::Duration::ZERO;
    let mut results = QuickOpenResults::default();
    for _ in 0..5 {
        let started = std::time::Instant::now();
        results = search(&entries, "file-4999", 50);
        let elapsed = started.elapsed();
        best = best.min(elapsed);
        total += elapsed;
    }
    let average = total / 5;
    eprintln!(
        "quick_open search 50k: best={best:?} avg={average:?} ({} hits)",
        results.hits.len()
    );
    assert!(!results.hits.is_empty());
    assert!(best.as_millis() < 250, "50k search took too long: {best:?}");
}

#[test]
fn recent_hits_maps_kind_and_keeps_order_without_ranges() {
    let recent = vec![
        RecentEntry {
            kind: RecentKind::Document,
            path: PathBuf::from(r"C:\docs\a.md"),
            name: "a.md".to_owned(),
            location: r"C:\docs".to_owned(),
            opened_at: 2,
        },
        RecentEntry {
            kind: RecentKind::Workspace,
            path: PathBuf::from(r"C:\ws"),
            name: "ws".to_owned(),
            location: r"C:\ws".to_owned(),
            opened_at: 1,
        },
    ];
    let hits = recent_hits(&recent);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].entry.kind, QuickOpenKind::Document);
    assert_eq!(hits[1].entry.kind, QuickOpenKind::Workspace);
    assert!(hits.iter().all(|hit| hit.name_ranges.is_empty()));
}
