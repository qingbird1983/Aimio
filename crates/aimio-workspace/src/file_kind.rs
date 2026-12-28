//! 文件属性分类（纯逻辑，零 UI）：按原始文件名的扩展名归类，供列表/侧栏按属性挂图标。
//! 不读盘、不依赖显示名（列表显示名会去掉 `.md`）。

use std::path::Path;

/// 文件类型（`Folder` 由目录条目使用；`file_kind` 不会返回它）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileKind {
    Folder,
    Markdown,
    Image,
    Code,
    Shell,
    Config,
    Json,
    Data,
    Text,
    Archive,
    Audio,
    Video,
    Font,
    Other,
}

/// 按文件扩展名归类（不区分大小写）；无扩展名/未知类型归 `Other`。
pub fn file_kind(name: &str) -> FileKind {
    let Some(ext) = Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
    else {
        return FileKind::Other;
    };
    match ext.as_str() {
        "md" | "markdown" | "mdx" => FileKind::Markdown,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif" | "tif"
        | "tiff" | "heic" => FileKind::Image,
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" => FileKind::Shell,
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "go" | "java" | "kt"
        | "kts" | "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "cs" | "rb" | "php"
        | "swift" | "lua" | "html" | "htm" | "css" | "scss" | "sass" | "less" | "vue"
        | "svelte" | "sql" | "dart" | "scala" | "r" | "m" | "mm" | "pl" | "ex" | "exs" => {
            FileKind::Code
        }
        "yaml" | "yml" | "toml" | "ini" | "cfg" | "conf" | "env" | "properties" | "xml"
        | "plist" | "editorconfig" => FileKind::Config,
        "json" | "jsonc" | "json5" => FileKind::Json,
        "csv" | "tsv" => FileKind::Data,
        "txt" | "text" | "log" | "rst" | "adoc" | "org" => FileKind::Text,
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" => FileKind::Archive,
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "aac" | "opus" => FileKind::Audio,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" => FileKind::Video,
        "ttf" | "otf" | "woff" | "woff2" | "eot" => FileKind::Font,
        _ => FileKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 设计稿 Phase-28 D1 的漂移锁（审计 40·6）：`ContentFormat` 扩展名表的每一项
    /// 必须被 `file_kind` 认识并落入对应大类——两表加扩展名时只改一处会被这里拦下。
    #[test]
    fn content_format_extensions_all_land_in_file_kind_categories() {
        use aimio_config::ContentFormat;
        for format in ContentFormat::AVAILABLE {
            for ext in format.extensions() {
                let kind = file_kind(&format!("file.{ext}"));
                let ok = match format {
                    ContentFormat::Md => kind == FileKind::Markdown,
                    ContentFormat::Txt => kind == FileKind::Text,
                    ContentFormat::Image => kind == FileKind::Image,
                    ContentFormat::Code => matches!(
                        kind,
                        FileKind::Code
                            | FileKind::Shell
                            | FileKind::Config
                            | FileKind::Json
                            | FileKind::Data
                    ),
                };
                assert!(ok, "extension `{ext}` (format {format:?}) maps to {kind:?}");
            }
        }
    }

    #[test]
    fn file_kind_maps_extensions_case_insensitively() {
        assert_eq!(file_kind("notes.md"), FileKind::Markdown);
        assert_eq!(file_kind("README.MARKDOWN"), FileKind::Markdown);
        assert_eq!(file_kind("cover.PNG"), FileKind::Image);
        assert_eq!(file_kind("main.rs"), FileKind::Code);
        assert_eq!(file_kind("build.ps1"), FileKind::Shell);
        assert_eq!(file_kind("config.toml"), FileKind::Config);
        assert_eq!(file_kind("data.json"), FileKind::Json);
        assert_eq!(file_kind("table.csv"), FileKind::Data);
        assert_eq!(file_kind("notes.txt"), FileKind::Text);
        assert_eq!(file_kind("bundle.zip"), FileKind::Archive);
        assert_eq!(file_kind("voice.mp3"), FileKind::Audio);
        assert_eq!(file_kind("clip.mp4"), FileKind::Video);
        assert_eq!(file_kind("font.woff2"), FileKind::Font);
        assert_eq!(file_kind("LICENSE"), FileKind::Other);
        assert_eq!(
            file_kind(".md"),
            FileKind::Other,
            "dotfile is not an extension"
        );
    }
}
