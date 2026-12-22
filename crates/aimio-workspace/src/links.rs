//! 文内链接解析与 GitHub 标题 slug（纯逻辑，不碰 UI）。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use aimio_markdown::parse::Heading;

/// 解析后的链接目标（App 只消费结果执行打开/滚动/确认）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// 同文档锚点（已归一：去前导 `#`、去空白、小写）。
    Anchor(String),
    /// 另一篇 Markdown 文档（相对当前文档目录解析，可选锚点）。
    Document {
        path: PathBuf,
        anchor: Option<String>,
    },
    /// 空链接、非 Markdown、目标不存在或无动作（指向自身且无锚点）。
    Unsupported,
}

/// 归一锚点文本：去空白、去前导 `#`、小写（与 `jump_to_anchor` 同口径）。
pub fn normalize_anchor(raw: &str) -> String {
    raw.trim().trim_start_matches('#').to_lowercase()
}

/// 大纲标题 → GitHub 风格 slug（小写、去标点、空白换 `-`、重复加 `-1`/`-2`…）。
pub fn heading_slugs(outline: &[Heading]) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut used: HashSet<String> = HashSet::new();
    let mut slugs = Vec::with_capacity(outline.len());
    for heading in outline {
        let base = github_slug(&heading.text);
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

fn github_slug(text: &str) -> String {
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

/// 百分号解码（非法序列原样保留）。
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(value) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 链接路径是否为 Markdown 文档（`.md`/`.markdown`）。
pub fn is_markdown_link(path: &str) -> bool {
    crate::scan::is_markdown(Path::new(path))
}

/// 同一文件判定：能 canonicalize 时按规范化路径比较，否则按原路径。
pub fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// 解析文内链接：`#slug` 锚点或相对当前文档的 `.md` 路径（可带 `#anchor`）。
pub fn resolve_link(raw: &str, current_document: &Path) -> LinkTarget {
    let raw = raw.trim();
    if raw.is_empty() {
        return LinkTarget::Unsupported;
    }
    let (path_part, fragment) = match raw.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor)),
        None => (raw, None),
    };
    let anchor = fragment
        .map(percent_decode)
        .map(|anchor| normalize_anchor(&anchor))
        .filter(|anchor| !anchor.is_empty());
    if path_part.is_empty() {
        return anchor
            .map(LinkTarget::Anchor)
            .unwrap_or(LinkTarget::Unsupported);
    }
    let path_part = percent_decode(path_part);
    if !is_markdown_link(&path_part) {
        return LinkTarget::Unsupported;
    }
    let base = current_document
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let target = base.join(&path_part);
    if !target.is_file() {
        return LinkTarget::Unsupported;
    }
    if same_file(&target, current_document) {
        return anchor
            .map(LinkTarget::Anchor)
            .unwrap_or(LinkTarget::Unsupported);
    }
    LinkTarget::Document {
        path: target,
        anchor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outline(titles: &[&str]) -> Vec<Heading> {
        titles
            .iter()
            .map(|title| Heading {
                depth: 1,
                text: (*title).to_owned(),
                range: 0..0,
            })
            .collect()
    }

    #[test]
    fn slugs_follow_github_rules_and_dedupe() {
        let slugs = heading_slugs(&outline(&[
            "Hello, World!",
            "中文 标题",
            "Hello, World!",
            "A  B",
            "snake_case-name",
        ]));
        assert_eq!(
            slugs,
            vec![
                "hello-world",
                "中文-标题",
                "hello-world-1",
                "a--b",
                "snake_case-name"
            ]
        );
        assert_eq!(percent_decode("%E4%B8%AD%E6%96%87"), "中文");
    }

    #[test]
    fn resolve_link_handles_anchors_relative_docs_and_rejections() {
        let base = std::env::temp_dir().join(format!("aimio-resolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("sub")).unwrap();
        let doc = base.join("doc.md");
        let other = base.join("sub").join("other.md");
        std::fs::write(&doc, "# hi").unwrap();
        std::fs::write(&other, "# hi").unwrap();

        assert_eq!(
            resolve_link(" #Hello World ", &doc),
            LinkTarget::Anchor("hello world".into())
        );
        assert_eq!(
            resolve_link("#%E4%B8%AD", &doc),
            LinkTarget::Anchor("中".into())
        );
        assert_eq!(
            resolve_link("sub/other.md#Target", &doc),
            LinkTarget::Document {
                path: other.clone(),
                anchor: Some("target".into())
            }
        );
        assert_eq!(
            resolve_link("sub/other.md", &doc),
            LinkTarget::Document {
                path: other.clone(),
                anchor: None
            }
        );
        assert_eq!(resolve_link("#", &doc), LinkTarget::Unsupported);
        assert_eq!(resolve_link("", &doc), LinkTarget::Unsupported);
        assert_eq!(resolve_link("missing.md", &doc), LinkTarget::Unsupported);
        assert_eq!(resolve_link("sub/other.txt", &doc), LinkTarget::Unsupported);
        assert_eq!(resolve_link("doc.md", &doc), LinkTarget::Unsupported);
        assert_eq!(
            resolve_link("doc.md#hi", &doc),
            LinkTarget::Anchor("hi".into())
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
