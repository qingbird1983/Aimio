//! 内容显示过滤的 App 适配：纯逻辑在 `aimio-workspace::filter`，这里只收集输入并写回句柄。

use std::path::{Path, PathBuf};

use crate::app::App;

pub(crate) use aimio_workspace::WorkspaceFilter as Visibility;

/// 保证 `App::visibility.visible` 与当前格式 / 例外 / 扫描代次一致。
pub(crate) fn ensure_visible(app: &mut App) {
    let formats = app.config.display.library.formats.clone();
    let mut locators: Vec<PathBuf> = Vec::new();
    if let Some(dir) = app.gallery_stack.last() {
        locators.push(dir.clone());
    }
    if let Some(dir) = app.document_path.as_deref().and_then(Path::parent) {
        locators.push(dir.to_path_buf());
    }
    app.visibility
        .sync(app.scan_epoch, &formats, &locators, &app.scanned);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_visible_follows_formats_current_dir_and_new_folder_exception() {
        let root = std::env::temp_dir().join(format!("aimio-filter-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("empty")).unwrap();
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("a.md"), "# A\n").unwrap();
        std::fs::write(root.join("sub/b.md"), "# B\n").unwrap();

        let mut app = crate::boot::offscreen("document", None, Some(root.clone()), false);
        let root_plain = crate::workspace::plain(&root);
        fn top_names(app: &App, root: &Path) -> Vec<String> {
            app.visibility
                .visible
                .iter()
                .find(|(dir, _)| dir == root)
                .map(|(_, outcome)| {
                    outcome
                        .entries
                        .iter()
                        .map(|entry| entry.name.clone())
                        .collect()
                })
                .unwrap_or_default()
        }

        ensure_visible(&mut app);
        assert_eq!(top_names(&app, &root_plain), ["sub", "a.md"]);

        // 当前目录（空目录）例外：自身与祖先链保留可见。
        app.gallery_stack.push(root_plain.join("empty"));
        ensure_visible(&mut app);
        assert_eq!(top_names(&app, &root_plain), ["empty", "sub", "a.md"]);

        // 新建目录登记例外（创建后即保留，不因空目录被过滤）。
        app.create_folder(root_plain.clone());
        assert_eq!(app.visibility.keep_dirs.len(), 1);

        // 格式全不选：可见树为空（例外也不保留）。
        app.config.display.library.formats.clear();
        ensure_visible(&mut app);
        assert!(top_names(&app, &root_plain).is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }
}
