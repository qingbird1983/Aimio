//! 翻译 provider 抽象与取消令牌。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use aimio_i18n::{Locale, Text, fill, tr};

/// 取消令牌：UI 线程置位，后台翻译线程轮询。
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    /// 未取消的令牌。
    pub fn new() -> Self {
        Self::default()
    }

    /// 请求取消。
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// 是否已请求取消。
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// 一个翻译请求：单元原文（Markdown 片段）+ 目标语言。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationRequest {
    pub source: String,
    pub target_language: String,
}

impl TranslationRequest {
    /// 以简体中文为目标的请求。
    pub fn to_chinese(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            target_language: "简体中文".to_owned(),
        }
    }
}

/// provider 失败原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderError {
    /// 被取消令牌中断。
    Cancelled,
    /// provider 未配置（缺 API key / 端点 / 模型）。
    NotConfigured(String),
    /// 接口返回 4xx / 5xx；文案按状态码给出人话（401 密钥无效、429 限流等）。
    /// `reason` 是从响应体 `{"error":{"message":...}}` 提取的具体原因（如余额不足），
    /// 提取不到时为 `None`——只有状态码的人话。
    Status { code: u16, reason: Option<String> },
    /// 网络或协议层错误（连接失败、超时、DNS 等）。
    Http(String),
    /// 响应格式不符合协议。
    Protocol(String),
    /// 当前 provider 不支持该能力（例如没有 `/models` 接口）。
    Unsupported,
}

impl ProviderError {
    /// 按界面语言给出错误文案。
    pub fn message(&self, locale: Locale) -> String {
        match self {
            ProviderError::Cancelled => tr(locale, Text::ErrCancelled).to_owned(),
            ProviderError::NotConfigured(detail) => {
                fill(tr(locale, Text::ErrNotConfigured), &[("detail", detail)])
            }
            ProviderError::Status { code, reason } => {
                let template = match code {
                    401 => Text::ErrStatus401,
                    402 => Text::ErrStatus402,
                    403 => Text::ErrStatus403,
                    404 => Text::ErrStatus404,
                    429 => Text::ErrStatus429,
                    500..=599 => Text::ErrStatus5xx,
                    _ => Text::ErrStatusOther,
                };
                let message = fill(tr(locale, template), &[("code", &code.to_string())]);
                match reason.as_deref() {
                    Some(reason) if !reason.trim().is_empty() => format!("{message}: {reason}"),
                    _ => message,
                }
            }
            ProviderError::Http(detail) => fill(tr(locale, Text::ErrHttp), &[("detail", detail)]),
            ProviderError::Protocol(detail) => {
                fill(tr(locale, Text::ErrProtocol), &[("detail", detail)])
            }
            ProviderError::Unsupported => tr(locale, Text::ErrUnsupported).to_owned(),
        }
    }
}

impl std::fmt::Display for ProviderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message(Locale::default()))
    }
}

impl std::error::Error for ProviderError {}
/// 翻译 provider：同步接口，在后台线程里调用（网络只出现在本 crate，standards/01 §2）。
pub trait TranslationProvider: Send + Sync {
    /// provider 名称（用于界面显示与日志）。
    fn name(&self) -> &str;

    /// 翻译一个单元。`on_chunk` 收到流式增量（界面据此显示进度）；
    /// 实现方在 `cancel` 置位后应尽快返回 [`ProviderError::Cancelled`]（丢弃响应 reader 即中断连接）。
    fn translate(
        &self,
        request: &TranslationRequest,
        cancel: &CancelToken,
        on_chunk: &mut dyn FnMut(&str),
    ) -> Result<String, ProviderError>;

    /// 列出服务端可用模型（OpenAI 兼容的 `GET /models`）。
    ///
    /// 默认不支持；设置页的「拉取模型」「测试连接」用它。
    fn list_models(&self) -> Result<Vec<String>, ProviderError> {
        Err(ProviderError::Unsupported)
    }
}

/// 系统提示词版本号：`SYSTEM_PROMPT` 措辞有实质变更时 +1，
/// 配合缓存作用域让旧提示词产出的译文不再命中（`aimio-app` 组装 scope 时使用）。
pub const PROMPT_VERSION: u32 = 1;

/// 系统提示词：译文保留 Markdown 标记，代码与 URL 原样不动。
///
/// 译文要保留标记是 Q-004 哈希键含标记的前提（标记变了译文就该重译）。
/// 措辞要点：明确"翻译所有自然语言、只保留标记与代码本身"，并给一个含行内代码的示例——
/// 否则模型会把含代码的整句都跳过不译（2026-12-04 真实 provider 实测，见 P-006 坑 6）。
pub const SYSTEM_PROMPT: &str = "\
你是专业的技术文档翻译。把用户给出的 Markdown 片段翻译成简体中文。

要求：
1. 翻译所有自然语言文字：整句、整段都要译成中文。句子里出现代码或标记时，只保留它们本身，
   周围的自然语言照常翻译。
2. 不翻译的只有这些：Markdown 标记的语法符号（标题 #、列表符号、表格管道符与对齐行、
   粗体 / 斜体 / 删除线的星号、链接与图片的括号部分）、代码块内容、行内代码内容、URL、
   文件路径、命令、标识符。
3. 保持原有的段落与行结构，不增删内容。
4. 只输出译文本身，不要解释、不要加前后缀。

示例：
输入：This is `inline_code()` with **bold** text.
输出：这是 `inline_code()` 与 **粗体** 文本。";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_codes_map_to_readable_reasons() {
        let cases = [
            (401, "API key 无效或已过期"),
            (402, "账户余额不足"),
            (403, "无权访问该模型"),
            (404, "接口地址或模型名不存在"),
            (429, "被限流"),
            (503, "服务暂时不可用"),
            (418, "请求失败"),
        ];
        for (code, expected) in cases {
            let message = ProviderError::Status { code, reason: None }.message(Locale::ZhCn);
            assert!(message.contains(expected), "{code}: {message}");
            assert!(message.contains(&code.to_string()), "{code}: {message}");
        }
    }

    #[test]
    fn status_reason_is_appended_to_the_message() {
        let error = ProviderError::Status {
            code: 402,
            reason: Some("Insufficient Balance".to_owned()),
        };
        let message = error.message(Locale::ZhCn);
        assert!(message.contains("402"), "{message}");
        assert!(message.contains("Insufficient Balance"), "{message}");

        // 空白 reason 视同没有：不往文案里拼垃圾。
        let blank = ProviderError::Status {
            code: 402,
            reason: Some("   ".to_owned()),
        };
        let plain = ProviderError::Status {
            code: 402,
            reason: None,
        };
        assert_eq!(blank.message(Locale::ZhCn), plain.message(Locale::ZhCn));
    }

    #[test]
    fn status_messages_follow_the_locale() {
        let error = ProviderError::Status {
            code: 401,
            reason: None,
        };
        assert!(
            error.message(Locale::EnUs).contains("API key is invalid"),
            "{}",
            error.message(Locale::EnUs)
        );
        // Display 用默认语言，与 message(Locale::default()) 一致。
        assert_eq!(error.to_string(), error.message(Locale::default()));
    }

    #[test]
    fn prompt_keeps_the_inline_code_example() {
        // 示例是让模型"翻译自然语言、只保留标记"的关键，删掉就会退回整句不译。
        assert!(SYSTEM_PROMPT.contains("`inline_code()`"));
        assert!(SYSTEM_PROMPT.contains("**粗体**"));
    }
}
