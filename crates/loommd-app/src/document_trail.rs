//! 文档面包屑链：工作区根 → 各级目录（可点）→ 文件名（不可点）。

use std::path::{Path, PathBuf};

/// 文档的面包屑链；每项是 `(显示名, 可点击的目录)`，文件名一项的目录为 `None`。
///
/// 文档不在任何工作区里时退回「所在目录名 + 文件名」，目录仍可点（进入它的宫格）。
pub(crate) fn document_trail(
    document: &Path,
    workspaces: &[PathBuf],
) -> Vec<(String, Option<PathBuf>)> {
    let name = document
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| document.display().to_string());

    let Some(root) = workspaces
        .iter()
        .filter(|root| document.starts_with(root.as_path()))
        .max_by_key(|root| root.as_os_str().len())
    else {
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
    let Ok(relative) = document.strip_prefix(root) else {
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
