//! 对照视图与导出：按视图模式把"原文 + 译文"渲染成一份 Markdown。

use std::path::{Path, PathBuf};

use loommd_i18n::{Locale, Text, tr};

use crate::cache::TranslationCache;
use crate::unit::{TranslationUnit, UnitKind};

/// 视图模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    /// 逐段对照：原文后紧跟译文（引用块），未译段落给出「翻译此段」入口。
    Both,
    /// 仅译文：未译段落保留原文——导出 `<文档>.zh.md` 用这个。
    TranslationOnly,
    /// 仅原文。
    SourceOnly,
}

/// 「翻译此段」链接前缀；界面拦截以该前缀开头的链接点击。
pub const TRANSLATE_LINK_PREFIX: &str = "loommd://translate/";

/// 按视图模式渲染：单元之间的原文间隙（空行等）原样保留，原样保留块（代码等）不动。
///
/// `locale` 只影响「未翻译 · 翻译此段」这条界面文案，不影响文档内容。
pub fn render_view(
    source: &str,
    units: &[TranslationUnit],
    cache: &TranslationCache,
    mode: ViewMode,
    locale: Locale,
) -> String {
    if mode == ViewMode::SourceOnly {
        return source.to_owned();
    }
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0;
    for unit in units {
        let range = unit.range();
        if range.start > cursor {
            out.push_str(&source[cursor..range.start]);
        }
        cursor = range.end;

        if !unit.is_translatable() {
            out.push_str(unit.source());
            continue;
        }
        match (mode, cache.get(unit.key())) {
            (ViewMode::TranslationOnly, Some(translation)) => out.push_str(translation),
            (ViewMode::TranslationOnly, None) => out.push_str(unit.source()),
            (_, Some(translation)) => {
                out.push_str(unit.source());
                out.push_str("\n\n");
                // 表格译文不套引用块：`> |` 会把表头 / 分隔行拆成引用里的文本，
                // 整张表退化成段落（Q-030）。原文表 + 译文表并排即可，结构都合法。
                if unit.kind() == UnitKind::Table {
                    out.push_str(translation);
                } else {
                    push_quote(&mut out, translation);
                }
            }
            (_, None) => {
                out.push_str(unit.source());
                out.push_str("\n\n> ");
                out.push_str(tr(locale, Text::Untranslated));
                out.push_str(" · [");
                out.push_str(tr(locale, Text::TranslateThis));
                out.push_str("](");
                out.push_str(TRANSLATE_LINK_PREFIX);
                out.push_str(unit.key());
                out.push(')');
            }
        }
    }
    if cursor < source.len() {
        out.push_str(&source[cursor..]);
    }
    out
}

/// 导出译文文档：仅译文，原样保留块与未译段落保留原文。
pub fn export_translation(
    source: &str,
    units: &[TranslationUnit],
    cache: &TranslationCache,
    locale: Locale,
) -> String {
    render_view(source, units, cache, ViewMode::TranslationOnly, locale)
}

/// 译文导出路径：`doc.md` → `doc.zh.md`。
pub fn export_path(document: &Path) -> PathBuf {
    let mut name = document
        .file_stem()
        .map(|stem| stem.to_os_string())
        .unwrap_or_default();
    name.push(".zh.md");
    document.with_file_name(name)
}

/// 译文缓存路径：与文档同目录的 `doc.zh.cache.json`（原文永不被改写）。
pub fn cache_path(document: &Path) -> PathBuf {
    let mut name = document
        .file_stem()
        .map(|stem| stem.to_os_string())
        .unwrap_or_default();
    name.push(".zh.cache.json");
    document.with_file_name(name)
}

fn push_quote(out: &mut String, text: &str) {
    for (index, line) in text.lines().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str("> ");
        out.push_str(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_path_replaces_extension() {
        assert_eq!(
            export_path(Path::new("docs/readme.md")),
            PathBuf::from("docs/readme.zh.md")
        );
        assert_eq!(
            export_path(Path::new("readme")),
            PathBuf::from("readme.zh.md")
        );
    }

    #[test]
    fn cache_path_sits_next_to_document() {
        assert_eq!(
            cache_path(Path::new("docs/readme.md")),
            PathBuf::from("docs/readme.zh.cache.json")
        );
    }

    #[test]
    fn quote_prefixes_every_line() {
        let mut out = String::new();
        push_quote(&mut out, "第一行\n第二行");
        assert_eq!(out, "> 第一行\n> 第二行");
    }

    #[test]
    fn table_translation_is_rendered_as_a_table_not_a_quote() {
        let source = "| Name | Value |\n|---|---|\n| a | 1 |\n";
        let doc = loommd_md::Document::parse(source).expect("parse table");
        let units = crate::unit::split_units(&doc);
        let mut cache = TranslationCache::new();
        for unit in &units {
            if unit.kind() == UnitKind::Table {
                cache.insert(unit.key(), "| 名称 | 数值 |\n|---|---|\n| 甲 | 一 |");
            }
        }

        let out = render_view(source, &units, &cache, ViewMode::Both, Locale::ZhCn);
        assert!(out.contains("| 名称 | 数值 |"), "{out}");
        assert!(
            !out.lines().any(|line| line.starts_with("> |")),
            "table must not be quoted:\n{out}"
        );
    }
}
