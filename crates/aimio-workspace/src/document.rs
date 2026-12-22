//! 文档载入与缓存目录规则（纯逻辑，不碰 UI）。

use std::path::{Path, PathBuf};

/// 译文缓存目录:配置目录下的 `cache/`;配置目录不可用时退回文档同目录(旧行为)。
pub fn cache_dir_for(document: &Path) -> PathBuf {
    aimio_config::cache_dir()
        .or_else(|| document.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 载入的文档。
pub enum Document {
    Loaded { name: String, text: String },
    Failed { name: String, error: String },
    None,
}

/// 同步读入文档;路径为空或读取失败都只是状态,不 panic。
pub fn load(path: Option<&Path>) -> Document {
    let Some(path) = path else {
        return Document::None;
    };
    let name = path.display().to_string();
    match std::fs::read_to_string(path) {
        Ok(text) => Document::Loaded { name, text },
        Err(error) => Document::Failed {
            name,
            error: error.to_string(),
        },
    }
}
