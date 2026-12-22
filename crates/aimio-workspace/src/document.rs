//! 文档加载、缓存目录/作用域与保存判定规则（纯逻辑，不碰 UI）。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use aimio_config::{Config, TranslationEngine};
use aimio_translate::{FREE_FORMAT_VERSION, PROMPT_VERSION, TranslationCache};

/// 译文缓存目录:配置目录下的 `cache/`;配置目录不可用时退回文档同目录(旧行为)。
pub fn cache_dir_for(document: &Path) -> PathBuf {
    aimio_config::cache_dir()
        .or_else(|| document.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 载入文档对应的译文缓存与缓存文件路径（目录规则来自 [`cache_dir_for`]）。
pub fn load_document_cache(document: &Path) -> (TranslationCache, PathBuf) {
    aimio_translate::load_cache(&cache_dir_for(document), document)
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

/// 保存目标:只有成功读入的文档才有——读取失败时保存等于用空内容覆盖原文件。
pub fn save_target(document: &Document, path: Option<&Path>) -> Option<PathBuf> {
    match (document, path) {
        (Document::Loaded { .. }, Some(path)) => Some(path.to_path_buf()),
        _ => None,
    }
}

/// 外部修改检测（审计 18·3）：磁盘 mtime 与载入基线不一致时拒绝覆盖。
/// 基线缺失或读不到当前 mtime 时不拦截（保持原语义）。
pub fn modified_since(path: &Path, baseline: Option<SystemTime>) -> bool {
    let Some(baseline) = baseline else {
        return false;
    };
    std::fs::metadata(path)
        .ok()
        .and_then(|metadata| metadata.modified().ok())
        .is_some_and(|current| current != baseline)
}

/// 当前选择的免费源(配置;M5 设置页可改)。
fn free_source(config: &Config) -> Option<aimio_translate::FreeSource> {
    if config.features.translation.engine != TranslationEngine::Free {
        return None;
    }
    config
        .features
        .translation
        .free_source
        .as_deref()
        .and_then(aimio_translate::FreeSource::from_id)
}

/// 缓存作用域:免费源 `free/{id}/fmt-v{N}`;模型 `{provider_id}/{model_id}/prompt-v{N}`。
///
/// 带上实例 ID,同预设的两个账号即使模型同名也互不命中;mock provider 用独立作用域,
/// 演示产物不污染真实模型的缓存。免费源与模型各自独立,切回旧引擎仍命中旧译文。
pub fn cache_scope(config: &Config, mock: bool, env_model: Option<&str>) -> String {
    if mock {
        return format!("mock/prompt-v{PROMPT_VERSION}");
    }
    if let Some(source) = free_source(config) {
        return format!(
            "translation/free/{}/fmt-v{FREE_FORMAT_VERSION}",
            source.id()
        );
    }
    let selection = config
        .translation_selection()
        .map(|(provider, model)| (provider.id.as_str(), model.id.as_str()));
    model_cache_scope(selection, env_model)
}

/// 迁移前的旧作用域,只读回退(新译文仍写当前作用域):
/// - 免费源:`free/{id}/fmt-v{N}`;
/// - 模型:`{provider}/{model}/prompt-v{N}` 与 v1 的 `{model}/prompt-v{N}`。
///
/// 选免费源时不回退旧模型缓存——不能拿模型译文冒充免费源译文。
pub fn legacy_cache_scopes(config: &Config, mock: bool) -> Vec<String> {
    if mock {
        return Vec::new();
    }
    let mut scopes = Vec::new();
    if config.features.translation.engine == TranslationEngine::Free {
        if let Some(source) = free_source(config) {
            scopes.push(format!("free/{}/fmt-v{FREE_FORMAT_VERSION}", source.id()));
        }
        return scopes;
    }
    if let Some((provider, model)) = config.translation_selection() {
        scopes.push(format!(
            "{}/{}/prompt-v{PROMPT_VERSION}",
            provider.id, model.id
        ));
    }
    if let Some(legacy) = config.features.translation.legacy_scope_model.as_ref()
        && config.features.translation.model.as_ref() == Some(legacy)
    {
        scopes.push(format!("{}/prompt-v{PROMPT_VERSION}", legacy.model_id));
    }
    scopes
}

/// 模型作用域:env 模型覆盖时进 `env/` 段(与配置模型隔离;原版口径)。
fn model_cache_scope(selection: Option<(&str, &str)>, env_model: Option<&str>) -> String {
    let env_model = env_model.filter(|model| !model.is_empty());
    match (selection, env_model) {
        (Some((provider_id, _)), Some(model_id)) => {
            format!("translation/{provider_id}/{model_id}/prompt-v{PROMPT_VERSION}")
        }
        (None, Some(model_id)) => format!("translation/env/{model_id}/prompt-v{PROMPT_VERSION}"),
        (Some((provider_id, model_id)), None) => {
            format!("translation/{provider_id}/{model_id}/prompt-v{PROMPT_VERSION}")
        }
        (None, None) => format!("translation/unconfigured/prompt-v{PROMPT_VERSION}"),
    }
}

/// 记入最近打开并置顶（秒级时间戳规则；配置写回由 App 触发）。
pub fn remember_document(config: &mut Config, path: &Path) {
    let opened_at = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);
    config.remember_document(&path.display().to_string(), opened_at);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_target_requires_a_loaded_document() {
        let path = Path::new("doc.md");
        let loaded = Document::Loaded {
            name: "doc.md".into(),
            text: "hi".into(),
        };
        assert_eq!(save_target(&loaded, Some(path)), Some(path.to_path_buf()));
        assert_eq!(save_target(&Document::None, Some(path)), None);
        assert_eq!(
            save_target(
                &Document::Failed {
                    name: "doc.md".into(),
                    error: "boom".into()
                },
                Some(path)
            ),
            None
        );
    }

    #[test]
    fn modified_since_compares_baseline_with_current_mtime() {
        let dir = std::env::temp_dir().join(format!("aimio-mtime-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.md");
        std::fs::write(&file, "one").unwrap();
        let baseline = std::fs::metadata(&file)
            .and_then(|meta| meta.modified())
            .ok();
        assert!(!modified_since(&file, baseline), "unchanged mtime passes");
        assert!(
            !modified_since(&file, None),
            "missing baseline never blocks save"
        );
        assert!(
            !modified_since(&dir.join("missing.md"), baseline),
            "unreadable target never blocks save"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_scope_isolates_mock_free_model_and_env_sources() {
        let mut config = Config::default();
        assert_eq!(
            cache_scope(&config, true, None),
            format!("mock/prompt-v{PROMPT_VERSION}")
        );
        assert_eq!(
            cache_scope(&config, false, None),
            format!("translation/unconfigured/prompt-v{PROMPT_VERSION}")
        );
        assert_eq!(
            cache_scope(&config, false, Some("env-model")),
            format!("translation/env/env-model/prompt-v{PROMPT_VERSION}")
        );
        assert!(legacy_cache_scopes(&config, true).is_empty());

        config.features.translation.engine = TranslationEngine::Free;
        config.features.translation.free_source = Some("microsoft".into());
        let scope = cache_scope(&config, false, Some("env-model"));
        assert!(
            scope.starts_with("translation/free/"),
            "free scope: {scope}"
        );
        let legacy = legacy_cache_scopes(&config, false);
        assert_eq!(legacy.len(), 1);
        assert!(legacy[0].starts_with("free/"), "free legacy: {legacy:?}");
    }

    #[test]
    fn env_model_override_enters_env_scope_and_unconfigured_is_isolated() {
        let with_cfg = model_cache_scope(Some(("deepseek", "deepseek-flash")), Some("custom-m"));
        assert!(with_cfg.contains("custom-m"), "{with_cfg}");
        let env_only = model_cache_scope(None, Some("custom-m"));
        assert!(env_only.contains("custom-m"), "{env_only}");
        let scope = model_cache_scope(None, None);
        assert!(scope.contains("unconfigured"), "{scope}");
    }

    #[test]
    fn remember_document_records_timestamp_and_moves_to_front() {
        let mut config = Config::default();
        remember_document(&mut config, Path::new("a.md"));
        remember_document(&mut config, Path::new("b.md"));
        assert_eq!(config.recent.len(), 2);
        assert_eq!(config.recent[0].path, "b.md");
        assert!(config.recent[0].opened_at > 0);
    }
}
