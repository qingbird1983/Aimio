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

/// 翻译引擎缓存域：免费源与大模型译文质量不同，物理分域、互不混用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranslationDomain {
    Free,
    Model,
}

impl TranslationDomain {
    pub fn as_str(self) -> &'static str {
        match self {
            TranslationDomain::Free => aimio_translate::DOMAIN_FREE,
            TranslationDomain::Model => aimio_translate::DOMAIN_MODEL,
        }
    }
}

/// 当前翻译引擎属于哪个缓存域（mock / 未配置免费源按大模型域处理）。
pub fn translation_domain(config: &Config, mock: bool) -> TranslationDomain {
    if !mock
        && config.features.translation.engine == TranslationEngine::Free
        && free_source(config).is_some()
    {
        TranslationDomain::Free
    } else {
        TranslationDomain::Model
    }
}

/// 文档所属的缓存桶：最长前缀工作区哈希；不属于任何工作区为 `_loose`。
pub fn cache_bucket_for(document: &Path, workspaces: &[PathBuf]) -> String {
    crate::path::workspace_root_for(document, workspaces)
        .map(|root| aimio_translate::workspace_cache_bucket(&root))
        .unwrap_or_else(|| aimio_translate::LOOSE_BUCKET.to_owned())
}

/// 文档在指定缓存根/工作区/引擎域下的译文缓存文件路径。
pub fn translation_cache_path(
    cache_root: &Path,
    document: &Path,
    workspaces: &[PathBuf],
    domain: TranslationDomain,
) -> PathBuf {
    let bucket = cache_bucket_for(document, workspaces);
    aimio_translate::cache_path(cache_root, &bucket, domain.as_str(), document)
}

/// 载入文档对应的译文缓存与缓存文件路径（按工作区桶与当前引擎域定位）。
pub fn load_document_cache(
    cache_root: &Path,
    document: &Path,
    workspaces: &[PathBuf],
    domain: TranslationDomain,
) -> (TranslationCache, PathBuf) {
    let bucket = cache_bucket_for(document, workspaces);
    aimio_translate::load_cache(cache_root, &bucket, domain.as_str(), document)
}

/// 删除某个工作区在译文缓存里的整个桶目录（`cache/translation/ws-<hash>/`）。
pub fn remove_workspace_cache_bucket(cache_root: &Path, root: &Path) {
    let bucket = aimio_translate::workspace_cache_bucket(root);
    let dir = cache_root
        .join(aimio_translate::TRANSLATION_DIR)
        .join(bucket);
    if dir.is_dir() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// 载入的文档状态（文本由 `App.source`/`editor` 持有，避免第四份全文副本）。
pub enum Document {
    Loaded {
        name: String,
    },
    /// 后台读盘中（先显示页面骨架，读盘结果落地后转 `Loaded`/`Failed`）。
    Loading {
        name: String,
    },
    Failed {
        name: String,
        error: String,
    },
    None,
}

/// 读文档原文（读盘与解码由异步载入线程调用；失败返回错误文案，不 panic）。
pub fn read_text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| error.to_string())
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
        };
        assert_eq!(save_target(&loaded, Some(path)), Some(path.to_path_buf()));
        assert_eq!(save_target(&Document::None, Some(path)), None);
        assert_eq!(
            save_target(
                &Document::Loading {
                    name: "doc.md".into()
                },
                Some(path)
            ),
            None
        );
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
        assert_eq!(
            translation_domain(&config, false),
            TranslationDomain::Free,
            "免费源引擎落在 free 域"
        );
        assert_eq!(
            translation_domain(&config, true),
            TranslationDomain::Model,
            "mock 演示走模型域"
        );
        config.features.translation.engine = TranslationEngine::Model;
        assert_eq!(translation_domain(&config, false), TranslationDomain::Model);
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
    fn translation_cache_is_bucketed_by_workspace_and_separated_by_domain() {
        let base = std::env::temp_dir().join(format!("aimio-domain-bucket-{}", std::process::id()));
        let workspace_root = base.join("ws");
        let inside = workspace_root.join("a.md");
        let outside = base.join("loose.md");
        let cache_root = base.join("cache");

        let inside_free = translation_cache_path(
            &cache_root,
            &inside,
            std::slice::from_ref(&workspace_root),
            TranslationDomain::Free,
        );
        let inside_model = translation_cache_path(
            &cache_root,
            &inside,
            std::slice::from_ref(&workspace_root),
            TranslationDomain::Model,
        );
        let outside_model = translation_cache_path(
            &cache_root,
            &outside,
            std::slice::from_ref(&workspace_root),
            TranslationDomain::Model,
        );
        let bucket = aimio_translate::workspace_cache_bucket(&workspace_root);
        assert_eq!(
            inside_free.parent(),
            Some(
                cache_root
                    .join("translation")
                    .join(&bucket)
                    .join("free")
                    .as_path()
            )
        );
        assert_eq!(
            inside_model.parent(),
            Some(
                cache_root
                    .join("translation")
                    .join(&bucket)
                    .join("model")
                    .as_path()
            )
        );
        assert_ne!(inside_free, inside_model, "免费源与大模型不能共用缓存文件");
        assert_eq!(
            outside_model.parent(),
            Some(
                cache_root
                    .join("translation")
                    .join("_loose")
                    .join("model")
                    .as_path()
            )
        );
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
