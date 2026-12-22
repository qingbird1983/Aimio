//! 保存写盘与另存目标规则（纯逻辑，不碰 UI）。
//!
//! 保存是所有者显式动作,也是唯一会写原文的路径——翻译与导出只产出派生文件
//! (见 roadmap §4 决策日志;与原 Aimio 口径一致)。

use std::path::{Path, PathBuf};

/// 把 `text` 写到 `path`。保存原文与导出译文共用。
///
/// 走 `aimio_config::write_atomic`(同目录唯一临时文件 → fsync → 改名覆盖):
/// 保存是唯一写原文的路径,不能先截断再写,也不能多窗口共用固定临时名。
pub fn write_document(path: &Path, text: &str) -> std::io::Result<()> {
    aimio_config::write_atomic(path, text.as_bytes())
}

/// 另存目标不合法（自动补 `.md` 后的目标已存在，不能静默覆盖）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveAsError {
    TargetExists,
}

/// 另存目标规整：非 Markdown 时自动补 `.md`；改写后的目标若已存在返回冲突错误
/// （原路径的覆盖确认由文件对话框负责）。
pub fn plan_save_as(path: PathBuf) -> Result<PathBuf, SaveAsError> {
    if crate::scan::is_markdown(&path) {
        return Ok(path);
    }
    let chosen = path.clone();
    let mut path = path;
    path.set_extension("md");
    if path != chosen && path.exists() {
        return Err(SaveAsError::TargetExists);
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_save_as_keeps_markdown_and_appends_extension_otherwise() {
        assert_eq!(
            plan_save_as(PathBuf::from("notes.md")).unwrap(),
            PathBuf::from("notes.md")
        );
        assert_eq!(
            plan_save_as(PathBuf::from("notes")).unwrap(),
            PathBuf::from("notes.md")
        );
        assert_eq!(
            plan_save_as(PathBuf::from("notes.txt")).unwrap(),
            PathBuf::from("notes.md")
        );
    }

    #[test]
    fn plan_save_as_rejects_existing_rewritten_target() {
        let dir = std::env::temp_dir().join(format!("aimio-save-as-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("notes.md");
        std::fs::write(&target, "keep me").unwrap();

        let err = plan_save_as(dir.join("notes")).unwrap_err();
        assert_eq!(err, SaveAsError::TargetExists);
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep me");

        // 已是 Markdown 的原路径由对话框确认覆盖，这里不拦截。
        assert_eq!(plan_save_as(target.clone()).unwrap(), target);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_document_writes_through_atomic_path() {
        let dir = std::env::temp_dir().join(format!("aimio-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.md");
        write_document(&file, "# 标题\n正文").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "# 标题\n正文");
        write_document(&file, "覆盖").unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "覆盖");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
