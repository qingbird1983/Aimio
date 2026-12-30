//! OpenAI 兼容接口的 provider 实现（DeepSeek / 通义 / Kimi / 本地 Ollama 同协议）。

use std::io::{BufRead, BufReader};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::free::{read_json_limited, status_error};
use crate::provider::{
    CancelToken, ProviderError, SYSTEM_PROMPT, TranslationProvider, TranslationRequest,
};

/// 环境变量：API key。
pub const ENV_API_KEY: &str = "AIMIO_API_KEY";
/// 环境变量：接口基址（形如 `https://api.openai.com/v1`）。
pub const ENV_BASE_URL: &str = "AIMIO_BASE_URL";
/// 环境变量：模型名。
pub const ENV_MODEL: &str = "AIMIO_MODEL";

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
            .timeout_per_read(Some(Duration::from_secs(120)))
            // 非 2xx 不在 ureq 层变成错误：4xx/5xx 的响应体里通常带着具体原因
            // （`{"error":{"message":...}}`），先拿到 Response 才能读出来（审计发现 10）。
            .http_status_as_error(false);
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
///
/// scheme 大小写不敏感；authority 先剥 userinfo（`user:pass@host`），避免
/// `http://localhost:80@evil.com/v1` 被误判本地（审计 45 附录）。
pub fn is_local_endpoint(base_url: &str) -> bool {
    let trimmed = base_url.trim();
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return false;
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return false;
    }
    let authority = rest.split('/').next().unwrap_or("");
    let authority = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = if let Some(bracketed) = authority.strip_prefix('[') {
        bracketed.split(']').next().unwrap_or("")
    } else {
        authority.split(':').next().unwrap_or("")
    };
    host.eq_ignore_ascii_case("localhost") || matches!(host, "127.0.0.1" | "::1" | "0.0.0.0")
}

/// 当前设置了哪些 `AIMIO_*` 环境变量（它们优先于配置文件生效）。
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
    /// `choices` 可缺省：网关出错时的事件只有 `error` 字段（DeepSeek 鉴权失败 / 余额不足）。
    #[serde(default)]
    choices: Vec<Choice>,
    /// 服务端错误事件（`{"error":{"message":"..."}}`）：有它时流已失败，取 message 报错。
    #[serde(default)]
    error: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Choice {
    delta: Delta,
    #[serde(default)]
    finish_reason: Option<serde_json::Value>,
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
        // 源文本字节预检（审计 18·17）：免费源层有 `MAX_TEXT_BYTES` 预切保证送译段
        // 有界，LLM 层整段直发——超模型上下文的段落恒 400 且「重试失败段」永远同样
        // 失败。预检让失败原因可诊断、不浪费一次 HTTP。
        if request.source.len() > MAX_SOURCE_BYTES {
            return Err(ProviderError::Protocol(format!(
                "source text exceeds the {} byte limit; split the paragraph or use a model with a larger context window",
                MAX_SOURCE_BYTES
            )));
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
        let response = post
            .send_json(&body)
            .map_err(|error| ProviderError::Http(error.to_string()))?;
        // 4xx / 5xx 读一次响应体提取 `{"error":{"message":...}}`，把真实原因带给人话文案；
        // 其余（连接失败、超时、DNS）保留底层描述。
        let code = response.status().as_u16();
        if !(200..300).contains(&code) {
            return Err(status_error(response, code));
        }

        // 逐行读 SSE；取消时直接返回，reader 随之 drop → 连接中断。
        let reader = response.into_body().into_reader();
        read_sse_stream(BufReader::new(reader), cancel, on_chunk)
    }

    fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        let mut get = self.agent.get(&self.models_url());
        if !self.api_key.is_empty() {
            get = get.header("Authorization", format!("Bearer {}", self.api_key));
        }
        let response = get
            .call()
            .map_err(|error| ProviderError::Http(error.to_string()))?;
        let code = response.status().as_u16();
        if !(200..300).contains(&code) {
            return Err(status_error(response, code));
        }
        let body: ModelsResponse = read_json_limited(response, MAX_JSON_BODY_BYTES)?;
        Ok(body.data.into_iter().map(|entry| entry.id).collect())
    }
}

/// 累积译文的字节上限：正常译文远小于此；服务端失控输出直接中断，别把内存吃穿
/// （对照 catalog.rs 的限量读，同一仓库同一标准，审计发现 19d）。
const MAX_TRANSLATION_BYTES: usize = 1024 * 1024;
/// 送译源文本字节上限（审计 18·17）：64KiB ≈ 两万+汉字，低于主流模型的可用上下文，
/// 超过的段落直接报可诊断错误。
const MAX_SOURCE_BYTES: usize = 64 * 1024;
/// 单行 SSE 字节上限：一条 `data:` 行解析后最多 1MB 译文，行本身给足余量。
const MAX_SSE_LINE_BYTES: usize = 2 * 1024 * 1024;
/// 整条 SSE 响应最多读取的字节数（含心跳/空行/重复事件），防止空行洪泛。
const MAX_SSE_READ_BYTES: usize = 16 * 1024 * 1024;
/// 非流式 JSON 响应上限。
const MAX_JSON_BODY_BYTES: usize = 4 * 1024 * 1024;

// 有界读取 JSON 的实现与免费源共用（审计 16·20）：`crate::free::read_json_limited`。

/// 逐行（有界）读取 SSE 流并拼出完整译文；必须见到 `[DONE]` 或 `finish_reason` 才算完整。
fn read_sse_stream<R: BufRead>(
    mut reader: R,
    cancel: &CancelToken,
    on_chunk: &mut dyn FnMut(&str),
) -> Result<String, ProviderError> {
    let mut translation = String::new();
    let mut line_buf: Vec<u8> = Vec::new();
    let mut total_read = 0usize;
    let mut saw_end = false;
    let mut eof = false;
    while !eof {
        if cancel.is_cancelled() {
            return Err(ProviderError::Cancelled);
        }
        line_buf.clear();
        loop {
            let buf = reader
                .fill_buf()
                .map_err(|error| ProviderError::Http(error.to_string()))?;
            if buf.is_empty() {
                eof = true;
                break;
            }
            if let Some(pos) = buf.iter().position(|&byte| byte == b'\n') {
                if line_buf.len() + pos > MAX_SSE_LINE_BYTES {
                    return Err(ProviderError::Protocol(
                        "SSE line exceeds byte limit".into(),
                    ));
                }
                line_buf.extend_from_slice(&buf[..pos]);
                // 只按实际消费字节累加（审计 36·18）：同一 BufReader 缓冲里多行被
                // 逐行 `fill_buf` 反复看到，按 `buf.len()` 计会把剩余字节重复累加。
                let consumed = pos + 1;
                total_read += consumed;
                if total_read > MAX_SSE_READ_BYTES {
                    return Err(ProviderError::Protocol(
                        "SSE stream exceeds byte limit".into(),
                    ));
                }
                reader.consume(consumed);
                break;
            }
            if line_buf.len() + buf.len() > MAX_SSE_LINE_BYTES {
                return Err(ProviderError::Protocol(
                    "SSE line exceeds byte limit".into(),
                ));
            }
            let len = buf.len();
            line_buf.extend_from_slice(buf);
            total_read += len;
            if total_read > MAX_SSE_READ_BYTES {
                return Err(ProviderError::Protocol(
                    "SSE stream exceeds byte limit".into(),
                ));
            }
            reader.consume(len);
        }
        if line_buf.is_empty() && eof {
            break;
        }
        let line = std::str::from_utf8(&line_buf)
            .map_err(|error| ProviderError::Protocol(error.to_string()))?
            .trim_end_matches('\r');
        let (delta, finished) = parse_sse_event(line)?;
        if let Some(delta) = delta {
            translation.push_str(&delta);
            if translation.len() > MAX_TRANSLATION_BYTES {
                return Err(ProviderError::Protocol(format!(
                    "translation exceeds the {} byte limit",
                    MAX_TRANSLATION_BYTES
                )));
            }
            on_chunk(&delta);
        }
        if finished {
            // `finish_reason` 是协议约定的最后数据帧：见即收尾。部分网关发完最后帧后
            // 既不发 `[DONE]` 也不关 chunked 流，继续等 EOF 会挂到单次读超时、把完整
            // 译文整段丢弃（审计 18·5）。
            saw_end = true;
            break;
        }
    }
    if translation.trim().is_empty() {
        return Err(ProviderError::Protocol("empty translation".into()));
    }
    if !saw_end {
        return Err(ProviderError::Protocol("SSE stream ended early".into()));
    }
    Ok(translation)
}

/// 解析一行 SSE：返回该行携带的增量文本。
///
/// 非 `data:` 行、空行与 `[DONE]` 都返回 `Ok(None)`；`data:` 后不是合法 chunk 时报协议错误；
/// 带 `error.message` 的事件报带该原因的协议错误（真实故障不再伪装成解析失败）。
#[cfg(test)]
pub(crate) fn parse_sse_data(line: &str) -> Result<Option<String>, ProviderError> {
    parse_sse_event(line).map(|(delta, _)| delta)
}

/// 解析一行 SSE：返回（文本增量, 是否流结束标记）。
pub(crate) fn parse_sse_event(line: &str) -> Result<(Option<String>, bool), ProviderError> {
    let Some(data) = line.strip_prefix("data:") else {
        return Ok((None, false));
    };
    let data = data.trim();
    if data.is_empty() {
        return Ok((None, false));
    }
    if data == "[DONE]" {
        return Ok((None, true));
    }
    let chunk: StreamChunk = serde_json::from_str(data)
        .map_err(|error| ProviderError::Protocol(format!("{error}: {}", quoted_sample(data))))?;
    // 错误事件优先：把服务端原因直接给人（长错误文本截断，防异常端点放大到
    // failures 列表与顶栏；审计 45 附录）。
    if let Some(error) = chunk.error {
        let detail = error
            .get("message")
            .and_then(serde_json::Value::as_str)
            .filter(|message| !message.trim().is_empty())
            .map(truncate_message)
            .unwrap_or_else(|| quoted_sample(data));
        return Err(ProviderError::Protocol(detail));
    }
    // finish_reason 按值判定（审计 45·8）：`stop` 正常收尾；缺省/null/空串不算结束；
    // `length`/`content_filter` 等截断/过滤态报协议错误（不写缓存）。
    let mut finished = false;
    for choice in &chunk.choices {
        let Some(reason) = choice.finish_reason.as_ref() else {
            continue;
        };
        if reason.is_null() {
            continue;
        }
        let reason = reason
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| reason.to_string());
        if reason.is_empty() {
            continue;
        }
        if reason == "stop" {
            finished = true;
        } else {
            return Err(ProviderError::Protocol(format!(
                "generation stopped early (finish_reason: {reason})"
            )));
        }
    }
    let delta = chunk
        .choices
        .into_iter()
        .next()
        .and_then(|choice| choice.delta.content);
    Ok((delta, finished))
}

/// 错误样本截断上限：异常端点可发一条行限内的 2MB 非法 `data:` 行，原文进
/// 错误串会随 failures 列表与顶栏文案一起放大（审计 16·18）。
fn quoted_sample(data: &str) -> String {
    truncate_message(data)
}

/// 任意错误文本截断到 200 字符（SSE error.message / 免费源 error_reason 共用）。
pub(crate) fn truncate_message(text: &str) -> String {
    const MAX: usize = 200;
    let mut head: String = text.chars().take(MAX).collect();
    if text.chars().count() > MAX {
        head.push('…');
    }
    head
}

// 非 2xx 的错误提取与免费源共用（审计 18·20：`crate::free::status_error` 是本处
// 旧实现的严格超集——额外支持纯文本行与 HTML 排除，OpenAI 端点的 JSON
// `error.message` 语义完全一致）。

#[cfg(test)]
mod tests {
    include!("openai_tests.rs");
}
