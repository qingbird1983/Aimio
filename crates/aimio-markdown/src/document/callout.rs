//! Callout 头类型与格式化辅助（5 种类型；纯函数、零 UI）。

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CalloutKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl CalloutKind {
    pub const ALL: [Self; 5] = [
        Self::Note,
        Self::Tip,
        Self::Important,
        Self::Warning,
        Self::Caution,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "NOTE",
            Self::Tip => "TIP",
            Self::Important => "IMPORTANT",
            Self::Warning => "WARNING",
            Self::Caution => "CAUTION",
        }
    }

    /// 大小写不敏感解析（首尾空白忽略）。
    pub fn parse(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        match lower.as_str() {
            "note" => Some(Self::Note),
            "tip" => Some(Self::Tip),
            "important" => Some(Self::Important),
            "warning" => Some(Self::Warning),
            "caution" => Some(Self::Caution),
            _ => None,
        }
    }
}

/// Callout 折叠标记（Obsidian 方言，research 44·B1）：`[!NOTE]-` 默认折叠、
/// `[!NOTE]+` 默认展开且可折叠；无标记不可折叠。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CalloutFold {
    #[default]
    None,
    /// `-`：初始折叠，标题栏可点击展开。
    Collapsed,
    /// `+`：初始展开，标题栏可点击折叠。
    Expanded,
}

/// 解析 callout 头原文（如 `[!NOTE] 标题` / `[!NOTE]- 标题`）；类型不识别返回
/// `None`。折叠标记紧跟 `]`（`-`/`+`），从标题中剥离（research 44·B1）。
pub fn parse_head(raw: &str) -> Option<(CalloutKind, CalloutFold, Option<String>)> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("[!")?;
    let (kind_raw, after) = rest.split_once(']')?;
    let kind = CalloutKind::parse(kind_raw)?;
    let (fold, after) = match after.strip_prefix('-') {
        Some(rest) => (CalloutFold::Collapsed, rest),
        None => match after.strip_prefix('+') {
            Some(rest) => (CalloutFold::Expanded, rest),
            None => (CalloutFold::None, after),
        },
    };
    let title = after.trim();
    Some((kind, fold, (!title.is_empty()).then(|| title.to_owned())))
}

/// 规范 callout 头（标题 trim，换行折叠为空格；空标题省略）。
pub fn format_head(kind: CalloutKind, title: Option<&str>) -> String {
    let cleaned = title
        .map(|text| text.replace(['\r', '\n'], " "))
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    match cleaned {
        Some(title) => format!("[!{}] {title}", kind.as_str()),
        None => format!("[!{}]", kind.as_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_head_recognizes_fold_marker_and_strips_it_from_title() {
        // research 44·B1：`-`/`+` 折叠标记此前不识别，字面留在标题。
        assert_eq!(
            parse_head("[!NOTE]-"),
            Some((CalloutKind::Note, CalloutFold::Collapsed, None))
        );
        assert_eq!(
            parse_head("[!TIP]+ 折叠展开标题"),
            Some((
                CalloutKind::Tip,
                CalloutFold::Expanded,
                Some("折叠展开标题".to_owned())
            ))
        );
        assert_eq!(
            parse_head("[!Warning]普通标题"),
            Some((
                CalloutKind::Warning,
                CalloutFold::None,
                Some("普通标题".to_owned())
            ))
        );
        // 标记紧贴标题（无空格）也剥离。
        assert_eq!(
            parse_head("[!IMPORTANT]-自定义标题"),
            Some((
                CalloutKind::Important,
                CalloutFold::Collapsed,
                Some("自定义标题".to_owned())
            ))
        );
        // 类型不识别仍返回 None。
        assert_eq!(parse_head("[!UNKNOWN]-"), None);
    }
}
