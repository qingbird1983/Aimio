//! 标题 slug 与目录条目纯函数（不依赖 parse/RichDoc；parse::outline、semantic、document 共用）。

use std::collections::{HashMap, HashSet};

/// 目录条目（`[TOC]` 块渲染/导出用）：层级 + 标题文本 + 锚点 slug。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TocEntry {
    pub depth: u8,
    pub text: String,
    pub slug: String,
}

/// 标题 → GitHub 风格 slug（小写、去标点、空白换 `-`、重复加 `-1`/`-2`…）。
pub fn github_slug(text: &str) -> String {
    let mut slug = String::new();
    for ch in text.trim().chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            slug.extend(ch.to_lowercase());
        } else if ch.is_whitespace() {
            slug.push('-');
        }
    }
    slug
}

/// 一组标题文本 → 去重 slug 列表（与 [`github_slug`] 同口径）。
pub fn heading_slugs<'a, I>(texts: I) -> Vec<String>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut used: HashSet<String> = HashSet::new();
    let mut slugs = Vec::new();
    for text in texts {
        let base = github_slug(text);
        let mut suffix = *counts.get(&base).unwrap_or(&0);
        let mut candidate = if suffix == 0 {
            base.clone()
        } else {
            format!("{base}-{suffix}")
        };
        while used.contains(&candidate) {
            suffix += 1;
            candidate = format!("{base}-{suffix}");
        }
        counts.insert(base, suffix + 1);
        used.insert(candidate.clone());
        slugs.push(candidate);
    }
    slugs
}

/// 由 `(层级, 标题文本)` 序列生成目录条目（slug 与 [`heading_slugs`] 同口径）。
pub fn toc_entries<'a, I>(items: I) -> Vec<TocEntry>
where
    I: IntoIterator<Item = (u8, &'a str)>,
{
    let items: Vec<(u8, &str)> = items.into_iter().collect();
    let slugs = heading_slugs(items.iter().map(|(_, text)| *text));
    items
        .into_iter()
        .zip(slugs)
        .map(|((depth, text), slug)| TocEntry {
            depth,
            text: text.to_owned(),
            slug,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_dedupe_and_keep_unicode() {
        let slugs = heading_slugs(["Hello, World!", "中文 标题", "Hello, World!", "A  B"]);
        assert_eq!(
            slugs,
            vec!["hello-world", "中文-标题", "hello-world-1", "a--b"]
        );
    }

    #[test]
    fn toc_entries_pair_depth_text_and_slug() {
        let entries = toc_entries([(1, "一"), (2, "二"), (2, "二")]);
        assert_eq!(
            entries,
            vec![
                TocEntry {
                    depth: 1,
                    text: "一".into(),
                    slug: "一".into()
                },
                TocEntry {
                    depth: 2,
                    text: "二".into(),
                    slug: "二".into()
                },
                TocEntry {
                    depth: 2,
                    text: "二".into(),
                    slug: "二-1".into()
                },
            ]
        );
    }
}
