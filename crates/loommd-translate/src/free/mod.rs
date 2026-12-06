//! 内置免费翻译源：匿名、无需 API key，供「文档要求不高」时使用。
//!
//! 免费源都是非公开网页接口（Microsoft Edge 翻译 / 腾讯 TranSmart），可能随产品更新
//! 失效；失败按段处理，不影响整篇。Markdown 结构由 [`markup`] 保护，只送自然语言。

mod google;
mod markup;
mod microsoft;

pub use markup::{Prepared, Segment, prepare};

use loommd_i18n::{Locale, Text, tr};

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

    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Microsoft => tr(locale, Text::FreeSourceMicrosoft),
            Self::Google => tr(locale, Text::FreeSourceGoogle),
        }
    }

    /// 目标语言代码（当前固定译简体中文）。
    pub fn target_code(self) -> &'static str {
        match self {
            Self::Microsoft => "zh-Hans",
            Self::Google => "zh-CN",
        }
    }
}

/// 按 id 构造 provider；未知 id 返回 `None`（调用方回退模型）。
pub fn build(source: FreeSource) -> Box<dyn TranslationProvider> {
    match source {
        FreeSource::Microsoft => Box::new(microsoft::MicrosoftFree::new()),
        FreeSource::Google => Box::new(google::GoogleFree::new()),
    }
}

/// 免费源共用的 HTTP agent：连接 / 首字节 / 单次读三层超时，避免卡死翻译任务。
fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(std::time::Duration::from_secs(10)))
        .timeout_recv_response(Some(std::time::Duration::from_secs(30)))
        .timeout_per_read(Some(std::time::Duration::from_secs(60)))
        .build();
    ureq::Agent::new_with_config(config)
}

fn http_error(error: ureq::Error) -> ProviderError {
    match error {
        ureq::Error::StatusCode(code) => ProviderError::Status { code },
        other => ProviderError::Http(other.to_string()),
    }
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
