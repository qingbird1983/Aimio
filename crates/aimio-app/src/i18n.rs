//! 界面文案接入：`aimio-i18n`（Fluent catalog）与 cpui 框架内建文案的桥接。
//!
//! 界面文案统一在 `crates/aimio-i18n/locales/<tag>/<区域>.ftl`；本模块只做两件事：
//! 把所选语言同时应用到 `aimio-i18n` 与 cpui 框架文案，以及把结构化 provider 错误
//! 映射成当前语言的提示。

use aimio_i18n::t;
use aimio_i18n::{Locale, LocaleChoice};
use aimio_translate::ProviderError;

/// cpui 框架内建文案（对话框按钮、编辑菜单等）对应的 locale。
pub(crate) fn cpui_locale(locale: Locale) -> cpui::Locale {
    match locale {
        Locale::ZhCn => cpui::Locale::zh_cn(),
        Locale::EnUs => cpui::Locale::en(),
    }
}

/// 应用用户选择的界面语言；返回实际生效的语言（供框架文案同步）。
pub(crate) fn apply(choice: LocaleChoice) -> Locale {
    let locale = choice.resolve();
    aimio_i18n::set_locale(locale);
    locale
}

/// provider 错误 → 当前界面语言的文案（逻辑层不持有界面文案）。
pub(crate) fn provider_error(error: &ProviderError) -> String {
    match error {
        ProviderError::Cancelled => t!("errors-cancelled").to_string(),
        ProviderError::NotConfigured(detail) => {
            t!("errors-not-configured", detail = detail).to_string()
        }
        ProviderError::Status { code, reason } => {
            let code = i64::from(*code);
            let message = match code {
                401 => t!("errors-status-401", code = code),
                402 => t!("errors-status-402", code = code),
                403 => t!("errors-status-403", code = code),
                404 => t!("errors-status-404", code = code),
                429 => t!("errors-status-429", code = code),
                500..=599 => t!("errors-status-5xx", code = code),
                _ => t!("errors-status-other", code = code),
            };
            match reason.as_deref() {
                Some(reason) if !reason.trim().is_empty() => format!("{message}: {reason}"),
                _ => message,
            }
        }
        ProviderError::Http(detail) => t!("errors-http", detail = detail).to_string(),
        ProviderError::Protocol(detail) => t!("errors-protocol", detail = detail).to_string(),
        ProviderError::Unsupported => t!("errors-unsupported").to_string(),
    }
}
