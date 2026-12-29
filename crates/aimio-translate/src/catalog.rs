//! models.dev 模型目录：手动更新拉取 → 解析 → 用户目录缓存（Q-038）。
//!
//! 目录不随安装包分发；首次为空，设置页点「更新模型目录」才拉取
//! `https://models.dev/api.json`，缓存在 `{cache_dir}/models-dev.json`。
//! 启动只读缓存，不自动联网。

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 官方目录地址（公开、无鉴权）。
pub const CATALOG_URL: &str = "https://models.dev/api.json";
/// 响应大小上限：全量约 6MB，留到 8MB。
pub const MAX_CATALOG_BYTES: usize = 8 * 1024 * 1024;

/// 目录读写 / 拉取失败。
#[derive(Debug)]
pub enum CatalogError {
    Io(std::io::Error),
    /// 目录已拉取成功，但缓存写盘失败（审计 43·7）：单独标记供 UI 明示
    /// 「拉取成功但未落地」，否则表现为「拉取老是不生效」且无诊断线索。
    Save(std::io::Error),
    Http(String),
    Json(serde_json::Error),
    TooLarge,
    Empty,
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "catalog io error: {error}"),
            Self::Save(error) => write!(f, "catalog fetched but cache save failed: {error}"),
            Self::Http(detail) => write!(f, "catalog fetch failed: {detail}"),
            Self::Json(error) => write!(f, "catalog json error: {error}"),
            Self::TooLarge => write!(f, "catalog response exceeds {MAX_CATALOG_BYTES} bytes"),
            Self::Empty => write!(f, "catalog has no usable model entries"),
        }
    }
}

impl std::error::Error for CatalogError {}

impl From<std::io::Error> for CatalogError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<serde_json::Error> for CatalogError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// 目录里的一个模型（只取设置页要展示 / 回填的字段）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogModel {
    /// models.dev 的供应商键（如 `deepseek`）。
    pub vendor_key: String,
    pub vendor_name: String,
    /// 供应商接口基址（如 `https://api.deepseek.com`）。
    pub base_url: Option<String>,
    /// 模型 ID（如 `deepseek-flash`）。
    pub id: String,
    /// 目录给的显示名。
    pub name: Option<String>,
    pub context_window: Option<u32>,
    pub max_output: Option<u32>,
    /// 推理等级（`low` / `medium` / `high` 等）；空表示目录未声明。
    pub reasoning: Vec<String>,
    pub attachment: bool,
    pub input_modalities: Vec<String>,
}

impl CatalogModel {
    pub fn supports_image(&self) -> bool {
        self.input_modalities.iter().any(|item| item == "image")
    }

    pub fn supports_pdf(&self) -> bool {
        self.attachment
            || self
                .input_modalities
                .iter()
                .any(|item| item == "pdf" || item == "document")
    }
}

/// 解析后的目录。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Catalog {
    pub models: Vec<CatalogModel>,
    pub vendor_count: usize,
    /// 拉取时刻（Unix 秒）；来自缓存时是缓存里记的值。
    pub fetched_at: Option<u64>,
}

impl Catalog {
    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }

    pub fn len(&self) -> usize {
        self.models.len()
    }
}

/// 缓存文件结构：保留原始 JSON，升级解析逻辑后不必重新拉取。
#[derive(Serialize, Deserialize)]
struct CacheFile {
    #[serde(rename = "fetchedAt")]
    fetched_at: Option<u64>,
    raw: Value,
}

/// 拉取并解析目录；失败时不覆盖旧缓存。
pub fn fetch(proxy: Option<&str>) -> Result<(Catalog, Value, u64), CatalogError> {
    let builder = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(60)));
    let agent = ureq::Agent::new_with_config(crate::apply_proxy(builder, proxy).build());
    let response = agent
        .get(CATALOG_URL)
        .header("accept", "application/json")
        .call()
        .map_err(|error| CatalogError::Http(error.to_string()))?;
    // 流式限量读:超过上限立即中断,不让异常响应把内存吃满(Q-084)。
    let mut body_bytes = Vec::new();
    let mut reader = response.into_body().into_reader();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| CatalogError::Http(error.to_string()))?;
        if read == 0 {
            break;
        }
        body_bytes.extend_from_slice(&buffer[..read]);
        if body_bytes.len() > MAX_CATALOG_BYTES {
            return Err(CatalogError::TooLarge);
        }
    }
    let body =
        String::from_utf8(body_bytes).map_err(|error| CatalogError::Http(error.to_string()))?;
    let raw: Value = serde_json::from_str(&body)?;
    let mut catalog = parse(&raw)?;
    let fetched_at = now_secs();
    catalog.fetched_at = Some(fetched_at);
    Ok((catalog, raw, fetched_at))
}

/// 从原始 JSON 解析目录；空目录视为错误，避免把坏响应写成"已更新"。
pub fn parse(raw: &Value) -> Result<Catalog, CatalogError> {
    let Some(vendors) = raw.as_object() else {
        return Err(CatalogError::Empty);
    };
    let mut catalog = Catalog::default();
    for (vendor_key, vendor) in vendors {
        let Some(models) = vendor.get("models").and_then(Value::as_object) else {
            continue;
        };
        let vendor_name = vendor
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(vendor_key)
            .to_owned();
        let base_url = vendor.get("api").and_then(Value::as_str).map(str::to_owned);
        let mut used = false;
        for (model_key, model) in models {
            let id = model
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or(model_key)
                .to_owned();
            let limit = model.get("limit");
            let context_window = limit
                .and_then(|limit| limit.get("context"))
                .and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok());
            let max_output = limit
                .and_then(|limit| limit.get("output"))
                .and_then(Value::as_u64)
                .and_then(|value| u32::try_from(value).ok());
            let reasoning = reasoning_levels(model);
            let input_modalities = model
                .get("modalities")
                .and_then(|modalities| modalities.get("input"))
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let attachment = model
                .get("attachment")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            catalog.models.push(CatalogModel {
                vendor_key: vendor_key.clone(),
                vendor_name: vendor_name.clone(),
                base_url: base_url.clone(),
                id,
                name: model.get("name").and_then(Value::as_str).map(str::to_owned),
                context_window,
                max_output,
                reasoning,
                attachment,
                input_modalities,
            });
            used = true;
        }
        if used {
            catalog.vendor_count += 1;
        }
    }
    if catalog.models.is_empty() {
        return Err(CatalogError::Empty);
    }
    Ok(catalog)
}

/// 读取缓存；文件不存在或损坏都视为空目录（不阻断设置页）。
pub fn load_cache(path: &Path) -> Catalog {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Catalog::default();
    };
    let Ok(file) = serde_json::from_str::<CacheFile>(&text) else {
        return Catalog::default();
    };
    let mut catalog = parse(&file.raw).unwrap_or_default();
    catalog.fetched_at = file.fetched_at;
    catalog
}

/// 原子写缓存（临时文件 → fsync → 改名），失败不破坏旧文件。
pub fn save_cache(path: &Path, catalog: &Catalog, raw: &Value) -> Result<(), CatalogError> {
    let file = CacheFile {
        fetched_at: catalog.fetched_at,
        raw: raw.clone(),
    };
    let bytes = serde_json::to_vec(&file)?;
    // aimio_config::write_atomic 自带父目录创建与唯一临时名（Q-082 归一）。
    aimio_config::write_atomic(path, &bytes).map_err(CatalogError::Io)
}

/// 按服务商名称 / 地址筛出目录里的模型。
///
/// 编辑弹窗打开时用一次：左侧“该服务的模型”优先展示这里的条目，
/// 每行的上下文 / 输出 / 推理 / 附件也取自同一份目录。
pub fn vendor_models(catalog: &Catalog, vendor_name: &str, base_url: &str) -> Vec<CatalogModel> {
    let name = normalize(vendor_name);
    catalog
        .models
        .iter()
        .filter(|entry| {
            let name_hit = !name.is_empty()
                && (normalize(&entry.vendor_key) == name || normalize(&entry.vendor_name) == name);
            let base_hit = !base_url.is_empty()
                && entry
                    .base_url
                    .as_deref()
                    .is_some_and(|entry_base| hosts_match(base_url, entry_base));
            name_hit || base_hit
        })
        .cloned()
        .collect()
}

/// 地址匹配按 **host** 判（审计 18·备忘）： host 全等或互为子域（`.` 边界对齐）。
/// 此前的剥分隔符互含匹配会把 `xopenai.com` 误配到 `openai.com` 的官方模型上——
/// `xopenaicom` 包含 `openaicom`，但两个 host 毫无从属关系。
fn hosts_match(user_url: &str, entry_url: &str) -> bool {
    let host = |url: &str| -> String {
        let rest = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
        let authority = rest.split('/').next().unwrap_or_default();
        // IPv6 字面量的 bracket 内冒号不能按端口切（审计 43·44：`rsplit_once(':')`
        // 会把 `[::1]:11434` 切出带 bracket 的 host，与无括号形态永不匹配）。
        if let Some((inner, _)) = authority.strip_prefix('[').and_then(|r| r.split_once(']')) {
            return inner.to_ascii_lowercase();
        }
        authority
            .rsplit_once(':')
            .map(|(host, _)| host)
            .unwrap_or(authority)
            .to_ascii_lowercase()
    };
    let (user, entry) = (host(user_url), host(entry_url));
    if user.is_empty() || entry.is_empty() {
        return false;
    }
    user == entry
        || user
            .strip_suffix(&entry)
            .is_some_and(|prefix| prefix.ends_with('.'))
        || entry
            .strip_suffix(&user)
            .is_some_and(|prefix| prefix.ends_with('.'))
}

/// 归一化供应商名称：小写、去非字母数字。
fn normalize(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// 推理等级：优先 `reasoning_options` 的 effort / budget 表达；
/// 只有 `reasoning: true` 时给空表示"有开关但无等级"。
fn reasoning_levels(model: &Value) -> Vec<String> {
    let Some(options) = model.get("reasoning_options").and_then(Value::as_array) else {
        return Vec::new();
    };
    let effort = options.iter().find(|option| {
        option.get("type").and_then(Value::as_str) == Some("effort")
            && option.get("values").and_then(Value::as_array).is_some()
    });
    let budget = options.iter().find(|option| {
        option.get("type").and_then(Value::as_str) == Some("budget_tokens")
            && option.get("values").and_then(Value::as_array).is_some()
    });
    if let Some(values) = effort
        .and_then(|option| option.get("values"))
        .and_then(Value::as_array)
    {
        let levels: Vec<String> = values
            .iter()
            .filter_map(Value::as_str)
            .filter(|value| !value.is_empty() && *value != "none")
            .map(str::to_owned)
            .collect();
        if !levels.is_empty() {
            return levels;
        }
    }
    if let Some(values) = budget
        .and_then(|option| option.get("values"))
        .and_then(Value::as_array)
    {
        let count = values
            .iter()
            .filter(|value| value.as_u64().is_some_and(|value| value > 0))
            .count();
        if count >= 2 {
            return ["low", "medium", "high"]
                .into_iter()
                .take(count.min(3))
                .map(str::to_owned)
                .collect();
        }
    }
    Vec::new()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        serde_json::json!({
            "deepseek": {
                "id": "deepseek",
                "name": "DeepSeek",
                "api": "https://api.deepseek.com",
                "models": {
                    "deepseek-flash": {
                        "id": "deepseek-flash",
                        "name": "DeepSeek V4.1 Flash 1017",
                        "attachment": true,
                        "reasoning": true,
                        "limit": { "context": 1050000, "output": 393216 },
                        "modalities": { "input": ["text", "image"] },
                        "reasoning_options": [
                            { "type": "toggle" },
                            { "type": "effort", "values": ["none", "low", "medium", "high", "max"] }
                        ]
                    },
                    "deepseek-v4-pro": {
                        "id": "deepseek-v4-pro",
                        "name": "DeepSeek V4 Pro",
                        "limit": { "context": 1050000, "output": 393216 }
                    }
                }
            },
            "empty-vendor": { "name": "Empty" }
        })
    }

    #[test]
    fn parses_models_and_metadata() {
        let catalog = parse(&sample()).unwrap();
        assert_eq!(catalog.len(), 2);
        assert_eq!(catalog.vendor_count, 1);
        let deepseek = vendor_models(&catalog, "DeepSeek", "https://api.deepseek.com");
        let flash = deepseek
            .iter()
            .find(|entry| entry.id == "deepseek-flash")
            .unwrap();
        assert_eq!(flash.name.as_deref(), Some("DeepSeek V4.1 Flash 1017"));
        assert_eq!(flash.context_window, Some(1_050_000));
        assert_eq!(flash.max_output, Some(393_216));
        assert_eq!(flash.reasoning, ["low", "medium", "high", "max"]);
        assert!(flash.supports_image());
        assert!(flash.supports_pdf());
    }

    #[test]
    fn rejects_empty_catalogs() {
        assert!(matches!(
            parse(&serde_json::json!({})),
            Err(CatalogError::Empty)
        ));
        assert!(matches!(
            parse(&serde_json::json!({ "v": { "models": {} } })),
            Err(CatalogError::Empty)
        ));
    }

    #[test]
    fn cache_round_trips_and_survives_corruption() {
        let path = std::env::temp_dir().join(format!(
            "aimio-catalog-{}-{}.json",
            std::process::id(),
            now_secs()
        ));
        let mut catalog = parse(&sample()).unwrap();
        catalog.fetched_at = Some(123);
        save_cache(&path, &catalog, &sample()).unwrap();

        let loaded = load_cache(&path);
        assert_eq!(loaded, catalog);

        std::fs::write(&path, "{not json").unwrap();
        assert!(load_cache(&path).is_empty());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn host_match_requires_a_domain_boundary() {
        // 合法：host 全等 / 用户填根域 / 用户填子域。
        assert!(hosts_match(
            "https://api.deepseek.com/v1",
            "https://api.deepseek.com"
        ));
        assert!(hosts_match(
            "https://openai.com",
            "https://api.openai.com/v1"
        ));
        assert!(hosts_match(
            "https://api.openai.com/v1",
            "https://openai.com"
        ));
        // 误配边界：`xopenai.com` 不是 `openai.com` 的从属域(审计 18·备忘)。
        assert!(!hosts_match("https://xopenai.com", "https://openai.com"));
        assert!(!hosts_match(
            "https://notdeepseek.com",
            "https://deepseek.com"
        ));
        // 端口与 scheme 不参与。
        assert!(hosts_match("http://127.0.0.1:11434", "127.0.0.1"));
    }
}
