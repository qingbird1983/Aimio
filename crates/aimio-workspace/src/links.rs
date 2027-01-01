//! 文内链接解析、WikiLink 目标解析与锚点 slug（纯逻辑，不碰 UI）。

use std::path::{Component, Path, PathBuf};

pub use aimio_markdown::parse::heading_slugs;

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
    // 文档内容不可信（审计 43·1）：与 resolve_local_file 同款拒绝矩阵——
    // 拒盘符 / UNC / 绝对路径 / 前导分隔符（百分号编码可绕过 open_target 的
    // scheme 检查；UNC 目标会让 is_file 触发 SMB 连接、外泄 NTLM 凭据）。
    if path_part.contains(':') {
        return LinkTarget::Unsupported;
    }
    let relative = Path::new(&path_part);
    if relative.is_absolute()
        || relative.has_root()
        || path_part.starts_with(['/', '\\'])
        || relative.components().any(|component| {
            matches!(
                component,
                std::path::Component::Prefix(_) | std::path::Component::RootDir
            )
        })
    {
        return LinkTarget::Unsupported;
    }
    let base = current_document
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let target = base.join(relative);
    if !target.is_file() {
        return LinkTarget::Unsupported;
    }
    // `..` / symlink 逃出文档目录同样拒绝（canonicalize 后前缀校验，
    // 与 resolve_local_file 同口径）。
    let base_canonical = if base.as_os_str().is_empty() {
        match std::env::current_dir() {
            Ok(dir) => dir,
            Err(_) => return LinkTarget::Unsupported,
        }
    } else {
        match base.canonicalize() {
            Ok(dir) => dir,
            Err(_) => return LinkTarget::Unsupported,
        }
    };
    let target_canonical = match target.canonicalize() {
        Ok(path) => path,
        Err(_) => return LinkTarget::Unsupported,
    };
    if crate::path::strip_path_prefix(&target_canonical, &base_canonical).is_none() {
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

/// WikiLink 解析结果（纯逻辑；App 只消费结果执行打开 / 跳锚点 / 缺失提示）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WikiTarget {
    /// 同文档锚点（已归一）。
    Anchor(String),
    /// 工作区内的另一篇 Markdown 文档。
    Document {
        path: PathBuf,
        anchor: Option<String>,
    },
    /// 目标不存在、越出工作区根或非 Markdown 文档。
    Missing,
}

/// 解析 WikiLink 目标（`[[target]]` / `[[target|alias]]` / `[[target#anchor]]` / `[[#anchor]]`）。
///
/// - `target` 为空 + `anchor` 有效 → 同文档 `Anchor`；
/// - 含路径分隔（`/` 或 `\`）：相对当前文档目录解析（可省略 `.md`/`.markdown` 扩展名），
///   规范化后必须位于 `workspace_root` 内且为 Markdown 文件；
/// - 纯名称：在 `files`（工作区文件表）的 Markdown 文件中按文件名/stem 匹配（先精确、
///   再 ASCII 忽略大小写）；多候选取同目录优先，其次按工作区相对路径字典序第一；
/// - 拒绝盘符 / UNC / 绝对路径 / 逃出工作区根（沿用 `resolve_link` 的拒绝矩阵）。
pub fn resolve_wiki_link(
    target: &str,
    anchor: Option<&str>,
    current_document: &Path,
    workspace_root: &Path,
    files: &[PathBuf],
) -> WikiTarget {
    let target = target.trim();
    let anchor = anchor
        .map(normalize_anchor)
        .filter(|anchor| !anchor.is_empty());
    if target.is_empty() {
        return anchor.map_or(WikiTarget::Missing, WikiTarget::Anchor);
    }
    let Some(root) = canonical_directory(workspace_root) else {
        return WikiTarget::Missing;
    };
    let candidate = if target.contains(['/', '\\']) {
        resolve_wiki_relative(target, current_document, &root, WikiKind::Markdown)
    } else {
        resolve_wiki_by_name(target, current_document, files, &root, WikiKind::Markdown)
    };
    let Some(path) = candidate else {
        return WikiTarget::Missing;
    };
    if same_file(&path, current_document) {
        return anchor.map_or(WikiTarget::Missing, WikiTarget::Anchor);
    }
    WikiTarget::Document { path, anchor }
}

/// 解析 Obsidian 图片嵌入 `![[file.png|300]]` 的目标文件（仅图片；相对当前文档或工作区按名）。
/// 解析内部链接编码（布局/场景中 `wiki_link_href` 产出的 `[[target#anchor]]`）。
/// 只接受非别名形式；格式不符返回 `None`。
pub fn parse_wiki_href(raw: &str) -> Option<(String, Option<String>)> {
    let trimmed = raw.trim();
    let inner = trimmed.strip_prefix("[[")?.strip_suffix("]]")?;
    if inner.is_empty() || inner.contains(['[', ']', '|', '\n', '\r']) {
        return None;
    }
    let (target, anchor) = match inner.split_once('#') {
        Some((target, anchor)) => {
            let target = target.trim();
            let anchor = anchor.trim();
            (
                target.to_owned(),
                (!anchor.is_empty()).then(|| anchor.to_owned()),
            )
        }
        None => (inner.trim().to_owned(), None),
    };
    if target.is_empty() && anchor.is_none() {
        return None;
    }
    Some((target, anchor))
}

/// 是否为 WikiLink 场景链接编码（`[[...]]`）。
pub fn is_wiki_href(raw: &str) -> bool {
    parse_wiki_href(raw).is_some()
}

/// 解析场景命中的 WikiLink 编码 `[[target#anchor]]`；非 WikiLink 返回 `None`。
pub fn resolve_wiki_href(
    href: &str,
    current_document: &Path,
    workspace_root: &Path,
    files: &[PathBuf],
) -> Option<WikiTarget> {
    let (target, anchor) = parse_wiki_href(href)?;
    Some(resolve_wiki_link(
        &target,
        anchor.as_deref(),
        current_document,
        workspace_root,
        files,
    ))
}

pub fn resolve_wiki_image(
    target: &str,
    current_document: &Path,
    workspace_root: &Path,
    files: &[PathBuf],
) -> Option<PathBuf> {
    let target = target.trim();
    if target.is_empty() {
        return None;
    }
    let root = canonical_directory(workspace_root)?;
    if target.contains(['/', '\\']) {
        resolve_wiki_image_relative(target, current_document, &root)
    } else {
        resolve_wiki_by_name(target, current_document, files, &root, WikiKind::Image)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WikiKind {
    Markdown,
    Image,
}

fn canonical_directory(root: &Path) -> Option<PathBuf> {
    let canonical = root.canonicalize().ok()?;
    canonical.is_dir().then_some(canonical)
}

/// 候选存在、类型符合，且规范化后仍位于工作区根内（拒绝 `..` / symlink 逃出）。
fn verify_wiki_candidate(path: &Path, root: &Path, kind: WikiKind) -> Option<PathBuf> {
    if !path.is_file() {
        return None;
    }
    let ok_kind = match kind {
        WikiKind::Markdown => is_markdown_link(&path.to_string_lossy()),
        WikiKind::Image => {
            crate::viewer::document_kind(path) == Some(crate::viewer::DocumentKind::Image)
        }
    };
    if !ok_kind {
        return None;
    }
    let canonical = path.canonicalize().ok()?;
    crate::path::strip_path_prefix(&canonical, root)?;
    Some(lexical_normalize(path))
}

/// 词法规范化（去 `.`、折叠位于普通路径段之后的 `..`）；不做文件系统访问。
fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                    out.pop();
                } else {
                    out.push(component.as_os_str());
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn has_markdown_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

fn append_extension(path: &Path, ext: &str) -> PathBuf {
    let mut owned = path.as_os_str().to_os_string();
    owned.push(".");
    owned.push(ext);
    PathBuf::from(owned)
}

/// `resolve_wiki_*` 共用的相对路径拒绝矩阵（文档内容不可信）。
fn safe_wiki_relative(raw: &str) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    if normalized.is_empty() || normalized.contains(':') || normalized.starts_with('/') {
        return None;
    }
    let relative = Path::new(&normalized);
    if relative.is_absolute()
        || relative.has_root()
        || relative
            .components()
            .any(|component| matches!(component, Component::Prefix(_) | Component::RootDir))
    {
        return None;
    }
    Some(relative.to_path_buf())
}

fn resolve_wiki_relative(
    raw: &str,
    current_document: &Path,
    root: &Path,
    kind: WikiKind,
) -> Option<PathBuf> {
    let relative = safe_wiki_relative(raw)?;
    let base = current_document
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    let direct = base.join(relative);
    let attempts: Vec<PathBuf> = match kind {
        WikiKind::Image => vec![direct],
        WikiKind::Markdown => {
            if has_markdown_extension(&direct) {
                vec![direct]
            } else if direct.extension().is_none() {
                vec![
                    append_extension(&direct, "md"),
                    append_extension(&direct, "markdown"),
                    direct,
                ]
            } else {
                vec![direct]
            }
        }
    };
    attempts
        .into_iter()
        .find_map(|candidate| verify_wiki_candidate(&candidate, root, kind))
}

fn resolve_wiki_image_relative(raw: &str, current_document: &Path, root: &Path) -> Option<PathBuf> {
    let relative = safe_wiki_relative(raw)?;
    let base = current_document
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    verify_wiki_candidate(&base.join(relative), root, WikiKind::Image)
}

fn resolve_wiki_by_name(
    target: &str,
    current_document: &Path,
    files: &[PathBuf],
    root: &Path,
    kind: WikiKind,
) -> Option<PathBuf> {
    let matches = |file: &Path, ignore_case: bool| -> bool {
        let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
            return false;
        };
        let stem = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        if ignore_case {
            let target = target.to_ascii_lowercase();
            name.to_ascii_lowercase() == target
                || (kind == WikiKind::Markdown && stem.to_ascii_lowercase() == target)
        } else {
            name == target || (kind == WikiKind::Markdown && stem == target)
        }
    };
    for ignore_case in [false, true] {
        let mut candidates: Vec<PathBuf> = Vec::new();
        for file in files {
            if !matches(file, ignore_case) {
                continue;
            }
            if let Some(path) = verify_wiki_candidate(file, root, kind) {
                candidates.push(path);
            }
        }
        if !candidates.is_empty() {
            return pick_wiki_candidate(candidates, current_document, root);
        }
    }
    None
}

/// 多候选确定性：同目录优先，其次按工作区相对路径字典序第一。
fn pick_wiki_candidate(
    mut candidates: Vec<PathBuf>,
    current_document: &Path,
    root: &Path,
) -> Option<PathBuf> {
    let current_dir = current_document
        .parent()
        .and_then(|dir| dir.canonicalize().ok());
    let key = |path: &Path| -> String {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let relative = canonical.strip_prefix(root).unwrap_or(&canonical);
        relative.to_string_lossy().into_owned()
    };
    let same_dir = |path: &Path| -> bool {
        current_dir.is_some()
            && path
                .parent()
                .and_then(|dir| dir.canonicalize().ok())
                .is_some_and(|dir| Some(dir) == current_dir)
    };
    candidates.sort_by(|a, b| {
        same_dir(b)
            .cmp(&same_dir(a))
            .then_with(|| key(a).cmp(&key(b)))
    });
    candidates.into_iter().next()
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
