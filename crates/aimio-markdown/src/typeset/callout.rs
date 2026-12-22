//! Callout 头解析、默认标题键与语义图标（原 app `preview/callout.rs` 纯逻辑）。

use crate::document::callout::CalloutKind;
use crate::scene::IconName;

/// 默认标题的本地化文案键（app `Localizer` 适配）。
pub fn default_title_key(kind: CalloutKind) -> &'static str {
    match kind {
        CalloutKind::Note => "preview-callout-note",
        CalloutKind::Tip => "preview-callout-tip",
        CalloutKind::Important => "preview-callout-important",
        CalloutKind::Warning => "preview-callout-warning",
        CalloutKind::Caution => "preview-callout-caution",
    }
}

/// 语义图标名（app 映射到 cpui 图标）。
pub fn icon(kind: CalloutKind) -> IconName {
    match kind {
        CalloutKind::Note => IconName::Info,
        CalloutKind::Tip => IconName::Lightbulb,
        CalloutKind::Important => IconName::Alert,
        CalloutKind::Warning => IconName::Warning,
        CalloutKind::Caution => IconName::Stop,
    }
}
