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

/// 解析 callout 头原文（如 `[!NOTE] 标题`）；类型不识别返回 `None`。
pub fn parse_head(raw: &str) -> Option<(CalloutKind, Option<String>)> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("[!")?;
    let (kind_raw, after) = rest.split_once(']')?;
    let kind = CalloutKind::parse(kind_raw)?;
    let title = after.trim();
    Some((kind, (!title.is_empty()).then(|| title.to_owned())))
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
