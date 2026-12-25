//! 工作区/文档路径的 app 侧归一比较（审计 36 Should 8）：统一 `.`/`..` 折叠、分隔符与
//! Windows 大小写，供前缀匹配与面包屑相对路径构造使用；不做任何文件系统 IO。

use std::path::{Component, Path, PathBuf};

/// 拆成 `(prefix, absolute, 规范组件)`：折叠 `.`/`..`、剥 `\\?\` 前缀（经 `plain`）。
fn normalized_parts(path: &Path) -> (Option<String>, bool, Vec<String>) {
    let plain = crate::workspace::plain(path);
    let mut prefix = None;
    let mut absolute = false;
    let mut parts = Vec::new();
    for component in plain.components() {
        match component {
            Component::Prefix(value) => {
                prefix = Some(value.as_os_str().to_string_lossy().into_owned());
            }
            Component::RootDir => absolute = true,
            Component::CurDir => {}
            Component::ParentDir => match parts.last() {
                Some(last) if last != ".." => {
                    parts.pop();
                }
                _ if absolute => {}
                _ => parts.push("..".to_owned()),
            },
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
        }
    }
    (prefix, absolute, parts)
}

fn fold(text: &str) -> String {
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text.to_owned()
    }
}

/// 路径的归一比较键（分隔符统一、折叠 `.`/`..`、Windows 忽略大小写）。
pub(crate) fn normalized_path_key(path: &Path) -> String {
    let (prefix, absolute, parts) = normalized_parts(path);
    let mut out = PathBuf::new();
    if let Some(prefix) = prefix {
        out.push(prefix);
    }
    if absolute {
        out.push(std::path::MAIN_SEPARATOR.to_string());
    }
    for part in parts {
        out.push(part);
    }
    let text = out.to_string_lossy();
    let key = if cfg!(windows) {
        fold(&text.replace('/', "\\"))
    } else {
        text.into_owned()
    };
    if key.is_empty() { ".".to_owned() } else { key }
}

fn is_separator(byte: u8) -> bool {
    byte == b'\\' || byte == b'/'
}

/// `path` 是否等于 `root` 或位于其目录子树内（按归一键 + 目录边界判断）。
pub(crate) fn path_starts_with(path: &Path, root: &Path) -> bool {
    let (key, prefix) = (normalized_path_key(path), normalized_path_key(root));
    if key == prefix {
        return true;
    }
    if !key.starts_with(&prefix) {
        return false;
    }
    // 根路径本身以分隔符结尾（`C:\` / `/`）时任意子路径都在其下；否则必须命中目录边界。
    if prefix
        .as_bytes()
        .last()
        .is_some_and(|byte| is_separator(*byte))
    {
        return true;
    }
    key.as_bytes()
        .get(prefix.len())
        .is_some_and(|byte| is_separator(*byte))
}

/// 两条路径是否指向同一位置（归一键相等）。
pub(crate) fn path_eq(a: &Path, b: &Path) -> bool {
    normalized_path_key(a) == normalized_path_key(b)
}

/// `path` 相对 `root` 的路径（按归一后的规范组件配对；不在 `root` 下返回 `None`）。
pub(crate) fn relative_under(path: &Path, root: &Path) -> Option<PathBuf> {
    let (path_prefix, path_abs, path_parts) = normalized_parts(path);
    let (root_prefix, root_abs, root_parts) = normalized_parts(root);
    if fold(path_prefix.as_deref().unwrap_or("")) != fold(root_prefix.as_deref().unwrap_or(""))
        || path_abs != root_abs
        || path_parts.len() < root_parts.len()
    {
        return None;
    }
    if !root_parts
        .iter()
        .zip(&path_parts)
        .all(|(root, part)| fold(root) == fold(part))
    {
        return None;
    }
    let mut rest = PathBuf::new();
    for part in &path_parts[root_parts.len()..] {
        rest.push(part);
    }
    Some(rest)
}

/// 最长前缀匹配所属工作区根（返回调用方传入的原根路径）。
pub(crate) fn workspace_root_for_normalized(
    path: &Path,
    workspaces: &[PathBuf],
) -> Option<PathBuf> {
    workspaces
        .iter()
        .filter(|root| path_starts_with(path, root))
        .max_by_key(|root| normalized_path_key(root).len())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_folds_dot_segments_separators_and_respects_boundaries() {
        let root = Path::new(r"C:\Docs\Ws");
        let mixed = Path::new(r"c:/docs/ws/sub/../Doc/a.md");
        assert!(path_starts_with(mixed, root));
        assert!(path_eq(mixed, Path::new(r"C:\Docs\Ws\Doc\a.md")));
        assert_eq!(
            relative_under(mixed, root),
            Some(PathBuf::from("Doc").join("a.md"))
        );
        assert!(
            !path_starts_with(Path::new(r"C:\Docs\Ws2\a.md"), root),
            "sibling prefix must not match"
        );
        assert_eq!(
            workspace_root_for_normalized(mixed, &[root.to_path_buf()]),
            Some(root.to_path_buf())
        );
        assert_eq!(relative_under(root, root), Some(PathBuf::new()));
        #[cfg(windows)]
        assert!(
            path_starts_with(Path::new(r"c:\docs\a.md"), Path::new(r"C:\")),
            "drive root prefix matches subpaths"
        );
        assert!(!path_starts_with(Path::new("."), Path::new("..")));
    }
}
