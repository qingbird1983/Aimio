//! 内容显示设置（Q-156）：按功能类配置要显示的格式。
//!
//! 缺字段按默认补齐、未知格式宽容跳过、空列表保持为空（全不选）；不改 FORMAT_VERSION。

use serde::{Deserialize, Serialize};

/// 内容显示格式（Q-156）。配置值小写：`md`；未来按查看能力增加 `txt` / `png` / `jpeg` / `pdf` 等。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentFormat {
    /// Markdown 文档（涵盖 `.md` / `.markdown`）。
    Md,
}

impl ContentFormat {
    /// 已开放、可供选择的格式（默认值与设置页共用）；新查看能力落地后加入。
    pub const AVAILABLE: &'static [ContentFormat] = &[ContentFormat::Md];
}

impl<'de> Deserialize<'de> for ContentFormat {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.as_str() {
            "md" => Ok(ContentFormat::Md),
            other => Err(serde::de::Error::custom(format!(
                "unknown content format: {other}"
            ))),
        }
    }
}

/// 单个功能类的显示设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SectionDisplay {
    /// 选中显示的格式；空 = 全不选（合法）。
    #[serde(deserialize_with = "lenient_formats")]
    pub formats: Vec<ContentFormat>,
}

impl Default for SectionDisplay {
    fn default() -> Self {
        Self {
            formats: ContentFormat::AVAILABLE.to_vec(),
        }
    }
}

/// 按功能类的显示设置；当前只有已启用的资料库，后续分组加同款字段（缺字段自动默认）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplaySettings {
    pub library: SectionDisplay,
}

/// 宽容读取格式列表：逐项跳过未知值；整字段不是数组时回默认（空数组保持为空）。
fn lenient_formats<'de, D>(deserializer: D) -> Result<Vec<ContentFormat>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    let Some(items) = value.as_array() else {
        return Ok(ContentFormat::AVAILABLE.to_vec());
    };
    let mut formats = Vec::new();
    for item in items {
        if let Ok(format) = serde_json::from_value::<ContentFormat>(item.clone())
            && !formats.contains(&format)
        {
            formats.push(format);
        }
    }
    Ok(formats)
}
