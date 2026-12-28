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

/// Ctrl/点击链接的打开目标分类（纯逻辑；App 只消费结果执行打开/跳转）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenTarget {
    /// 明确协议的网络/邮件链接（http/https/mailto，交本机默认浏览器）。
    Url(String),
    /// 同文档标题锚点（已归一）。
    Anchor(String),
    /// 存在的另一篇 Markdown 文档（编辑页 Ctrl+点击 → 新窗口打开）。
    Document {
        path: PathBuf,
        anchor: Option<String>,
    },
    /// 存在的其它本地文件（PDF / 图片等，交系统默认关联程序打开）。
    LocalFile(PathBuf),
    /// 空链接、非白名单协议、目标不存在或无当前文档路径。
    Ignored,
}

/// 解析点击链接的打开方式：URL 白名单 → 同文档锚点 / 相对 Markdown → 其它存在的本地文件。
pub fn open_target(raw: &str, current_document: Option<&Path>) -> OpenTarget {
    let raw = raw.trim();
    if raw.is_empty() {
        return OpenTarget::Ignored;
    }
    if has_url_scheme(raw) {
        return if openable_url(raw) {
            OpenTarget::Url(raw.to_owned())
        } else {
            OpenTarget::Ignored
        };
    }
    let Some(current) = current_document else {
        return OpenTarget::Ignored;
    };
    match resolve_link(raw, current) {
        LinkTarget::Anchor(anchor) => OpenTarget::Anchor(anchor),
        LinkTarget::Document { path, anchor } => OpenTarget::Document { path, anchor },
        LinkTarget::Unsupported => {
            resolve_local_file(raw, current).map_or(OpenTarget::Ignored, OpenTarget::LocalFile)
        }
    }
}

/// `scheme:` 在首个 `/` `?` `#` 之前（盘符 `C:` 也按 scheme 拒绝，仅支持相对本地路径）。
fn has_url_scheme(url: &str) -> bool {
    let Some(colon) = url.find(':') else {
        return false;
    };
    if url
        .find(['/', '?', '#'])
        .is_some_and(|delimiter| delimiter < colon)
    {
        return false;
    }
    let scheme = &url[..colon];
    !scheme.is_empty()
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// 只开放明确协议：文档内容不可信，不把任意 scheme 交给系统。
fn openable_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

/// 允许交给系统默认关联程序打开的本地文件扩展名（白名单；审计 36·6）：
/// 文档 / 图片 / 纯文本。可执行、脚本、快捷方式、安装包（exe/bat/cmd/ps1/vbs/js/lnk/msi/scr/reg/com/hta…）
/// 一律不在白名单内。
const SAFE_LOCAL_EXTENSIONS: &[&str] = &[
    "pdf", "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "txt", "log", "csv", "tsv",
    "json", "xml", "yaml", "yml", "toml",
];

fn is_safe_local_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|ext| SAFE_LOCAL_EXTENSIONS.contains(&ext.as_str()))
}

/// 非 Markdown 的存在的本地文件（去掉 `#fragment` 并解码百分号）。
///
/// 文档内容不可信（审计 36·6）：只放行文档目录内、扩展名在白名单里的普通文件——
/// 拒绝绝对路径 / 盘符 / UNC（百分号编码可绕过 `open_target` 的 scheme 检查），
/// 并以 `canonicalize` 后前缀校验拒绝 `..` / symlink 逃出文档目录的目标与目录外文件。
fn resolve_local_file(raw: &str, current: &Path) -> Option<PathBuf> {
    let path_part = raw.split_once('#').map_or(raw, |(path, _)| path);
    if path_part.is_empty() {
        return None;
    }
    let path_part = percent_decode(path_part);
    if path_part.contains(':') {
        return None;
    }
    let relative = Path::new(&path_part);
    if is_markdown_link(&path_part)
        || !is_safe_local_extension(relative)
        || relative.is_absolute()
        || relative.has_root()
        || path_part.starts_with(['/', '\\'])
        || relative.components().any(|component| {
            matches!(
                component,
                std::path::Component::Prefix(_) | std::path::Component::RootDir
            )
        })
    {
        return None;
    }
    let base = current.parent().unwrap_or(Path::new(""));
    let target = base.join(relative);
    if !target.is_file() {
        return None;
    }
    let base_canonical = if base.as_os_str().is_empty() {
        std::env::current_dir().ok()?
    } else {
        base.canonicalize().ok()?
    };
    let target_canonical = target.canonicalize().ok()?;
    crate::path::strip_path_prefix(&target_canonical, &base_canonical)?;
    Some(target)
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
    let base = current_document
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let target = base.join(&path_part);
    if !target.is_file() {
        return LinkTarget::Unsupported;
    }
    // Phase-28 后应用内可打开的格式（Markdown 编辑 / 文本·代码·图片只读查看器）
    // 都走应用内打开（Ctrl+点击 → 子窗口，与侧栏/宫格双击同口径）；其余
    // （PDF / 压缩包等未开放格式）仍交系统默认程序（审计 40·11）。
    if !is_markdown_link(&path_part) && crate::viewer::document_kind(&target).is_none() {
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
        // other.txt 不存在 → Unsupported；存在时（下方新断言）走应用内打开。
        assert_eq!(resolve_link("sub/other.txt", &doc), LinkTarget::Unsupported);
        assert_eq!(resolve_link("doc.md", &doc), LinkTarget::Unsupported);
        assert_eq!(
            resolve_link("doc.md#hi", &doc),
            LinkTarget::Anchor("hi".into())
        );
        // 审计 40·11：应用内已开放格式（文本/图片只读查看器）走应用内 Document，
        // 未开放格式（pdf）仍走系统默认程序（LocalFile 由 open_target 兜底）。
        let note = base.join("sub").join("other.txt");
        std::fs::write(&note, "hello").unwrap();
        let photo = base.join("photo.png");
        std::fs::write(&photo, b"png").unwrap();
        assert_eq!(
            resolve_link("sub/other.txt", &doc),
            LinkTarget::Document {
                path: note.clone(),
                anchor: None
            }
        );
        assert_eq!(
            resolve_link("photo.png", &doc),
            LinkTarget::Document {
                path: photo.clone(),
                anchor: None
            }
        );
        let unopened = base.join("paper.pdf");
        std::fs::write(&unopened, b"pdf").unwrap();
        assert_eq!(resolve_link("paper.pdf", &doc), LinkTarget::Unsupported);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn open_target_classifies_urls_markdown_and_local_files() {
        let base = std::env::temp_dir().join(format!("aimio-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("sub")).unwrap();
        let doc = base.join("doc.md");
        let other = base.join("sub").join("other.md");
        let pdf = base.join("sub").join("report 1.pdf");
        let missing = base.join("missing.pdf");
        std::fs::write(&doc, "# hi").unwrap();
        std::fs::write(&other, "# hi").unwrap();
        std::fs::write(&pdf, "%PDF").unwrap();
        let _ = missing;

        assert_eq!(
            open_target("https://example.com/a?b=1", Some(&doc)),
            OpenTarget::Url("https://example.com/a?b=1".into())
        );
        assert_eq!(
            open_target("mailto:a@example.com", Some(&doc)),
            OpenTarget::Url("mailto:a@example.com".into())
        );
        assert_eq!(
            open_target("javascript:alert(1)", Some(&doc)),
            OpenTarget::Ignored
        );
        assert_eq!(
            open_target("file:///C:/Windows/win.ini", Some(&doc)),
            OpenTarget::Ignored
        );
        assert_eq!(
            open_target("#Hello World", Some(&doc)),
            OpenTarget::Anchor("hello world".into())
        );
        assert_eq!(
            open_target("sub/other.md#Target", Some(&doc)),
            OpenTarget::Document {
                path: other.clone(),
                anchor: Some("target".into())
            }
        );
        assert_eq!(
            open_target("sub/report%201.pdf#page=2", Some(&doc)),
            OpenTarget::LocalFile(pdf.clone())
        );
        assert_eq!(
            open_target("sub/missing.pdf", Some(&doc)),
            OpenTarget::Ignored
        );
        assert_eq!(open_target("missing.md", Some(&doc)), OpenTarget::Ignored);
        assert_eq!(
            open_target("C:\\temp\\report.pdf", Some(&doc)),
            OpenTarget::Ignored
        );
        assert_eq!(open_target("sub/other.md", None), OpenTarget::Ignored);
        assert_eq!(
            open_target("https://example.com", None),
            OpenTarget::Url("https://example.com".into())
        );
        assert_eq!(open_target("  ", Some(&doc)), OpenTarget::Ignored);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn open_target_restricts_local_files_to_safe_extensions_inside_doc_dir() {
        let base = std::env::temp_dir().join(format!("aimio-open-safe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let docs = base.join("docs");
        let outside = base.join("outside");
        std::fs::create_dir_all(docs.join("sub")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let doc = docs.join("doc.md");
        std::fs::write(&doc, "# hi").unwrap();
        for name in [
            "sub/ok.pdf",
            "sub/pic.PNG",
            "notes.txt",
            "data.json",
            "diagram.svg",
        ] {
            let path = docs.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "x").unwrap();
        }
        let outside_pdf = outside.join("secret.pdf");
        std::fs::write(&outside_pdf, "%PDF").unwrap();
        for name in [
            "notes.exe",
            "run.bat",
            "run.cmd",
            "script.ps1",
            "x.vbs",
            "x.js",
            "shortcut.lnk",
            "inst.msi",
            "x.scr",
            "x.reg",
            "x.com",
            "x.hta",
        ] {
            std::fs::write(docs.join(name), "x").unwrap();
        }

        // 未开放格式（pdf）与旧口径一致走系统默认程序；应用内已开放格式
        // （png/txt/json/svg，审计 40·11）升级为应用内 Document。
        for (safe, expected) in [
            ("sub/ok.pdf", OpenTarget::LocalFile(docs.join("sub/ok.pdf"))),
            (
                "sub/pic.PNG",
                OpenTarget::Document {
                    path: docs.join("sub/pic.PNG"),
                    anchor: None,
                },
            ),
            (
                "notes.txt",
                OpenTarget::Document {
                    path: docs.join("notes.txt"),
                    anchor: None,
                },
            ),
            (
                "data.json",
                OpenTarget::Document {
                    path: docs.join("data.json"),
                    anchor: None,
                },
            ),
            (
                "diagram.svg",
                OpenTarget::Document {
                    path: docs.join("diagram.svg"),
                    anchor: None,
                },
            ),
        ] {
            assert_eq!(
                open_target(safe, Some(&doc)),
                expected,
                "{safe} should stay openable inside the document directory"
            );
        }
        // 安全不变量（审计 40·11 修订）：恶意/可执行目标绝不进入 LocalFile（系统
        // 默认程序）。应用内已开放格式的脚本（bat/cmd/ps1/js，Phase-28 代码类）
        // 降险为只读查看器 Document——显示内容、从不执行；不在格式表的可执行类
        // （exe/msi/lnk/scr/com/reg/vbs/hta）保持 Ignored。
        for raw in ["run.bat", "run.cmd", "script.ps1", "x.js"] {
            assert!(
                matches!(open_target(raw, Some(&doc)), OpenTarget::Document { .. }),
                "{raw} de-escalates to the in-app read-only viewer"
            );
        }
        for raw in [
            "notes.exe",
            "x.vbs",
            "shortcut.lnk",
            "inst.msi",
            "x.scr",
            "x.reg",
            "x.com",
            "x.hta",
        ] {
            assert_eq!(
                open_target(raw, Some(&doc)),
                OpenTarget::Ignored,
                "{raw} must be rejected"
            );
        }
        for raw in [
            "../outside/secret.pdf",
            r"..\outside\secret.pdf",
            "sub/../../outside/secret.pdf",
            "%2e%2e/outside/secret.pdf",
            r"\\server\share\run.pdf",
            "//server/share/run.pdf",
            "%43:%5Cdocs%5Csub%5Cok.pdf",
        ] {
            assert_eq!(
                open_target(raw, Some(&doc)),
                OpenTarget::Ignored,
                "{raw} must be rejected"
            );
        }
        let absolute = docs.join("sub").join("ok.pdf");
        assert_eq!(
            open_target(absolute.to_str().unwrap(), Some(&doc)),
            OpenTarget::Ignored,
            "absolute local paths are rejected"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
