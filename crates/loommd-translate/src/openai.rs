//! OpenAI 兼容接口的 provider 实现（DeepSeek / 通义 / Kimi / 本地 Ollama 同协议）。

use std::io::{BufRead, BufReader};

use serde::{Deserialize, Serialize};

use crate::provider::{
    CancelToken, ProviderError, SYSTEM_PROMPT, TranslationProvider, TranslationRequest,
};

/// 环境变量：API key。
pub const ENV_API_KEY: &str = "LOOMMD_API_KEY";
/// 环境变量：接口基址（形如 `https://api.openai.com/v1`）。
pub const ENV_BASE_URL: &str = "LOOMMD_BASE_URL";
/// 环境变量：模型名。
pub const ENV_MODEL: &str = "LOOMMD_MODEL";

/// OpenAI 兼容的 chat completions provider（流式 SSE）。
pub struct OpenAiCompatible {
    base_url: String,
    api_key: String,
    model: String,
    agent: ureq::Agent,
}

impl OpenAiCompatible {
    /// 构造 provider；`base_url` 不要带结尾斜杠。
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_owned(),
            api_key: api_key.into(),
            model: model.into(),
            agent: ureq::Agent::new_with_defaults(),
        }
    }

    /// 从环境变量读取配置；缺任何一项都返回 [`ProviderError::NotConfigured`]。
    pub fn from_env() -> Result<Self, ProviderError> {
        Self::from_sources(None, None, None)
    }

    /// 环境变量优先，缺失项回落到配置文件给出的值；仍缺则 [`ProviderError::NotConfigured`]。
    ///
    /// 配置文件由 `loommd-config` 读写（Q-008）；环境变量保留为覆盖项。
    pub fn from_sources(
        base_url: Option<&str>,
        api_key: Option<&str>,
        model: Option<&str>,
    ) -> Result<Self, ProviderError> {
        let pick = |env: &str, fallback: Option<&str>| -> String {
            std::env::var(env)
                .ok()
                .filter(|value| !value.is_empty())
                .or_else(|| fallback.map(str::to_owned))
                .unwrap_or_default()
        };
        let api_key = pick(ENV_API_KEY, api_key);
        let base_url = pick(ENV_BASE_URL, base_url);
        let model = pick(ENV_MODEL, model);
        let missing: Vec<&str> = [
            (ENV_API_KEY, api_key.is_empty()),
            (ENV_BASE_URL, base_url.is_empty()),
            (ENV_MODEL, model.is_empty()),
        ]
        .into_iter()
        .filter_map(|(name, empty)| empty.then_some(name))
        .collect();
        if !missing.is_empty() {
            return Err(ProviderError::NotConfigured(format!(
                "缺少 {}（环境变量或配置文件）",
                missing.join(" / ")
            )));
        }
        Ok(Self::new(base_url, api_key, model))
    }

    fn endpoint(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    stream: bool,
    messages: Vec<Message<'a>>,
}

#[derive(Serialize)]
struct Message<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct StreamChunk {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    delta: Delta,
}

#[derive(Deserialize)]
struct Delta {
    content: Option<String>,
}

impl TranslationProvider for OpenAiCompatible {
    fn name(&self) -> &str {
        "openai-compatible"
    }

    fn translate(
        &self,
        request: &TranslationRequest,
        cancel: &CancelToken,
        on_chunk: &mut dyn FnMut(&str),
    ) -> Result<String, ProviderError> {
        if cancel.is_cancelled() {
            return Err(ProviderError::Cancelled);
        }
        let body = ChatRequest {
            model: &self.model,
            stream: true,
            messages: vec![
                Message {
                    role: "system",
                    content: SYSTEM_PROMPT,
                },
                Message {
                    role: "user",
                    content: &request.source,
                },
            ],
        };
        let response = self
            .agent
            .post(&self.endpoint())
            .header("Authorization", format!("Bearer {}", self.api_key))
            .send_json(&body)
            .map_err(|error| ProviderError::Http(error.to_string()))?;

        // 逐行读 SSE；取消时直接返回，reader 随之 drop → 连接中断。
        let reader = response.into_body().into_reader();
        let mut translation = String::new();
        for line in BufReader::new(reader).lines() {
            if cancel.is_cancelled() {
                return Err(ProviderError::Cancelled);
            }
            let line = line.map_err(|error| ProviderError::Http(error.to_string()))?;
            if let Some(delta) = parse_sse_data(&line)? {
                on_chunk(&delta);
                translation.push_str(&delta);
            }
        }
        Ok(translation)
    }
}

/// 解析一行 SSE：返回该行携带的增量文本。
///
/// 非 `data:` 行、空行与 `[DONE]` 都返回 `Ok(None)`；`data:` 后不是合法 chunk 时报协议错误。
pub(crate) fn parse_sse_data(line: &str) -> Result<Option<String>, ProviderError> {
    let Some(data) = line.strip_prefix("data:") else {
        return Ok(None);
    };
    let data = data.trim();
    if data.is_empty() || data == "[DONE]" {
        return Ok(None);
    }
    let chunk: StreamChunk = serde_json::from_str(data)
        .map_err(|error| ProviderError::Protocol(format!("{error}: {data}")))?;
    Ok(chunk
        .choices
        .into_iter()
        .next()
        .and_then(|choice| choice.delta.content))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_delta_content() {
        let line = r#"data: {"choices":[{"delta":{"content":"你好"}}]}"#;
        assert_eq!(parse_sse_data(line).unwrap(), Some("你好".to_owned()));
    }

    #[test]
    fn ignores_non_data_and_done_lines() {
        assert_eq!(parse_sse_data("event: message").unwrap(), None);
        assert_eq!(parse_sse_data("").unwrap(), None);
        assert_eq!(parse_sse_data("data:").unwrap(), None);
        assert_eq!(parse_sse_data("data: [DONE]").unwrap(), None);
    }

    #[test]
    fn chunk_without_content_yields_none() {
        let line = r#"data: {"choices":[{"delta":{}}]}"#;
        assert_eq!(parse_sse_data(line).unwrap(), None);
    }

    #[test]
    fn malformed_chunk_is_protocol_error() {
        assert!(matches!(
            parse_sse_data("data: {not json"),
            Err(ProviderError::Protocol(_))
        ));
    }

    #[test]
    fn endpoint_joins_without_double_slash() {
        let provider = OpenAiCompatible::new("https://api.example.com/v1/", "key", "model");
        assert_eq!(
            provider.endpoint(),
            "https://api.example.com/v1/chat/completions"
        );
    }
}
