//! 预览图片右键菜单的数据模型（Q-245）：路径相对/绝对、复制 Markdown 文本与默认另存名，
//! 纯计算零 UI/零 IO（app 只渲染与执行）。

use std::path::{Path, PathBuf};

use aimio_markdown::document::image_markdown;

use crate::path::{absolute, native, relative_under};

/// 图片右键菜单所需数据（打开菜单时由图片元信息一次性算出并快照）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImageMenuData {
    /// 本地源文件路径（相对文档目录或绝对；远程/data URL 为 None）。
    pub local_source: Option<PathBuf>,
    /// 相对当前文档目录的源文件路径（文档有目录且为本地源时）。
    pub relative_path: Option<String>,
    /// 本地源文件绝对路径。
    pub absolute_path: Option<String>,
    /// 重建的 `![alt](url "title")`（URL 为空时 None）。
    pub markdown: Option<String>,
    /// 另存为默认文件名（本地源取源文件名；否则 URL 末段改 `.png`）。
    pub default_save_name: String,
}

fn is_remote_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("//")
        || lower.starts_with("data:")
}

/// 由图片元信息产出菜单数据。`base` 为文档所在目录（未保存文档为空路径/None）。
pub fn image_menu_data(
    url: &str,
    alt: &str,
    title: Option<&str>,
    source: Option<&Path>,
    base: Option<&Path>,
) -> ImageMenuData {
    let url = url.trim();
    let local_source = source
        .filter(|path| !path.as_os_str().is_empty() && !is_remote_url(&path.to_string_lossy()))
        .map(Path::to_path_buf);
    let markdown = (!url.is_empty()).then(|| image_markdown(alt, url, title));
    let relative_path = local_source.as_deref().and_then(|path| {
        let base = base.filter(|base| !base.as_os_str().is_empty());
        if let Some(base) = base
            && let Some(relative) = relative_under(path, base)
        {
            return Some(native_text(&relative));
        }
        // 仅纯相对 URL（非根相对 `/...` / `\...`）可原样归一作文档相对路径；
        // 根相对或绝对 URL 在 base 外时无从计算相对路径，返回 None（审计 45 附录）。
        let url_path = Path::new(url);
        if !is_remote_url(url) && url_path.is_relative() && !url.starts_with(['/', '\\']) {
            return Some(native_text(&aimio_translate::folded_path(url_path)));
        }
        None
    });
    let absolute_path = local_source.as_deref().map(|path| {
        let resolved = if path.is_absolute() {
            path.to_path_buf()
        } else {
            absolute(path)
        };
        // 折叠 `..`/`.` 与分隔符（审计 45 附录：绝对路径此前保留原始点段）。
        native_text(&aimio_translate::folded_path(&resolved))
    });
    let default_save_name = default_save_name(local_source.as_deref(), url, alt);
    ImageMenuData {
        local_source,
        relative_path,
        absolute_path,
        markdown,
        default_save_name,
    }
}

fn native_text(path: &Path) -> String {
    native(path).to_string_lossy().into_owned()
}

fn default_save_name(source: Option<&Path>, url: &str, alt: &str) -> String {
    if let Some(name) = source
        .and_then(|path| path.file_name())
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
    {
        return name.to_owned();
    }
    if url.trim().to_ascii_lowercase().starts_with("data:") {
        return "image.png".to_owned();
    }
    let clean = url.split(['?', '#']).next().unwrap_or(url);
    let segment = clean.rsplit(['/', '\\']).next().unwrap_or(clean).trim();
    if segment.is_empty() {
        return "image.png".to_owned();
    }
    let stem = segment.rsplit_once('.').map_or(segment, |(stem, _)| stem);
    let stem = if stem.is_empty() { alt.trim() } else { stem };
    let stem = if stem.is_empty() { "image" } else { stem };
    format!("{stem}.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_source_yields_relative_absolute_and_markdown() {
        let data = image_menu_data(
            "assets/图 1.png",
            "示意",
            Some("标题"),
            Some(Path::new("docs/assets/图 1.png")),
            Some(Path::new("docs")),
        );
        let expected_relative = format!("assets{}图 1.png", std::path::MAIN_SEPARATOR);
        assert_eq!(
            data.relative_path.as_deref(),
            Some(expected_relative.as_str())
        );
        let suffix = format!("assets{}图 1.png", std::path::MAIN_SEPARATOR);
        assert!(
            data.absolute_path
                .as_deref()
                .is_some_and(|path| path.ends_with(&suffix))
        );
        assert_eq!(
            data.markdown.as_deref(),
            Some("![示意](<assets/图 1.png> \"标题\")")
        );
        assert_eq!(data.default_save_name, "图 1.png");
        assert_eq!(
            data.local_source.as_deref(),
            Some(Path::new("docs/assets/图 1.png"))
        );
    }

    #[test]
    fn absolute_url_source_derives_relative_under_document_dir() {
        let data = image_menu_data(
            "E:/pics/a.png",
            "",
            None,
            Some(Path::new("E:/pics/a.png")),
            Some(Path::new("E:/work/doc")),
        );
        // 不在文档目录下时没有相对路径，但绝对路径与默认名可用。
        assert_eq!(data.relative_path, None);
        assert_eq!(data.default_save_name, "a.png");
        assert_eq!(data.markdown.as_deref(), Some("![](E:/pics/a.png)"));

        let under = image_menu_data(
            "E:/work/doc/pics/a.png",
            "",
            None,
            Some(Path::new("E:/work/doc/pics/a.png")),
            Some(Path::new("E:/work/doc")),
        );
        let expected = format!("pics{}a.png", std::path::MAIN_SEPARATOR);
        assert_eq!(under.relative_path.as_deref(), Some(expected.as_str()));
    }

    #[test]
    fn remote_data_and_missing_source_degrade_gracefully() {
        let remote = image_menu_data(
            "https://x/y.png?q=1#f",
            "图",
            None,
            None,
            Some(Path::new("docs")),
        );
        assert_eq!(remote.local_source, None);
        assert_eq!(remote.relative_path, None);
        assert_eq!(remote.absolute_path, None);
        assert_eq!(remote.default_save_name, "y.png");
        assert_eq!(
            remote.markdown.as_deref(),
            Some("![图](https://x/y.png?q=1#f)")
        );

        let data = image_menu_data("data:image/png;base64,AAAA", "", None, None, None);
        assert_eq!(data.default_save_name, "image.png");
        assert_eq!(data.relative_path, None);
        assert_eq!(data.absolute_path, None);

        let empty = image_menu_data("", "", None, None, None);
        assert_eq!(empty.markdown, None);
        assert_eq!(empty.default_save_name, "image.png");
    }

    #[test]
    fn root_relative_and_dotted_paths_normalize() {
        let expected = format!("pics{}a.png", std::path::MAIN_SEPARATOR);
        let root_rel = image_menu_data(
            "/pics/a.png",
            "",
            None,
            Some(Path::new("E:/work/doc/pics/a.png")),
            Some(Path::new("E:/work/doc")),
        );
        assert_eq!(root_rel.relative_path.as_deref(), Some(expected.as_str()));

        let outside = image_menu_data(
            "/pics/a.png",
            "",
            None,
            Some(Path::new("E:/pics/a.png")),
            Some(Path::new("E:/work/doc")),
        );
        assert_eq!(
            outside.relative_path, None,
            "root-relative URL must not leak as a document-relative path"
        );

        let dotted = image_menu_data(
            "./pics/a.png",
            "",
            None,
            Some(Path::new("E:/work/doc/./pics/../pics/a.png")),
            Some(Path::new("E:/work/doc")),
        );
        assert_eq!(dotted.relative_path.as_deref(), Some(expected.as_str()));
        let absolute = dotted.absolute_path.as_deref().expect("absolute path");
        assert!(
            !absolute.contains("..") && !absolute.contains("/./"),
            "dot segments folded: {absolute}"
        );
    }
}
