//! OpenAI 兼容接口的 provider 实现（DeepSeek / 通义 / Kimi / 本地 Ollama 同协议）。

use std::io::{BufRead, BufReader};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::provider::{
    CancelToken, ProviderError, SYSTEM_PROMPT, TranslationProvider, TranslationRequest,
};

/// 环境变量：API key。
pub const ENV_API_KEY: &str = "AIMIO_MD_API_KEY";
/// 环境变量：接口基址（形如 `https://api.openai.com/v1`）。
pub const ENV_BASE_URL: &str = "AIMIO_MD_BASE_URL";
/// 环境变量：模型名。
pub const ENV_MODEL: &str = "AIMIO_MD_MODEL";

/// OpenAI 兼容的 chat completions provider（流式 SSE）。
pub struct OpenAiCompatible {
    base_url: String,
    api_key: String,
    model: String,
    /// 是否在请求里带上 `thinking: {"type": "disabled"}`。
    disable_reasoning: bool,
    agent: ureq::Agent,
}

impl OpenAiCompatible {
    /// 构造 provider；`base_url` 不要带结尾斜杠。
    ///
    /// agent 带三层超时兜底（`ureq` 默认全部无超时，一个 stall 的连接会让后台任务
    /// 永久阻塞在「读一行」上，取消令牌只在两行之间检查，救不了阻塞中的读）：
    /// - 连接 15 秒：连不上的服务尽早失败；
    /// - 首字节 60 秒：服务器收到请求必须开始回复；
    /// - 单次读 120 秒：流式两块之间的最大间隔——本地 Ollama 慢生成只要持续有输出就不会触发，
    ///   真正的 stall 超时后该段进失败列表，任务继续下一段而不是卡死整个翻译。
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        let base_url = base_url.into().trim_end_matches('/').to_owned();
        let agent = Self::build_agent(&base_url, None);
        Self {
            base_url,
            api_key: api_key.into(),
            model: model.into(),
            disable_reasoning: false,
            agent,
        }
    }

    /// 配置 HTTP/SOCKS 代理；指向本机服务（`localhost` / `127.0.0.1` / `[::1]`）的端点
    /// 自动直连，避免本地 Ollama 被全局代理拦截。
    pub fn with_proxy(mut self, proxy: Option<&str>) -> Self {
        self.agent = Self::build_agent(&self.base_url, proxy);
        self
    }

    fn build_agent(base_url: &str, proxy: Option<&str>) -> ureq::Agent {
        let effective = if is_local_endpoint(base_url) {
            None
        } else {
            proxy
        };
        let builder = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .timeout_per_read(Some(Duration::from_secs(120)));
        ureq::Agent::new_with_config(crate::apply_proxy(builder, effective).build())
    }

    /// 请求关闭模型的思考 / 推理模式（DeepSeek 等默认开启推理的服务需要）。
    pub fn disable_reasoning(mut self, disable: bool) -> Self {
        self.disable_reasoning = disable;
        self
    }

    /// 环境变量优先，缺失项回落到配置文件给出的值；仍缺则 [`ProviderError::NotConfigured`]。
    ///
    /// 本地端点（`localhost` / `127.0.0.1` / `[::1]`，如 Ollama）允许无 API key。
    pub fn from_sources(
        base_url: Option<&str>,
        api_key: Option<&str>,
        model: Option<&str>,
        disable_reasoning: bool,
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
        let require_key = !is_local_endpoint(&base_url);
        let missing: Vec<&str> = [
            (ENV_API_KEY, require_key && api_key.is_empty()),
            (ENV_BASE_URL, base_url.is_empty()),
            (ENV_MODEL, model.is_empty()),
        ]
        .into_iter()
        .filter_map(|(name, empty)| empty.then_some(name))
        .collect();
        if !missing.is_empty() {
            // 只存字段名：语言相关的措辞由 `ProviderError::message` 按界面语言生成。
            return Err(ProviderError::NotConfigured(missing.join(" / ")));
        }
        Ok(Self::new(base_url, api_key, model).disable_reasoning(disable_reasoning))
    }

    fn endpoint(&self) -> String {
        format!("{}/chat/completions", self.base_url)
    }

    fn models_url(&self) -> String {
        format!("{}/models", self.base_url)
    }
}

/// 判断接口地址是否指向本机服务（如 Ollama / LM Studio）：这类服务通常不需要 API key。
pub fn is_local_endpoint(base_url: &str) -> bool {
    let trimmed = base_url.trim();
    let Some(rest) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
    else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    let host = if let Some(bracketed) = authority.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    host.eq_ignore_ascii_case("localhost") || matches!(host, "127.0.0.1" | "::1" | "0.0.0.0")
}

/// 当前设置了哪些 `AIMIO_MD_*` 环境变量（它们优先于配置文件生效）。
///
/// 设置页保存 provider 时据此提示「正被环境变量覆盖」——否则界面显示「已保存」，
/// 用户却看不到改动生效（环境变量赢了）。返回逗号分隔的变量名；没有则 `None`。
pub fn env_overrides() -> Option<String> {
    let names: Vec<&str> = [ENV_API_KEY, ENV_BASE_URL, ENV_MODEL]
        .into_iter()
        .filter(|name| std::env::var(name).is_ok_and(|value| !value.is_empty()))
        .collect();
    (!names.is_empty()).then(|| names.join(" / "))
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    stream: bool,
    messages: Vec<Message<'a>>,
    /// 关闭思考模式；`None` 时不发送该字段（其他 OpenAI 兼容服务不认识它）。
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<Thinking>,
}

#[derive(Serialize)]
struct Thinking {
    #[serde(rename = "type")]
    kind: &'static str,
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

#[derive(Deserialize)]
struct ModelsResponse {
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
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
            thinking: self
                .disable_reasoning
                .then_some(Thinking { kind: "disabled" }),
        };
        let mut post = self.agent.post(&self.endpoint());
        if !self.api_key.is_empty() {
            post = post.header("Authorization", format!("Bearer {}", self.api_key));
        }
        let response = post.send_json(&body).map_err(|error| match error {
            // 4xx / 5xx 由 ProviderError::Status 按状态码给出人话；
            // 其余（连接失败、超时、DNS）保留底层描述。
            ureq::Error::StatusCode(code) => ProviderError::Status { code },
            other => ProviderError::Http(other.to_string()),
        })?;

        // 逐行读 SSE；取消时直接返回，reader 随之 drop → 连接中断。
        let reader = response.into_body().into_reader();
        read_sse_stream(BufReader::new(reader), cancel, on_chunk)
    }

    fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let mut get = self.agent.get(&self.models_url());
        if !self.api_key.is_empty() {
            get = get.header("Authorization", format!("Bearer {}", self.api_key));
        }
        let response = get.call().map_err(|error| match error {
            ureq::Error::StatusCode(code) => ProviderError::Status { code },
            other => ProviderError::Http(other.to_string()),
        })?;
        let body: ModelsResponse = response
            .into_body()
            .read_json()
            .map_err(|error| ProviderError::Protocol(error.to_string()))?;
        Ok(body.data.into_iter().map(|entry| entry.id).collect())
    }
}

/// 逐行读取 SSE 流并拼出完整译文。
fn read_sse_stream<R: BufRead>(
    reader: R,
    cancel: &CancelToken,
    on_chunk: &mut dyn FnMut(&str),
) -> Result<String, ProviderError> {
    let mut translation = String::new();
    for line in reader.lines() {
        if cancel.is_cancelled() {
            return Err(ProviderError::Cancelled);
        }
        let line = line.map_err(|error| ProviderError::Http(error.to_string()))?;
        if let Some(delta) = parse_sse_data(&line)? {
            on_chunk(&delta);
            translation.push_str(&delta);
        }
    }
    if translation.trim().is_empty() {
        return Err(ProviderError::Protocol("empty translation".into()));
    }
    Ok(translation)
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
    fn parses_model_list() {
        let body: ModelsResponse =
            serde_json::from_str(r#"{"data":[{"id":"a"},{"id":"b"}]}"#).unwrap();
        let ids: Vec<_> = body.data.into_iter().map(|entry| entry.id).collect();
        assert_eq!(ids, ["a", "b"]);
    }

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

    #[test]
    fn thinking_is_omitted_unless_reasoning_is_disabled() {
        let request = |thinking| ChatRequest {
            model: "deepseek-flash",
            stream: true,
            messages: Vec::new(),
            thinking,
        };

        let disabled =
            serde_json::to_string(&request(Some(Thinking { kind: "disabled" }))).unwrap();
        assert!(
            disabled.contains(r#""thinking":{"type":"disabled"}"#),
            "{disabled}"
        );

        let default = serde_json::to_string(&request(None)).unwrap();
        assert!(!default.contains("thinking"), "{default}");
    }

    #[test]
    fn reasoning_flag_is_kept_on_the_provider() {
        let provider = OpenAiCompatible::new("https://api.deepseek.com", "key", "deepseek-flash");
        assert!(!provider.disable_reasoning);
        assert!(provider.disable_reasoning(true).disable_reasoning);
    }

    #[test]
    fn empty_sse_stream_returns_protocol_error() {
        let cancel = CancelToken::new();
        let body = "data: {\"choices\":[{\"delta\":{}}]}\n\ndata: [DONE]\n";
        let result = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {});
        assert!(matches!(result, Err(ProviderError::Protocol(_))));

        let whitespace = "data: {\"choices\":[{\"delta\":{\"content\":\"   \"}}]}\n";
        let result = read_sse_stream(std::io::Cursor::new(whitespace), &cancel, &mut |_| {});
        assert!(matches!(result, Err(ProviderError::Protocol(_))));
    }

    #[test]
    fn sse_stream_collects_chunks_and_respects_cancel() {
        let cancel = CancelToken::new();
        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"世界\"}}]}\n",
            "data: [DONE]\n",
        );
        let mut seen = Vec::new();
        let out = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |c| {
            seen.push(c.to_owned());
        })
        .unwrap();
        assert_eq!(out, "你好世界");
        assert_eq!(seen, ["你好", "世界"]);

        cancel.cancel();
        let cancelled = read_sse_stream(std::io::Cursor::new(body), &cancel, &mut |_| {});
        assert!(matches!(cancelled, Err(ProviderError::Cancelled)));
    }

    #[test]
    fn local_endpoint_allows_empty_api_key() {
        let local = OpenAiCompatible::from_sources(
            Some("http://localhost:11434/v1"),
            Some(""),
            Some("qwen2.5"),
            false,
        );
        assert!(local.is_ok(), "local ollama should not require api_key");
    }

    #[test]
    fn local_endpoint_bypasses_proxy_while_remote_uses_it() {
        let remote = OpenAiCompatible::new("https://api.openai.com/v1", "k", "gpt")
            .with_proxy(Some("http://127.0.0.1:7890"));
        assert!(
            remote.agent.config().proxy().is_some(),
            "remote provider should route through configured proxy"
        );

        let local = OpenAiCompatible::new("http://localhost:11434/v1", "", "qwen2.5")
            .with_proxy(Some("http://127.0.0.1:7890"));
        assert!(
            local.agent.config().proxy().is_none(),
            "local ollama endpoint must bypass proxy"
        );

        let direct =
            OpenAiCompatible::new("https://api.openai.com/v1", "k", "gpt").with_proxy(None);
        assert!(
            direct.agent.config().proxy().is_none(),
            "disabling proxy must stay direct"
        );
    }
}
