//! Callout 头解析、默认标题键与语义图标（原 app `preview/callout.rs` 纯逻辑）。

use crate::document::callout::CalloutKind;
use crate::scene::IconName;

/// 解析已去引用前缀的 callout 头行：`[!TYPE] 可选标题`。
pub fn parse_callout_head(line: &str) -> Option<(CalloutKind, Option<String>)> {
    let rest = line.trim_start().strip_prefix("[!")?;
    let (kind_raw, after) = rest.split_once(']')?;
    let kind = match kind_raw.trim().to_ascii_lowercase().as_str() {
        "note" => CalloutKind::Note,
        "tip" => CalloutKind::Tip,
        "important" => CalloutKind::Important,
        "warning" => CalloutKind::Warning,
        "caution" => CalloutKind::Caution,
        _ => return None,
    };
    let title = Some(after.trim())
        .filter(|title| !title.is_empty())
        .map(str::to_owned);
    Some((kind, title))
}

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
