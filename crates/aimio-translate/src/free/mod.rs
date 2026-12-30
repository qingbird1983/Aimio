//! 内置免费翻译源：匿名、无需 API key，供「文档要求不高」时使用。
//!
//! 免费源都是非公开网页接口（Microsoft Edge 翻译 / 腾讯 TranSmart），可能随产品更新
//! 失效；失败按段处理，不影响整篇。Markdown 结构由 [`markup`] 保护，只送自然语言。

mod google;
mod markup;
mod microsoft;

use std::io::Read as _;

use crate::provider::{ProviderError, TranslationProvider};

/// 结构保护格式版本；模板有实质变更时 +1，让旧译文缓存不再命中。
pub const FREE_FORMAT_VERSION: u32 = 1;

/// 首期内置的免费源。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeSource {
    Microsoft,
    Google,
}

impl FreeSource {
    /// 设置页下拉顺序。
    pub const ALL: [Self; 2] = [Self::Microsoft, Self::Google];

    pub fn id(self) -> &'static str {
        match self {
            Self::Microsoft => "microsoft",
            Self::Google => "google",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.id() == id)
    }

    /// 品牌名（不随界面语言翻译）。
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Microsoft => "Microsoft",
            Self::Google => "Google",
        }
    }
}

/// 按 id 构造 provider；`proxy` 为规范代理 URL，`None` 表示直连。
pub fn build(source: FreeSource, proxy: Option<&str>) -> Box<dyn TranslationProvider> {
    match source {
        FreeSource::Microsoft => Box::new(microsoft::MicrosoftFree::new(proxy)),
        FreeSource::Google => Box::new(google::GoogleFree::new(proxy)),
    }
}

/// 免费源共用的 HTTP agent：连接 / 首字节 / 单次读三层超时，并按设置应用代理。
fn agent(proxy: Option<&str>) -> ureq::Agent {
    let builder = ureq::Agent::config_builder()
        .timeout_connect(Some(std::time::Duration::from_secs(10)))
        .timeout_recv_response(Some(std::time::Duration::from_secs(30)))
        .timeout_per_read(Some(std::time::Duration::from_secs(60)))
        // 非 2xx 不在 ureq 层变成错误：先拿 Response 才能限量读 body 提取原因（Q-117）。
        .http_status_as_error(false);
    ureq::Agent::new_with_config(crate::apply_proxy(builder, proxy).build())
}

/// 免费源非流式 JSON 响应上限。
pub(crate) const MAX_FREE_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

/// 有界读取 JSON 响应，避免异常端点用超大 body 拖垮内存。
pub(crate) fn read_json_limited<T: serde::de::DeserializeOwned>(
    response: ureq::http::Response<ureq::Body>,
    limit: usize,
) -> Result<T, ProviderError> {
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take((limit as u64) + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| ProviderError::Http(error.to_string()))?;
    if bytes.len() > limit {
        return Err(ProviderError::Protocol(format!(
            "response exceeds the {limit} byte limit"
        )));
    }
    serde_json::from_slice(&bytes).map_err(|error| ProviderError::Protocol(error.to_string()))
}

fn http_error(error: ureq::Error) -> ProviderError {
    match error {
        ureq::Error::StatusCode(code) => ProviderError::Status { code, reason: None },
        other => ProviderError::Http(other.to_string()),
    }
}

/// 4xx/5xx 响应体最多读这么多字节来提取错误原因（OpenAI 与免费源共用，审计 16·20）。
pub(crate) const MAX_ERROR_BODY_BYTES: usize = 4 * 1024;

/// 免费源非 2xx：限量读一次 body，提取可读原因拼进状态错误（Q-117）。
pub(crate) fn status_error(response: ureq::http::Response<ureq::Body>, code: u16) -> ProviderError {
    let mut bytes = Vec::new();
    let _ = response
        .into_body()
        .into_reader()
        .take(MAX_ERROR_BODY_BYTES as u64)
        .read_to_end(&mut bytes);
    ProviderError::Status {
        code,
        reason: error_reason(&bytes),
    }
}

/// 从错误响应提取原因（免费源与 OpenAI 兼容端点共用，审计 18·20）：
/// - JSON 的 `error.message` / `error` 字符串 / 顶层 `message`；
/// - 非 JSON 文本取首个非空行（截断到 160 字）；HTML 错误页返回 `None`（只有状态码人话）。
pub(crate) fn error_reason(body: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?.trim();
    if text.is_empty() {
        return None;
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text) {
        let reason = value
            .get("error")
            .and_then(|error| {
                error
                    .get("message")
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| error.as_str())
            })
            .or_else(|| value.get("message").and_then(serde_json::Value::as_str))
            .map(str::trim)
            .filter(|reason| !reason.is_empty());
        return reason.map(crate::openai::truncate_message);
    }
    if text.starts_with('<') {
        return None;
    }
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let mut reason: String = line.chars().take(160).collect();
    if line.chars().count() > 160 {
        reason.push('…');
    }
    Some(reason)
}

/// 按条数与字符上限把待译段分批。
fn batches(texts: &[String], max_items: usize, max_chars: usize) -> Vec<&[String]> {
    let mut batches = Vec::new();
    let mut start = 0;
    while start < texts.len() {
        let mut end = start;
        let mut chars = 0;
        while end < texts.len() && end - start < max_items {
            let next = texts[end].chars().count();
            if end > start && chars + next > max_chars {
                break;
            }
            chars += next;
            end += 1;
        }
        batches.push(&texts[start..end]);
        start = end;
    }
    batches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_error_reason_extracts_json_and_plain_text() {
        assert_eq!(
            error_reason(br#"{"error":{"message":"Too Many Requests"}}"#),
            Some("Too Many Requests".to_owned())
        );
        assert_eq!(
            error_reason(br#"{"error":"rate limited"}"#),
            Some("rate limited".to_owned())
        );
        assert_eq!(
            error_reason(br#"{"message":"bad request"}"#),
            Some("bad request".to_owned())
        );
        assert_eq!(
            error_reason(b"first line\nsecond line"),
            Some("first line".to_owned())
        );
    }

    #[test]
    fn free_error_reason_skips_html_and_caps_plain_text() {
        assert_eq!(error_reason(b"<!DOCTYPE html><html>nope</html>"), None);
        assert_eq!(error_reason(b"   \n\t"), None);
        assert_eq!(error_reason(b"\xff\xfe"), None);
        let long = "长".repeat(200);
        let reason = error_reason(long.as_bytes()).expect("reason");
        assert_eq!(reason.chars().count(), 161, "160 chars + ellipsis");
        assert!(reason.ends_with('…'));
    }
}
