//! 对照视图与导出：按视图模式把"原文 + 译文"渲染成一份 Markdown。

use std::ops::Range;
use std::path::{Path, PathBuf};

use loommd_i18n::{Locale, Text, tr};

use crate::cache::TranslationCache;
use crate::key::content_key;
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

/// 标题锚点：原文范围 → 该标题在渲染文本里的范围（大纲跳转用）。
///
/// 对照模式只覆盖原文标题那一行（不含后面的译文引用块）；仅译文模式覆盖译文
/// （未译时是原文）。`SourceOnly` 不需要锚点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadingAnchor {
    pub source: Range<usize>,
    pub rendered: Range<usize>,
}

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
    render_view_anchored(source, units, cache, mode, locale).0
}

/// 与 [`render_view`] 相同，同时返回每个标题的渲染范围（大纲跳转用）。
pub fn render_view_anchored(
    source: &str,
    units: &[TranslationUnit],
    cache: &TranslationCache,
    mode: ViewMode,
    locale: Locale,
) -> (String, Vec<HeadingAnchor>) {
    if mode == ViewMode::SourceOnly {
        return (source.to_owned(), Vec::new());
    }
    let mut out = String::with_capacity(source.len());
    let mut anchors = Vec::new();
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
        let heading = unit.kind() == UnitKind::Heading;
        let rendered = push_rendered_unit(&mut out, unit, cache.get(unit.key()), mode, locale);
        if heading {
            anchors.push(HeadingAnchor {
                source: range.clone(),
                rendered,
            });
        }
    }
    if cursor < source.len() {
        out.push_str(&source[cursor..]);
    }
    (out, anchors)
}

/// 把单元按视图模式写进 `out`，返回该单元自身内容的渲染范围（标题锚点用）。
///
/// 对照模式的译文引用块不算在返回范围里：大纲只跳到原文标题那一行。
fn push_rendered_unit(
    out: &mut String,
    unit: &TranslationUnit,
    translation: Option<&str>,
    mode: ViewMode,
    locale: Locale,
) -> Range<usize> {
    let start = out.len();
    match (mode, translation) {
        (ViewMode::TranslationOnly, Some(translation)) => {
            out.push_str(translation);
            start..out.len()
        }
        (ViewMode::TranslationOnly, None) => {
            out.push_str(unit.source());
            start..out.len()
        }
        (_, Some(translation)) => {
            out.push_str(unit.source());
            let end = out.len();
            out.push_str("\n\n");
            // 表格译文不套引用块：`> |` 会把表头 / 分隔行拆成引用里的文本，
            // 整张表退化成段落（Q-030）。原文表 + 译文表并排即可，结构都合法。
            if unit.kind() == UnitKind::Table {
                out.push_str(translation);
            } else {
                push_quote(out, translation);
            }
            start..end
        }
        (_, None) => {
            out.push_str(unit.source());
            let end = out.len();
            out.push_str("\n\n> ");
            out.push_str(tr(locale, Text::Untranslated));
            out.push_str(" · [");
            out.push_str(tr(locale, Text::TranslateThis));
            out.push_str("](");
            out.push_str(TRANSLATE_LINK_PREFIX);
            out.push_str(unit.key());
            out.push(')');
            start..end
        }
    }
}

/// 按**顶层块**逐块渲染译文：每块一段 Markdown，供块级视图原地流式回填（Q-037）。
///
/// 输出的第 i 项对应 `blocks[i]`；块内单元之间的原文（列表符号、引用前缀等）原样保留，
/// 块与块之间的空行由视图的行间距代替。`partial = Some((unit_key, text))` 时，
/// 该单元用这份尚未完成的译文渲染——只有正在生成的那一块会变化。
///
/// 顺序由调用方保证：`partial` 只给当前最早未完成的单元，完成结果按文档顺序写入缓存，
/// 不存在后块先回填。
pub fn render_blocks(
    source: &str,
    units: &[TranslationUnit],
    blocks: &[Range<usize>],
    cache: &TranslationCache,
    mode: ViewMode,
    locale: Locale,
    partial: Option<(&str, &str)>,
) -> Vec<String> {
    let mut rows = Vec::with_capacity(blocks.len());
    if mode == ViewMode::SourceOnly {
        rows.extend(blocks.iter().map(|block| source[block.clone()].to_owned()));
        return rows;
    }
    let mut next_unit = 0;
    for block in blocks {
        while next_unit < units.len() && units[next_unit].range().end <= block.start {
            next_unit += 1;
        }
        let first = next_unit;
        while next_unit < units.len() && units[next_unit].range().start < block.end {
            next_unit += 1;
        }
        rows.push(render_block(
            source,
            &units[first..next_unit],
            block,
            cache,
            mode,
            locale,
            partial,
        ));
    }
    rows
}

/// 单个顶层块的渲染（空行不跨块，块内间隙原样保留）。
fn render_block(
    source: &str,
    units: &[TranslationUnit],
    block: &Range<usize>,
    cache: &TranslationCache,
    mode: ViewMode,
    locale: Locale,
    partial: Option<(&str, &str)>,
) -> String {
    let mut out = String::new();
    let mut cursor = block.start;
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
        let translation = match partial {
            Some((key, text)) if key == unit.key() => Some(text),
            _ => cache.get(unit.key()),
        };
        push_rendered_unit(&mut out, unit, translation, mode, locale);
    }
    if cursor < block.end {
        out.push_str(&source[cursor..block.end]);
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

/// 译文缓存路径：用户数据目录 `cache/<文档路径哈希>.json`（不再写进文档目录）。
///
/// 文件名取文档绝对路径的 SHA-256 前 16 位，避免同名文档互相覆盖。
pub fn cache_path(cache_dir: &Path, document: &Path) -> PathBuf {
    let key = content_key(&document.display().to_string());
    cache_dir.join(format!("{}.json", &key[..16]))
}

/// 旧版缓存位置（文档同目录的 `doc.zh.cache.json`），只用于兼容读取。
pub fn legacy_cache_path(document: &Path) -> PathBuf {
    let mut name = document
        .file_stem()
        .map(|stem| stem.to_os_string())
        .unwrap_or_default();
    name.push(".zh.cache.json");
    document.with_file_name(name)
}

/// 载入文档缓存：优先新位置；新位置没有时读一次旧位置（旧版本留下的文件）。
/// 返回缓存与**新**缓存文件路径——保存总是写新位置。
pub fn load_cache(cache_dir: &Path, document: &Path) -> (TranslationCache, PathBuf) {
    let path = cache_path(cache_dir, document);
    if let Ok(cache) = TranslationCache::load(&path)
        && !cache.is_empty()
    {
        return (cache, path);
    }
    if let Ok(legacy) = TranslationCache::load(&legacy_cache_path(document))
        && !legacy.is_empty()
    {
        return (legacy, path);
    }
    (TranslationCache::default(), path)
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
    fn cache_path_lives_in_the_cache_directory() {
        let path = cache_path(Path::new("cache"), Path::new("docs/readme.md"));
        assert_eq!(path.parent(), Some(Path::new("cache")));
        let name = path.file_name().and_then(|name| name.to_str()).unwrap();
        assert_eq!(name.len(), 21);
        assert!(name.ends_with(".json"));
    }

    #[test]
    fn legacy_cache_path_sits_next_to_document() {
        assert_eq!(
            legacy_cache_path(Path::new("docs/readme.md")),
            PathBuf::from("docs/readme.zh.cache.json")
        );
    }

    #[test]
    fn load_cache_prefers_new_location_and_falls_back_to_legacy() {
        let dir = std::env::temp_dir().join(format!(
            "loommd-cache-move-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let document = dir.join("doc.md");
        let cache_dir = dir.join("cache");

        let mut legacy = TranslationCache::new();
        legacy.insert("k", "旧译文");
        legacy
            .save(&legacy_cache_path(&document))
            .expect("save legacy");

        let (cache, path) = load_cache(&cache_dir, &document);
        assert_eq!(cache.get("k"), Some("旧译文"));
        assert_eq!(path, cache_path(&cache_dir, &document));

        std::fs::create_dir_all(&cache_dir).expect("cache dir");
        let mut new = TranslationCache::new();
        new.insert("k", "新译文");
        new.save(&path).expect("save new");

        let (cache, _) = load_cache(&cache_dir, &document);
        assert_eq!(cache.get("k"), Some("新译文"));
        std::fs::remove_dir_all(&dir).ok();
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

    #[test]
    fn render_blocks_keeps_one_row_per_top_level_block() {
        let source = "# 标题\n\n第一段。\n\n第二段。\n";
        let doc = loommd_md::Document::parse(source).expect("parse");
        let units = crate::unit::split_units(&doc);
        let blocks: Vec<Range<usize>> = doc.blocks().iter().map(|block| block.range()).collect();
        let rows = render_blocks(
            source,
            &units,
            &blocks,
            &TranslationCache::new(),
            ViewMode::Both,
            Locale::ZhCn,
            None,
        );
        assert_eq!(rows.len(), blocks.len());
        assert!(rows[0].starts_with("# 标题"), "{:?}", rows[0]);
        assert!(rows[1].starts_with("第一段。"), "{:?}", rows[1]);
        assert!(rows[2].starts_with("第二段。"), "{:?}", rows[2]);
    }

    #[test]
    fn render_blocks_replaces_only_the_streaming_unit() {
        let source = "第一段。\n\n第二段。\n";
        let doc = loommd_md::Document::parse(source).expect("parse");
        let units = crate::unit::split_units(&doc);
        let blocks: Vec<Range<usize>> = doc.blocks().iter().map(|block| block.range()).collect();
        let mut cache = TranslationCache::new();
        let first = &units[0];
        cache.insert(first.key(), "第一段译文。");
        let streaming = units[1].key();

        let rows = render_blocks(
            source,
            &units,
            &blocks,
            &cache,
            ViewMode::TranslationOnly,
            Locale::ZhCn,
            Some((streaming, "第二段正在")),
        );
        assert_eq!(rows[0], "第一段译文。");
        assert_eq!(rows[1], "第二段正在");
    }

    #[test]
    fn heading_anchor_points_at_the_source_heading() {
        let source = "# 标题\n\n正文。\n";
        let doc = loommd_md::Document::parse(source).expect("parse");
        let units = crate::unit::split_units(&doc);

        let (rendered, anchors) = render_view_anchored(
            source,
            &units,
            &TranslationCache::new(),
            ViewMode::Both,
            Locale::ZhCn,
        );
        assert_eq!(anchors.len(), 1);
        assert_eq!(&rendered[anchors[0].rendered.clone()], "# 标题");
    }

    #[test]
    fn translated_heading_anchor_points_at_its_translation() {
        let source = "# 标题\n\n正文。\n";
        let doc = loommd_md::Document::parse(source).expect("parse");
        let units = crate::unit::split_units(&doc);
        let mut cache = TranslationCache::new();
        for unit in &units {
            if unit.kind() == UnitKind::Heading {
                cache.insert(unit.key(), "标题译文");
            }
        }

        let (rendered, anchors) = render_view_anchored(
            source,
            &units,
            &cache,
            ViewMode::TranslationOnly,
            Locale::ZhCn,
        );
        assert_eq!(&rendered[anchors[0].rendered.clone()], "标题译文");
    }
}
