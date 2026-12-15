//! 界面与框架文案：cpui Fluent（`.ftl` 嵌入编译期文件）。
//!
//! 源语言 zh-CN（缺失文案回退中文），en-US 第二；`check()` 在测试中守住完整性。

use aimio_translate::ProviderError;
use cpui::t;

/// 安装界面与框架文案。
pub(crate) fn translations() -> cpui::i18n::Translations {
    cpui::i18n::Translations::new()
        .add("zh-CN", include_str!("../locales/zh-CN/app.ftl"))
        .add("en-US", include_str!("../locales/en-US/app.ftl"))
}

/// 界面语言的 BCP 47 标签（Fluent 语言协商用）。
pub(crate) fn language_tag(language: aimio_config::Language) -> &'static str {
    match language {
        aimio_config::Language::ZhCn => "zh-CN",
        aimio_config::Language::EnUs => "en-US",
    }
}

/// 已安装语言标签 → 界面语言；未知标签返回 `None`。
pub(crate) fn language_for_tag(tag: &str) -> Option<aimio_config::Language> {
    match tag {
        "zh-CN" => Some(aimio_config::Language::ZhCn),
        "en-US" => Some(aimio_config::Language::EnUs),
        _ => None,
    }
}

/// 语言自身的显示名（不随界面语言翻译）。
pub(crate) fn language_name(language: aimio_config::Language) -> &'static str {
    match language {
        aimio_config::Language::ZhCn => "简体中文",
        aimio_config::Language::EnUs => "English",
    }
}

/// provider 错误 → 当前界面语言的文案（逻辑层不再持有界面文案）。
pub(crate) fn provider_error(error: &ProviderError) -> String {
    match error {
        ProviderError::Cancelled => t!("ErrCancelled").to_string(),
        ProviderError::NotConfigured(detail) => t!("ErrNotConfigured", detail = detail).to_string(),
        ProviderError::Status { code, reason } => {
            let id = match code {
                401 => "ErrStatus401",
                402 => "ErrStatus402",
                403 => "ErrStatus403",
                404 => "ErrStatus404",
                429 => "ErrStatus429",
                500..=599 => "ErrStatus5xx",
                _ => "ErrStatusOther",
            };
            let message = t!(id, code = *code).to_string();
            match reason.as_deref() {
                Some(reason) if !reason.trim().is_empty() => format!("{message}: {reason}"),
                _ => message,
            }
        }
        ProviderError::Http(detail) => t!("ErrHttp", detail = detail).to_string(),
        ProviderError::Protocol(detail) => t!("ErrProtocol", detail = detail).to_string(),
        ProviderError::Unsupported => t!("ErrUnsupported").to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn translations_are_complete() {
        assert_eq!(super::translations().check(), Vec::<String>::new());
    }
}
