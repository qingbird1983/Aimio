//! 译文视图:块级行数据 + 逐段对照渲染(原版 translate_view.rs 同一模型)。
//!
//! 一行一个顶层块;行的译文状态在 [`build_rows`](数据面)里由单元与缓存推导,
//! 渲染按 [`TranslationRow`] 三态呈现。流式块指向「序最小的在飞段」,
//! 由 UI 的 150ms 节拍合入当前块。
//!
//! 对照模式:原文块在上、译文块在下(引用样式;表格等宽块不套引用,
//! 与原版口径一致)。未译段落渲染「未翻译 · 翻译此段」,点击只译该段。

use std::ops::Range;
use std::sync::{Arc, Mutex};

use aimio_i18n::Text;
use aimio_translate::TranslationCache;
use cpui::Ui;

use crate::app::App;
use crate::document_theme::DocumentColors;
use crate::md_view;

/// 一个顶层块的译文行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TranslationRow {
    /// 该块没有可译单元(代码块 / 分隔线 / frontmatter 等):只渲染原文。
    Verbatim,
    /// 块内可译单元全部命中缓存:拼接的译文。
    Translated(String),
    /// 块内有未译单元:记录首个未译键(「翻译此段」的目标)。
    Pending { key: String },
}

/// 在飞段的部分译文:后台线程只追加;UI 150ms 节拍读取上屏。
#[derive(Clone)]
pub(crate) struct StreamingBlock {
    pub(crate) key: String,
    pub(crate) text: Arc<Mutex<String>>,
}

impl StreamingBlock {
    /// 读出当前缓冲快照(锁粒度极短,复制小字符串)。
    pub(crate) fn snapshot(&self) -> String {
        self.text
            .lock()
            .map(|text| text.clone())
            .unwrap_or_default()
    }
}

/// 由块范围、单元与缓存推导每个块的译文行(数据面,纯函数;单测覆盖)。
pub(crate) fn build_rows(
    block_ranges: &[Range<usize>],
    units: &[aimio_translate::TranslationUnit],
    cache: &TranslationCache,
) -> Vec<TranslationRow> {
    block_ranges
        .iter()
        .map(|block| {
            let mut keys: Vec<&str> = Vec::new();
            let mut first_uncached: Option<&str> = None;
            for unit in units {
                if !unit.is_translatable() || !block.contains(&unit.range().start) {
                    continue;
                }
                let key = unit.key();
                keys.push(key);
                if first_uncached.is_none() && cache.get(key).is_none() {
                    first_uncached = Some(key);
                }
            }
            if keys.is_empty() {
                return TranslationRow::Verbatim;
            }
            if let Some(key) = first_uncached {
                return TranslationRow::Pending {
                    key: key.to_owned(),
                };
            }
            let translated: Vec<String> = keys
                .iter()
                .filter_map(|key| cache.get(key).map(str::to_owned))
                .collect();
            TranslationRow::Translated(translated.join("\n\n"))
        })
        .collect()
}

/// 对照 / 仅译文视图(虚拟列表,一行一个顶层块)。
///
/// 借用面:列表闭包期间只读 `source_doc` / `translation_rows` / `stream_units`,
/// 「翻译此段」点击收集到 `pending`,渲染后统一执行(需要 `&mut App`)。
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    base: &std::path::Path,
    colors: &DocumentColors,
) {
    let side_by_side = app.translation_side_by_side;
    let locale = app.locale;
    let mut pending: Option<String> = None;

    // 解构出列表闭包的借用面(闭包期间不再整体借用 app)。
    let App {
        source_doc,
        translation_rows,
        stream_units,
        streamed: _,
        running,
        ..
    } = app;
    let Some(doc) = source_doc.as_ref() else {
        return;
    };
    let count = translation_rows.len();
    let streaming = stream_units
        .values()
        .next()
        .map(|block| (block.key.clone(), block.snapshot()));

    ui.list(count)
        .estimated_row_height(48)
        .fill()
        .show(|ui, index| {
            let Some(row) = translation_rows.get(index) else {
                return;
            };
            let Some(block) = doc.blocks().get(index) else {
                return;
            };
            ui.column().w_fill().gap(6).pb(10).children(|ui| {
                // 对照模式先给原文;仅译文模式未译块也回落到原文(原版口径)。
                if side_by_side || matches!(row, TranslationRow::Pending { .. }) {
                    md_view::render_block(ui, base, doc, block, colors, 0);
                }
                match row {
                    TranslationRow::Verbatim => {
                        if !side_by_side {
                            md_view::render_block(ui, base, doc, block, colors, 0);
                        }
                    }
                    TranslationRow::Translated(text) => {
                        render_translation_text(ui, text, colors);
                    }
                    TranslationRow::Pending { key } => {
                        // 流式块命中当前行时优先展示进行中的部分译文。
                        let mut streaming_here = false;
                        if let Some((stream_key, text)) = &streaming
                            && stream_key == key
                            && !text.is_empty()
                        {
                            streaming_here = true;
                            render_translation_text(ui, text, colors);
                            ui.row().gap(6).children(|ui| {
                                ui.spinner().size(14.);
                                ui.text(aimio_i18n::tr(locale, Text::Parsing)).muted();
                            });
                        }
                        if !streaming_here && *running {
                            ui.text(aimio_i18n::tr(locale, Text::Parsing)).muted();
                        } else if !streaming_here {
                            // 未译:提示 + 「翻译此段」链接(link key = 内容键)。
                            let element = ui.rich_text::<String>(|t| {
                                t.text(format!(
                                    "{} · ",
                                    aimio_i18n::tr(locale, Text::Untranslated)
                                ))
                                .muted();
                                t.link(aimio_i18n::tr(locale, Text::TranslateThis), key.clone());
                            });
                            if let Some(key_clicked) = element.selectable().clicked_key() {
                                pending = Some(key_clicked);
                            }
                        }
                    }
                }
            });
        });

    if let Some(key) = pending {
        app.start_translation(Some(vec![key]), ui);
    }
}

/// 译文文本:引用样式的左线 + 次要色(与原版「对照模式译文套引用块」一致;
/// 表格等例外随块级 md 渲染升级收紧)。
fn render_translation_text(ui: &mut Ui<'_>, text: &str, colors: &DocumentColors) {
    ui.row()
        .w_fill()
        .gap(crate::md_view::QUOTE_PAD)
        .children(|ui| {
            ui.column()
                .w(crate::md_view::QUOTE_BAR)
                .bg(colors.quote_border);
            ui.column().w_fill().children(|ui| {
                ui.text(text.to_owned()).text_color(colors.quote_text);
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_md::Document as MdDocument;
    use aimio_translate::split_units;

    fn rows(source: &str, cache: &TranslationCache) -> Vec<TranslationRow> {
        let doc = MdDocument::parse(source).expect("parse");
        let units = split_units(&doc);
        let ranges: Vec<Range<usize>> = doc.blocks().iter().map(|block| block.range()).collect();
        build_rows(&ranges, &units, cache)
    }

    #[test]
    fn verbatim_blocks_have_no_row_state() {
        let rows = rows("```\ncode\n```\n\n---\n", &TranslationCache::new());
        assert!(matches!(rows[0], TranslationRow::Verbatim));
        assert!(matches!(rows[1], TranslationRow::Verbatim));
    }

    #[test]
    fn untranslated_paragraphs_are_pending() {
        let rows = rows("第一段。\n", &TranslationCache::new());
        assert!(matches!(rows[0], TranslationRow::Pending { .. }));
    }

    #[test]
    fn cached_units_render_translated() {
        let doc = MdDocument::parse("第一段。\n").expect("parse");
        let units = split_units(&doc);
        let mut cache = TranslationCache::new();
        cache.set_scope("test");
        cache.insert(units[0].key().to_owned(), "First paragraph.".to_owned());
        let rows = rows("第一段。\n", &cache);
        assert_eq!(
            rows[0],
            TranslationRow::Translated("First paragraph.".to_owned())
        );
    }

    #[test]
    fn multi_unit_blocks_join_translations() {
        let source = "- 项目一\n- 项目二\n";
        let doc = MdDocument::parse(source).expect("parse");
        let units = split_units(&doc);
        let mut cache = TranslationCache::new();
        cache.set_scope("test");
        for (index, unit) in units.iter().enumerate() {
            if unit.is_translatable() {
                cache.insert(unit.key().to_owned(), format!("Item {index}"));
            }
        }
        let rows = rows(source, &cache);
        assert!(matches!(rows[0], TranslationRow::Translated(_)));
    }
}
