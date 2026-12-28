//! 内容显示设置（Q-156 / Phase-28）：按功能类配置要显示的格式。
//!
//! Phase-28 起按类别建模（`md` / `txt` / `code` / `image`）：扩展名表与 `of_path` 是唯一真源，
//! 扫描、目录缓存、过滤、快速打开都经它识别「已开放格式」。默认只勾 `.md`；
//! 缺字段按默认补齐、未知格式宽容跳过、空列表保持为空（全不选）；不改 FORMAT_VERSION。

use std::path::Path;

use serde::{Deserialize, Serialize};

/// 内容显示格式类别。配置值小写：`md` / `txt` / `code` / `image`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentFormat {
    /// Markdown 文档（涵盖 `.md` / `.markdown`）。
    Md,
    /// 纯文本（`.txt` / `.text` / `.log` / `.rst` / `.adoc` / `.org`）。
    Txt,
    /// 代码、脚本与配置/数据文件（只读查看）。
    Code,
    /// 图片（`.png` / `.jpg` / `.jpeg` / `.webp` / `.gif` / `.svg`）。
    Image,
}

/// 设置 › 显示弹窗里的分组：文档类 / 代码类 / 图片类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormatCategory {
    Document,
    Code,
    Image,
}

impl FormatCategory {
    /// 弹窗分组顺序。
    pub const ALL: &'static [FormatCategory] = &[
        FormatCategory::Document,
        FormatCategory::Code,
        FormatCategory::Image,
    ];

    /// 该分组下的格式（按 `ContentFormat::AVAILABLE` 顺序）。
    pub fn formats(self) -> impl Iterator<Item = ContentFormat> {
        ContentFormat::AVAILABLE
            .iter()
            .copied()
            .filter(move |format| format.category() == self)
    }
}

impl ContentFormat {
    /// 已开放、可供选择与识别的格式（Phase-28：四类）。
    pub const AVAILABLE: &'static [ContentFormat] = &[
        ContentFormat::Md,
        ContentFormat::Txt,
        ContentFormat::Code,
        ContentFormat::Image,
    ];

    /// 默认显示勾选：只 Markdown（新开放格式默认不勾选，全新与旧配置一致）。
    pub const DEFAULT_DISPLAY: &'static [ContentFormat] = &[ContentFormat::Md];

    /// 格式总数（按格式分类计数数组的长度）。
    pub const COUNT: usize = 4;

    /// 在分类计数数组里的下标（`Md=0, Txt=1, Code=2, Image=3`）。
    pub fn index(self) -> usize {
        match self {
            ContentFormat::Md => 0,
            ContentFormat::Txt => 1,
            ContentFormat::Code => 2,
            ContentFormat::Image => 3,
        }
    }

    /// 设置弹窗里的分组。
    pub fn category(self) -> FormatCategory {
        match self {
            ContentFormat::Md | ContentFormat::Txt => FormatCategory::Document,
            ContentFormat::Code => FormatCategory::Code,
            ContentFormat::Image => FormatCategory::Image,
        }
    }

    /// 该类别识别的扩展名（小写、不含点）。`of_path` 与扫描/过滤共用这一份表。
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            ContentFormat::Md => &["md", "markdown"],
            ContentFormat::Txt => &["txt", "text", "log", "rst", "adoc", "org"],
            ContentFormat::Code => &[
                // Code
                "rs",
                "ts",
                "tsx",
                "js",
                "jsx",
                "mjs",
                "cjs",
                "py",
                "go",
                "java",
                "kt",
                "kts",
                "c",
                "h",
                "cc",
                "cpp",
                "cxx",
                "hpp",
                "hh",
                "cs",
                "rb",
                "php",
                "swift",
                "lua",
                "html",
                "htm",
                "css",
                "scss",
                "sass",
                "less",
                "vue",
                "svelte",
                "sql",
                "dart",
                "scala",
                "r",
                "m",
                "mm",
                "pl",
                "ex",
                "exs",
                // Shell
                "sh",
                "bash",
                "zsh",
                "fish",
                "ps1",
                "bat",
                "cmd",
                // Config
                "yaml",
                "yml",
                "toml",
                "ini",
                "cfg",
                "conf",
                "env",
                "properties",
                "xml",
                "plist",
                "editorconfig",
                // Json
                "json",
                "jsonc",
                "json5",
                // Data
                "csv",
                "tsv",
            ],
            ContentFormat::Image => &["png", "jpg", "jpeg", "webp", "gif", "svg"],
        }
    }

    /// 按文件扩展名识别已开放格式（大小写不敏感；点文件名如 `.md` 不算扩展名）。
    pub fn of_path(path: &Path) -> Option<ContentFormat> {
        let name = path.file_name()?.to_str()?;
        let (stem, ext) = name.rsplit_once('.')?;
        if stem.is_empty() || ext.is_empty() {
            return None;
        }
        let ext = ext.to_ascii_lowercase();
        Self::AVAILABLE
            .iter()
            .copied()
            .find(|format| format.extensions().contains(&ext.as_str()))
    }
}

impl<'de> Deserialize<'de> for ContentFormat {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.as_str() {
            "md" => Ok(ContentFormat::Md),
            "txt" => Ok(ContentFormat::Txt),
            "code" => Ok(ContentFormat::Code),
            "image" => Ok(ContentFormat::Image),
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
            formats: ContentFormat::DEFAULT_DISPLAY.to_vec(),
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
        return Ok(ContentFormat::DEFAULT_DISPLAY.to_vec());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_path_matches_open_formats_case_insensitively() {
        for (name, format) in [
            ("a.md", ContentFormat::Md),
            ("A.MARKDOWN", ContentFormat::Md),
            ("notes.txt", ContentFormat::Txt),
            ("run.log", ContentFormat::Txt),
            ("doc.rst", ContentFormat::Txt),
            ("main.rs", ContentFormat::Code),
            ("config.toml", ContentFormat::Code),
            ("data.json", ContentFormat::Code),
            ("table.csv", ContentFormat::Code),
            ("build.ps1", ContentFormat::Code),
            ("cover.PNG", ContentFormat::Image),
            ("photo.jpeg", ContentFormat::Image),
            ("anim.gif", ContentFormat::Image),
            ("icon.svg", ContentFormat::Image),
        ] {
            assert_eq!(
                ContentFormat::of_path(Path::new(name)),
                Some(format),
                "{name}"
            );
        }
        for name in [
            "a.pdf", "a.bmp", "a.ico", "a.avif", "a.tif", "a.heic", "a.mdx", "a.mp3", "a.zip",
            "md", ".md", "a.", "",
        ] {
            assert_eq!(ContentFormat::of_path(Path::new(name)), None, "{name}");
        }
    }

    #[test]
    fn every_extension_maps_back_to_its_own_format() {
        for format in ContentFormat::AVAILABLE {
            for ext in format.extensions() {
                let path = format!("file.{ext}");
                assert_eq!(
                    ContentFormat::of_path(Path::new(&path)),
                    Some(*format),
                    "{path}"
                );
            }
        }
    }

    #[test]
    fn categories_group_the_four_formats() {
        let document: Vec<_> = FormatCategory::Document.formats().collect();
        assert_eq!(document, [ContentFormat::Md, ContentFormat::Txt]);
        let code: Vec<_> = FormatCategory::Code.formats().collect();
        assert_eq!(code, [ContentFormat::Code]);
        let image: Vec<_> = FormatCategory::Image.formats().collect();
        assert_eq!(image, [ContentFormat::Image]);
    }

    #[test]
    fn default_display_is_markdown_only() {
        assert_eq!(ContentFormat::DEFAULT_DISPLAY, [ContentFormat::Md]);
        assert_eq!(SectionDisplay::default().formats, [ContentFormat::Md]);
        let settings: DisplaySettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.library.formats, [ContentFormat::Md]);
    }
}
