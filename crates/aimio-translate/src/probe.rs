//! 设置页后台探测的纯请求逻辑：模型列表、连通测试、免费源测试、模型目录缓存。
//! 线程/mpsc/waker 与界面事件映射由 App 适配；错误文案由 App 映射。

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::catalog::{self, Catalog, CatalogError};
use crate::free::{self, FreeSource};
use crate::openai::OpenAiCompatible;
use crate::provider::{CancelToken, ProviderError, TranslationProvider, TranslationRequest};

/// 目录缓存文件:`{cache_dir}/models-dev.json`(不随译文缓存清理)。
pub fn catalog_path() -> Option<PathBuf> {
    aimio_config::cache_dir().map(|dir| dir.join("models-dev.json"))
}

/// 目录缓存年龄天数(无时间戳时 None)。
pub fn catalog_age_days(catalog: &Catalog) -> Option<u64> {
    let fetched = catalog.fetched_at?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(now.saturating_sub(fetched) / 86_400)
}

/// 读取本地模型目录缓存（文件不存在/损坏返回默认空目录）。
pub fn load_catalog(path: Option<&Path>) -> Catalog {
    path.map(catalog::load_cache).unwrap_or_default()
}

/// 拉取 models.dev 目录并写回缓存文件。
///
/// 缓存写盘失败会上抛（审计 43·7，`CatalogError::Save`）：吞掉会让 UI 误报
/// 「目录已更新」，重启后回退旧缓存且无任何诊断线索。
pub fn refresh_catalog(proxy: Option<&str>, path: Option<&Path>) -> Result<Catalog, CatalogError> {
    let (catalog, raw, _) = catalog::fetch(proxy)?;
    if let Some(path) = path {
        catalog::save_cache(path, &catalog, &raw).map_err(|error| match error {
            CatalogError::Io(io) => CatalogError::Save(io),
            other => other,
        })?;
    }
    Ok(catalog)
}

/// 获取可用模型列表（编辑对话框「获取模型」）。
pub fn fetch_models(
    base_url: String,
    api_key: String,
    proxy: Option<&str>,
) -> Result<Vec<String>, ProviderError> {
    let provider = OpenAiCompatible::new(base_url, api_key, "test").with_proxy(proxy);
    provider.list_models()
}

/// 连接测试：列出模型数量与耗时（毫秒）。
pub fn test_connection(
    base_url: String,
    api_key: String,
    proxy: Option<&str>,
) -> Result<(usize, u128), ProviderError> {
    let provider = OpenAiCompatible::new(base_url, api_key, "test").with_proxy(proxy);
    let started = Instant::now();
    provider
        .list_models()
        .map(|models| (models.len(), started.elapsed().as_millis()))
}

/// 免费源连通测试：发一句短文本并返回去掉首尾空白的译文。
pub fn test_free_source(source: FreeSource, proxy: Option<&str>) -> Result<String, ProviderError> {
    let provider = free::build(source, proxy);
    let request = TranslationRequest::to_chinese("Hello, world.");
    let cancel = CancelToken::new();
    provider
        .translate(&request, &cancel, &mut |_| {})
        .map(|text| text.trim().to_owned())
}

/// 模型连通测试：用当前模型发一句短文本并返回译文。
pub fn test_model(
    base_url: String,
    api_key: String,
    model: String,
    disable_reasoning: bool,
    proxy: Option<&str>,
) -> Result<String, ProviderError> {
    let provider = OpenAiCompatible::new(base_url, api_key, model)
        .with_proxy(proxy)
        .disable_reasoning(disable_reasoning);
    let request = TranslationRequest::to_chinese("Hello, world.");
    let cancel = CancelToken::new();
    provider
        .translate(&request, &cancel, &mut |_| {})
        .map(|text| text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_age_is_none_without_timestamp() {
        let mut catalog = Catalog::default();
        assert_eq!(catalog_age_days(&catalog), None);
        catalog.fetched_at = Some(0);
        assert!(catalog_age_days(&catalog).is_some());
    }
}
