//! 文档面包屑链：工作区根 → 各级目录（可点）→ 文件名（不可点）。

use std::path::{Path, PathBuf};

/// 面包屑链缓存条目:(文档路径, 工作区列表, 链)——顶栏按 (文档路径, 工作区)
/// 键控每帧复用（审计 16·7）。
pub(crate) type TrailCacheEntry = (PathBuf, Vec<PathBuf>, Vec<(String, Option<PathBuf>)>);

/// 文档的面包屑链；每项是 `(显示名, 可点击的目录)`，文件名一项的目录为 `None`。
///
/// 文档不在任何工作区里时退回「所在目录名 + 文件名」，目录仍可点（进入它的宫格）。
pub(crate) fn document_trail(
    document: &Path,
    workspaces: &[PathBuf],
) -> Vec<(String, Option<PathBuf>)> {
    // `workspace_root_for` 返回规范化后的根(Windows 带 `\\?\` 前缀);文档这边也先规范化,
    // 否则 `strip_prefix` 永远匹配不上,路径只剩工作区根。
    let document = document
        .canonicalize()
        .unwrap_or_else(|_| document.to_path_buf());
    let document = document.as_path();
    let name = document
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| document.display().to_string());

    let Some(root) = crate::workspace::workspace_root_for(document, workspaces) else {
        let parent = document.parent().and_then(|dir| dir.file_name());
        let mut trail = Vec::with_capacity(2);
        if let Some(label) = parent.and_then(|name| name.to_str()) {
            trail.push((label.to_owned(), document.parent().map(Path::to_path_buf)));
        }
        trail.push((name, None));
        return trail;
    };

    let root_label = root
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string());
    let mut trail = vec![(root_label, Some(root.clone()))];
    let Ok(relative) = document.strip_prefix(&root) else {
        return trail;
    };
    let components: Vec<_> = relative.components().collect();
    let mut current = root.clone();
    for (index, component) in components.iter().enumerate() {
        let std::path::Component::Normal(part) = component else {
            continue;
        };
        current.push(part);
        let last = index + 1 == components.len();
        trail.push((
            part.to_string_lossy().into_owned(),
            (!last).then(|| current.clone()),
        ));
    }
    trail
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_each_level_from_the_workspace_root() {
        let root = PathBuf::from("ws");
        let trail = document_trail(Path::new("ws/docs/guide/a.md"), &[root]);

        let labels: Vec<&str> = trail.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, ["ws", "docs", "guide", "a.md"]);
        assert_eq!(trail[0].1.as_deref(), Some(Path::new("ws")));
        assert_eq!(trail[1].1.as_deref(), Some(Path::new("ws/docs")));
        assert_eq!(trail[2].1.as_deref(), Some(Path::new("ws/docs/guide")));
        assert_eq!(trail[3].1, None, "文件名不进入宫格");
    }

    #[test]
    fn a_canonical_workspace_root_still_lists_the_document() {
        // `workspace_root_for` 返回 canonical 根(Windows 带 `\\?\`);文档按原路径传入时
        // 也必须能拆出完整层级,否则打开正文后面包屑只剩工作区名。
        let root = std::env::temp_dir().join(format!("aimio-trail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs").join("a.md"), "").unwrap();
        let file = root.join("docs").join("a.md");
        let workspace = crate::workspace::workspace_root_for(&file, std::slice::from_ref(&root))
            .expect("workspace root");

        let trail = document_trail(&file, &[workspace]);
        let labels: Vec<&str> = trail.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels.len(), 3, "root → docs → a.md: {labels:?}");
        assert_eq!(labels[2], "a.md");
        assert_eq!(
            trail[1].1.as_deref(),
            Some(root.join("docs").canonicalize().unwrap().as_path())
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn uses_the_longest_workspace_root() {
        let trail = document_trail(
            Path::new("ws/docs/a.md"),
            &[PathBuf::from("ws"), PathBuf::from("ws/docs")],
        );

        let labels: Vec<&str> = trail.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, ["docs", "a.md"]);
        assert_eq!(trail[0].1.as_deref(), Some(Path::new("ws/docs")));
    }

    #[test]
    fn falls_back_to_parent_outside_workspaces() {
        let trail = document_trail(Path::new("other/a.md"), &[PathBuf::from("ws")]);

        let labels: Vec<&str> = trail.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, ["other", "a.md"]);
        assert_eq!(trail[0].1.as_deref(), Some(Path::new("other")));
        assert_eq!(trail[1].1, None);
    }
}
