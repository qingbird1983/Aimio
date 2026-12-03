//! 翻译 provider 抽象与取消令牌。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use loommd_i18n::{Locale, Text, fill, tr};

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
    /// 网络或 HTTP 状态码错误。
    Http(String),
    /// 响应格式不符合协议。
    Protocol(String),
}

impl ProviderError {
    /// 按界面语言给出错误文案。
    pub fn message(&self, locale: Locale) -> String {
        match self {
            ProviderError::Cancelled => tr(locale, Text::ErrCancelled).to_owned(),
            ProviderError::NotConfigured(detail) => {
                fill(tr(locale, Text::ErrNotConfigured), &[("detail", detail)])
            }
            ProviderError::Http(detail) => fill(tr(locale, Text::ErrHttp), &[("detail", detail)]),
            ProviderError::Protocol(detail) => {
                fill(tr(locale, Text::ErrProtocol), &[("detail", detail)])
            }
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
}

/// 系统提示词：译文保留 Markdown 标记，代码与 URL 原样不动。
///
/// 译文要保留标记是 Q-004 哈希键含标记的前提（标记变了译文就该重译）。
pub const SYSTEM_PROMPT: &str = "\
你是专业的技术文档翻译。把用户给出的 Markdown 片段翻译成简体中文。

要求：
1. 保留全部 Markdown 标记：标题 #、列表符号、表格管道符与对齐行、粗体/斜体/删除线、链接与图片语法、代码块围栏。
2. 代码块、行内代码、URL、文件路径、命令、标识符一律不翻译，保持原样。
3. 保持原有的段落与行结构，不增删内容。
4. 只输出译文本身，不要解释、不要加前后缀。";
