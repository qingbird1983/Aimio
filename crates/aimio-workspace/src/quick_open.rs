//! 快速打开（Phase-17，零 UI）：从已添加工作区与内存扫描树收集条目，按查询分词匹配排序。
//!
//! 匹配规则（设计稿 01 §4.1）：
//! - 查询 `trim` 后按 Unicode 空白分词，各词 AND；大小写不敏感；
//! - 每个词分别在 name / location 中取较优匹配：连续子串（tier 0 name / 2 location，
//!   score = 首个命中的字符下标）优于分散子序列（tier 1 / 3，score = 1000 + 首个下标）；
//! - 排序键升序：worst_tier → tier_sum → score_sum → name 字符数 → location 字符数 →
//!   name+location 小写字典序 → path 原文；
//! - 只对 name 计算命中字节区间（连续/分散各自映射回原文字节；合并相邻与重叠）。

use std::collections::HashSet;
use std::ops::Range;
use std::path::PathBuf;

use crate::path::same_path;
use crate::recent::{RecentEntry, RecentKind};
use crate::scan::{Entry, Kind, ScanOutcome, is_markdown, root_label};

/// 快速打开条目种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickOpenKind {
    Document,
    Workspace,
}

/// 可被快速打开检索的一条（文档或工作区根）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickOpenEntry {
    pub kind: QuickOpenKind,
    pub path: PathBuf,
    /// 文档：文件名（含扩展名）；工作区：`root_label`。
    pub name: String,
    /// 文档：所在目录（父目录显示文本）；工作区：完整目录路径。
    pub location: String,
}

/// 一条命中：条目 + 名称原文里命中字符的字节区间（升序、不重叠、已合并相邻）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickOpenHit {
    pub entry: QuickOpenEntry,
    pub name_ranges: Vec<Range<usize>>,
}

/// 匹配结果；`truncated` 表示命中总数超过 limit。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuickOpenResults {
    pub hits: Vec<QuickOpenHit>,
    pub truncated: bool,
}

/// 从已添加工作区与扫描树收集条目（零 IO）：每个工作区一条 Workspace（在最前），
/// 随后是该工作区扫描树内所有 `.md`/`.markdown` 文件（扫描树顺序）；按路径去重。
pub fn collect_entries(
    workspaces: &[PathBuf],
    scanned: &[(PathBuf, ScanOutcome)],
) -> Vec<QuickOpenEntry> {
    let mut out = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for workspace in workspaces {
        if seen.insert(workspace.clone()) {
            out.push(QuickOpenEntry {
                kind: QuickOpenKind::Workspace,
                path: workspace.clone(),
                name: root_label(workspace),
                location: workspace.display().to_string(),
            });
        }
        let outcome = scanned
            .iter()
            .find(|(root, _)| same_path(root, workspace) || root == workspace)
            .map(|(_, outcome)| outcome);
        if let Some(outcome) = outcome {
            collect_tree(&outcome.entries, &mut out, &mut seen);
        }
    }
    out
}

fn collect_tree(entries: &[Entry], out: &mut Vec<QuickOpenEntry>, seen: &mut HashSet<PathBuf>) {
    for entry in entries {
        match entry.kind {
            Kind::Directory => collect_tree(&entry.children, out, seen),
            Kind::File => {
                if !is_markdown(&entry.path) || !seen.insert(entry.path.clone()) {
                    continue;
                }
                out.push(QuickOpenEntry {
                    kind: QuickOpenKind::Document,
                    name: entry.name.clone(),
                    location: entry
                        .path
                        .parent()
                        .map(|dir| dir.display().to_string())
                        .unwrap_or_default(),
                    path: entry.path.clone(),
                });
            }
        }
    }
}

/// 最近分组：把主页同源的 [`RecentEntry`] 转成同构命中（不标色）。
pub fn recent_hits(recent: &[RecentEntry]) -> Vec<QuickOpenHit> {
    recent
        .iter()
        .map(|entry| QuickOpenHit {
            entry: QuickOpenEntry {
                kind: match entry.kind {
                    RecentKind::Document => QuickOpenKind::Document,
                    RecentKind::Workspace => QuickOpenKind::Workspace,
                },
                path: entry.path.clone(),
                name: entry.name.clone(),
                location: entry.location.clone(),
            },
            name_ranges: Vec::new(),
        })
        .collect()
}

/// 非空查询匹配并排序，返回前 `limit` 条；空/纯空白查询返回空结果。
pub fn search(entries: &[QuickOpenEntry], query: &str, limit: usize) -> QuickOpenResults {
    let tokens: Vec<Token> = query
        .split_whitespace()
        .map(Token::new)
        .filter(|token| !token.chars.is_empty())
        .collect();
    if tokens.is_empty() || limit == 0 {
        return QuickOpenResults::default();
    }

    struct Ranked {
        key: RankKey,
        index: usize,
        ranges: Vec<Range<usize>>,
    }
    #[derive(PartialEq, Eq, PartialOrd, Ord)]
    struct RankKey {
        worst_tier: u8,
        tier_sum: u32,
        score_sum: u32,
        name_len: usize,
        location_len: usize,
        lower_key: String,
        path_key: String,
    }

    let mut ranked: Vec<Ranked> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let (mut worst_tier, mut tier_sum, mut score_sum) = (0u8, 0u32, 0u32);
        let mut ranges: Vec<Range<usize>> = Vec::new();
        let mut matched_all = true;
        for token in &tokens {
            let in_name = best_match_str(&entry.name, token, 0, true);
            let in_location = best_match_str(&entry.location, token, 2, false);
            let picked = match (in_name, in_location) {
                (Some(a), Some(b)) => Some(if (a.tier, a.score) <= (b.tier, b.score) {
                    a
                } else {
                    b
                }),
                (a, b) => a.or(b),
            };
            let Some(found) = picked else {
                matched_all = false;
                break;
            };
            worst_tier = worst_tier.max(found.tier);
            tier_sum += u32::from(found.tier);
            score_sum += found.score;
            if found.tier <= 1 {
                // 命中在 name 中（name 的 tier 0/1 恒优于 location 的 2/3）。
                ranges.extend(found.ranges);
            }
        }
        if !matched_all {
            continue;
        }
        let ranges = merge_ranges(ranges);
        ranked.push(Ranked {
            key: RankKey {
                worst_tier,
                tier_sum,
                score_sum,
                name_len: entry.name.chars().count(),
                location_len: entry.location.chars().count(),
                lower_key: format!(
                    "{}\u{0}{}",
                    entry.name.to_lowercase(),
                    entry.location.to_lowercase()
                ),
                path_key: entry.path.to_string_lossy().into_owned(),
            },
            index,
            ranges,
        });
    }

    ranked.sort_by(|a, b| a.key.cmp(&b.key));
    let truncated = ranked.len() > limit;
    let hits = ranked
        .into_iter()
        .take(limit)
        .map(|item| QuickOpenHit {
            entry: entries[item.index].clone(),
            name_ranges: item.ranges,
        })
        .collect();
    QuickOpenResults { hits, truncated }
}

/// 一个小写化后的查询词 + 是否纯 ASCII（热路径跳过逐字符检查与分配）。
struct Token {
    chars: Vec<char>,
    ascii_bytes: Option<Vec<u8>>,
}

impl Token {
    fn new(raw: &str) -> Self {
        let chars: Vec<char> = raw.chars().flat_map(char::to_lowercase).collect();
        let ascii_bytes = chars
            .iter()
            .all(|ch| ch.is_ascii())
            .then(|| chars.iter().map(|&ch| ch as u8).collect());
        Self { chars, ascii_bytes }
    }
}

/// 小写化后的文本 + 每个小写字符对应的原文字节区间（`ß` 等一字符化多字符时同一区间重复）。
struct Lowered {
    chars: Vec<char>,
    bytes: Vec<Range<usize>>,
}

impl Lowered {
    fn new(text: &str) -> Self {
        let mut chars = Vec::new();
        let mut bytes = Vec::new();
        for (start, ch) in text.char_indices() {
            let end = start + ch.len_utf8();
            for lower in ch.to_lowercase() {
                chars.push(lower);
                bytes.push(start..end);
            }
        }
        Self { chars, bytes }
    }
}

struct Found {
    tier: u8,
    score: u32,
    /// 命中在原文字节中的区间（连续命中为整段，分散命中为逐字符；仅 name 需要）。
    ranges: Vec<Range<usize>>,
}

/// 在 `hay` 里找 `token` 的最佳匹配：连续子串优先，否则按顺序的子序列；都不中返回 None。
///
/// `base_tier`：name 传 0（连续 0 / 分散 1），location 传 2（连续 2 / 分散 3）。
/// ASCII 快路径零分配（50k 条目热路径）；非 ASCII 走逐字符小写映射回原文字节。
#[allow(clippy::single_range_in_vec_init)]
fn best_match_str(hay: &str, token: &Token, base_tier: u8, want_ranges: bool) -> Option<Found> {
    let token_chars = &token.chars;
    if token_chars.is_empty() {
        return None;
    }
    if let Some(needle) = token.ascii_bytes.as_deref().filter(|_| hay.is_ascii()) {
        let bytes = hay.as_bytes();
        let len = needle.len();
        if len > bytes.len() {
            return None;
        }
        let first = needle[0];
        let mut start = 0usize;
        let last_start = bytes.len() - len;
        while start <= last_start {
            let Some(offset) = bytes[start..=last_start]
                .iter()
                .position(|&b| b.to_ascii_lowercase() == first)
            else {
                break;
            };
            let at = start + offset;
            if bytes[at..at + len]
                .iter()
                .zip(needle)
                .all(|(&b, &want)| b.to_ascii_lowercase() == want)
            {
                return Some(Found {
                    tier: base_tier,
                    score: at as u32,
                    ranges: if want_ranges {
                        vec![at..at + len]
                    } else {
                        Vec::new()
                    },
                });
            }
            start = at + 1;
        }
        let mut ranges = Vec::new();
        let mut cursor = 0usize;
        let mut first_pos = None;
        for &want in needle {
            let at = cursor
                + bytes[cursor..]
                    .iter()
                    .position(|&b| b.to_ascii_lowercase() == want)?;
            first_pos.get_or_insert(at);
            if want_ranges {
                ranges.push(at..at + 1);
            }
            cursor = at + 1;
        }
        return Some(Found {
            tier: base_tier + 1,
            score: 1000 + first_pos.unwrap_or(0) as u32,
            ranges,
        });
    }
    let lowered = Lowered::new(hay);
    let token = token_chars.as_slice();
    if token.len() > lowered.chars.len() {
        return None;
    }
    if let Some(start) = lowered
        .chars
        .windows(token.len())
        .position(|window| window == token)
    {
        let ranges = if want_ranges {
            let mut out = Vec::with_capacity(token.len());
            for range in &lowered.bytes[start..start + token.len()] {
                out.push(range.clone());
            }
            out
        } else {
            Vec::new()
        };
        return Some(Found {
            tier: base_tier,
            score: start as u32,
            ranges,
        });
    }
    let mut ranges = Vec::new();
    let mut cursor = 0usize;
    let mut first = None;
    for &want in token {
        let found = lowered.chars[cursor..].iter().position(|&ch| ch == want)?;
        let at = cursor + found;
        first.get_or_insert(at);
        if want_ranges {
            ranges.push(lowered.bytes[at].clone());
        }
        cursor = at + 1;
    }
    Some(Found {
        tier: base_tier + 1,
        score: 1000 + first.unwrap_or(0) as u32,
        ranges,
    })
}

/// 合并命中字节区间：排序、去重、相邻/重叠合并。
fn merge_ranges(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => {
                last.end = last.end.max(range.end);
            }
            _ => merged.push(range),
        }
    }
    merged
}

#[cfg(test)]
#[path = "quick_open_tests.rs"]
mod tests;
