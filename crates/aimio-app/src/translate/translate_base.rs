//! 译文视图：与预览共用同一基座排版（整篇 `RichDoc` → 同一 `LayoutCache`/`LaidDoc`），
//! 不再逐行重拼 Markdown/逐行重排版；跨块 HTML 分组、对齐栈、表格与块间距全部保持原文结构。

use std::path::{Path, PathBuf};
use std::rc::Rc;

use cpui::Ui;

use crate::app::App;
use crate::md_base::{self, DisplayKey, DisplayOptions};
use crate::preview::document_theme::ReadingStyle;
use crate::workspace::reading_base::{
    LinkClick, ReadingBase, advance_jump, maybe_start_jump, reading_scroll_shell, render_document,
};
use crate::workspace::reading_geometry::ReadingGeometry;

#[derive(Clone, PartialEq)]
struct DocCondition {
    display: DisplayKey,
    scale_bits: u32,
    base: PathBuf,
}

/// 译文视图状态：复用基座阅读排版（仅从 App 的译文投影读同一活文档结构）。
pub(crate) struct TranslateViewState {
    revision: u64,
    condition: Option<DocCondition>,
    view: ReadingBase,
    /// 上一帧滚动视口窗口坐标（选区命中边界）。
    scroll_view: (f32, f32),
}

impl TranslateViewState {
    /// 译文视图的阅读基座：与预览阅读同口径开启延迟本地/data 图片解码
    /// （审计 45 附录：译文视图此前在 UI 帧同步读盘解码，分栏拖动逐帧重解）。
    fn deferred_view() -> ReadingBase {
        let mut view = ReadingBase::default();
        view.set_deferred_images(true);
        view
    }

    pub(crate) fn last_layout(&self) -> Option<&crate::md_base::LaidDoc> {
        self.view.last_layout()
    }

    pub(crate) fn local_wanted(&self) -> Vec<crate::md_base::LocalImageWant> {
        self.view.local_wanted()
    }

    pub(crate) fn local_settled(&self, url: &str, max_px: u32) -> bool {
        self.view.local_settled(url, max_px)
    }

    pub(crate) fn apply_local_outcome(
        &mut self,
        url: &str,
        max_px: u32,
        outcome: aimio_markdown::media::image::LocalDecodeOutcome,
    ) -> bool {
        self.view.apply_local_outcome(url, max_px, outcome)
    }
}

impl Default for TranslateViewState {
    fn default() -> Self {
        Self {
            revision: u64::MAX,
            condition: None,
            view: Self::deferred_view(),
            scroll_view: (0.0, 1.0),
        }
    }
}

impl TranslateViewState {
    /// 切文档/离开文档页：释放译文排版状态（Q-211 页面工作集回收）。
    pub(crate) fn clear(&mut self) {
        self.revision = u64::MAX;
        self.condition = None;
        self.view = Self::deferred_view();
    }

    fn prepare(&mut self, condition: &DocCondition, revision: u64) {
        if self.revision != revision {
            self.revision = revision;
            self.view.reset_doc();
        }
        if self.condition.as_ref() != Some(condition) {
            self.condition = Some(condition.clone());
            self.view.reset_doc();
        }
    }
}

/// 译文视图（基座路径）：对照/仅译文共用阅读覆盖层与主题外观、同一排版几何。
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    base: &Path,
    colors: &ReadingStyle,
    geo: ReadingGeometry,
) {
    let mut style = *colors;
    if style.content_width <= 0.0 {
        style.content_width = geo.column.max(1.0);
    }
    let options = DisplayOptions::default();
    let condition = DocCondition {
        display: md_base::display_key(
            style.content_width.max(1.0),
            &style,
            options,
            aimio_markdown::typeset::SourceDisplay::empty(),
            aimio_markdown::typeset::MarkerTransient::empty(),
        ),
        scale_bits: ui.scale_factor().to_bits(),
        base: base.to_path_buf(),
    };
    let mut projected = app.translation_projection.take();
    let revision = app.translation_revision;
    let footnotes = Rc::clone(&app.footnote_index);
    let mut view = std::mem::take(&mut app.translate_base);
    view.prepare(&condition, revision);
    if projected.is_none() {
        // 投影尚未就绪：退回活文档（未译原文）避免空白。
        projected = app
            .rich_editor
            .editor
            .as_ref()
            .map(|editor| editor.doc.clone());
    }
    let mut pending: Option<String> = None;
    let mut link_action: Option<LinkClick> = None;
    if let Some(index) = app.outline_target.take()
        && let Some(block) = app.outline_blocks.get(index).copied()
    {
        app.jump_row = Some(block);
        app.scroll_jump = None;
    }
    let jump_block = app
        .scroll_jump
        .as_ref()
        .map(|jump| jump.block)
        .or(app.jump_row);
    let offset = app.viewport.offset();
    let view_h = ui.window_size().1;
    let page_top = style.typo.page.top;
    let scroll_view = view.scroll_view;

    let mut gifs = std::mem::take(&mut app.gifs);
    let mut remote_images = std::mem::take(&mut app.remote_images);
    let mut lightbox = std::mem::take(&mut app.lightbox);
    let mut menu = std::mem::take(&mut app.menu);
    remote_images.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    let mut jump_offset: Option<f32> = None;
    let mut jump_rendered = false;
    let mut jump_y: Option<f32> = None;
    let mut link_jump: Option<usize> = None;
    let mut preview_action = None;
    let mut selection = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| editor.selection)
        .unwrap_or_default();
    let scroll = {
        let TranslateViewState { view: reading, .. } = &mut view;
        reading_scroll_shell(
            ui,
            geo.column,
            style.typo.page.top,
            style.typo.page.bottom,
            |ui| {
                if let Some(rich) = projected.as_ref() {
                    let mut translation_display = aimio_markdown::typeset::SourceDisplay::EMPTY;
                    let map = render_document(
                        ui,
                        rich,
                        reading,
                        &style,
                        base,
                        None,
                        offset,
                        view_h,
                        page_top,
                        scroll_view,
                        footnotes.as_ref(),
                        &mut remote_images,
                        &mut lightbox,
                        &mut gifs,
                        geo.side_space(),
                        &mut menu,
                        &mut selection,
                        &mut translation_display,
                        aimio_markdown::typeset::MarkerTransient::empty(),
                        &app.wiki_links.status,
                        true,
                    );
                    jump_offset = map.jump_offset;
                    jump_rendered = map.jump_rendered;
                    jump_y = map.jump;
                    link_jump = map.link_jump;
                    preview_action = map.preview_action;
                    if let Some(click) = map.link_action {
                        match click {
                            LinkClick::Translate(key) => pending = Some(key),
                            LinkClick::Task { .. } => {}
                            other => link_action = Some(other),
                        }
                    }
                } else {
                    crate::workspace::panes::render_reading_skeleton(ui, geo.column);
                }
            },
        )
    };
    app.gifs = gifs;
    app.remote_images = remote_images;
    app.lightbox = lightbox;
    app.menu = menu;
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.selection = selection;
    }
    app.translation_projection = projected;
    view.scroll_view = ui
        .scroll_metrics(&scroll)
        .map_or((scroll.rect().y, ui.window_size().1), |metrics| {
            (scroll.rect().y, metrics.viewport.max(1.0))
        });

    let jump_offset = jump_offset
        .and_then(|target| crate::workspace::reading_base::clamp_jump_target(ui, &scroll, target));
    maybe_start_jump(app, jump_block, jump_offset, offset);
    let mut restored = None;
    match app.viewport.take_restore(view.view.last_layout(), page_top) {
        crate::workspace::doc_viewport::ViewportRestore::None => {}
        crate::workspace::doc_viewport::ViewportRestore::Top => {
            // 新文档带锚点跳转（`outline_target` 已落成 jump_row）时优先跳转，不让回顶清掉目标。
            if jump_block.is_none() {
                app.scroll_jump = None;
                app.jump_row = None;
                ui.set_scroll_offset(&scroll, 0.0);
                restored = Some(0.0);
            }
        }
        crate::workspace::doc_viewport::ViewportRestore::Offset(target) => {
            let target = ui
                .scroll_metrics(&scroll)
                .map_or(target, |metrics| target.min(metrics.max_offset()))
                .max(0.0);
            ui.set_scroll_offset(&scroll, target);
            restored = Some(target);
        }
    }
    let requested = advance_jump(
        app,
        ui,
        &scroll,
        offset,
        page_top,
        jump_y.filter(|_| jump_rendered),
    )
    .or(restored);
    let new_offset = requested.unwrap_or_else(|| ui.scroll_offset(&scroll));
    app.reading_scroll_response = Some(scroll);
    if let Some(laid) = view.view.last_layout() {
        app.viewport.record(laid, new_offset, page_top);
    }

    if let Some(key) = pending {
        app.start_translation(Some(vec![key]), ui);
    }
    if let Some(block) = link_jump {
        app.jump_row = Some(block);
        app.scroll_jump = None;
    }
    if let Some(click) = link_action {
        app.handle_link_click(click);
    }
    if let Some(action) = preview_action {
        app.run_preview_action(ui, action);
    }
    let visible = view
        .view
        .visible_source_range(new_offset, view_h, page_top)
        .filter(|range| !range.is_empty());
    if let Some(range) = visible {
        let start = range.start;
        app.visible_blocks = Some(range);
        crate::workspace::outline::sync_active_block(app, start);
    }
    app.translate_base = view;
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use cpui_test::{Harness, Setup};

    #[test]
    fn clear_releases_translated_document() {
        let mut view = super::TranslateViewState {
            revision: 7,
            ..super::TranslateViewState::default()
        };
        view.clear();
        assert_eq!(view.revision, u64::MAX);
        assert!(view.condition.is_none());
        assert!(view.last_layout().is_none());
    }

    /// 译文是原活文档的文本投影（Phase-23 I6）：块数/BlockId/表格行列/HTML 块结构不变，
    /// 同基座排版；仅文本与高度变化。
    #[test]
    fn translation_projection_preserves_blocks_and_structure() {
        let root =
            std::env::temp_dir().join(format!("aimio-phase23-translation-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("doc.md");
        let markdown = "# 标题\n\nEnglish paragraph one.\n\n- item one\n- item two\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n<div align=\"center\">Centered</div>\n";
        std::fs::write(&path, markdown).unwrap();
        let setup = Setup::new()
            .size(1000, 720)
            .theme(crate::theme(false))
            .fonts(crate::preview::fonts::document_fonts());
        let mut harness = Harness::with(
            setup,
            crate::boot::offscreen("preview", Some(path.clone()), None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.config_file = None;
        let deadline = Instant::now() + Duration::from_secs(5);
        while !harness.app.units_ready {
            assert!(Instant::now() < deadline, "document parse timeout");
            harness.frame();
            std::thread::sleep(Duration::from_millis(5));
        }
        harness.settle();
        let reading = harness
            .app
            .base_reading
            .last_layout()
            .expect("reading layout")
            .clone();
        let reading_ids: Vec<_> = reading.blocks.iter().map(|block| block.id).collect();
        let live_ids: Vec<_> = harness
            .app
            .rich_editor
            .editor
            .as_ref()
            .expect("live doc")
            .doc
            .blocks
            .iter()
            .map(|block| block.id)
            .collect();
        let parsed = aimio_markdown::parse::Document::parse(markdown).expect("parse");
        let units = aimio_translate::split_units(&parsed);
        for unit in &units {
            let translated = if unit.kind() == aimio_translate::UnitKind::Table {
                "| 甲 | 乙 |\n|---|---|\n| 壹 | 贰 |"
            } else {
                "中文译文"
            };
            harness.app.cache.insert(unit.key(), translated);
        }
        harness.app.translation_on = true;
        harness.app.translation_side_by_side = false;
        harness.app.rebuild_translation_projection();
        harness.frame();

        let projected = harness
            .app
            .translation_projection
            .as_ref()
            .expect("translation projection");
        let projected_ids: Vec<_> = projected.blocks.iter().map(|block| block.id).collect();
        assert_eq!(projected_ids, live_ids, "投影保留全部 BlockId");
        let table = projected
            .blocks
            .iter()
            .find_map(|block| match &block.kind {
                aimio_markdown::document::BlockKind::Table { header, rows, .. } => {
                    Some((header, rows))
                }
                _ => None,
            })
            .expect("同一张表结构");
        assert_eq!(table.0[0].text, "甲");
        assert_eq!(table.1[0][1].text, "贰");
        assert!(
            projected
                .blocks
                .iter()
                .any(|block| block.text.text == "中文译文")
        );
        assert!(projected.blocks.iter().any(|block| matches!(
            &block.kind,
            aimio_markdown::document::BlockKind::HtmlBlock { raw }
                if raw.contains("Centered")
        )));

        let laid = harness
            .app
            .translate_base
            .last_layout()
            .expect("translation layout");
        assert_eq!(laid.blocks.len(), reading.blocks.len());
        assert_eq!(laid.sources, reading.sources, "结构与块顺序不变");
        let laid_ids: Vec<_> = laid.blocks.iter().map(|block| block.id).collect();
        assert_eq!(laid_ids, reading_ids);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 译文「翻译此段」链接走基座覆盖层：点击后只译该段并回填；原文不变（A6/A12）。
    #[test]
    fn base_translation_this_paragraph_link_starts_translation() {
        let root =
            std::env::temp_dir().join(format!("aimio-w3-translate-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("doc.md");
        let markdown = "# 标题\n\n第一段正文。\n\n第二段正文。\n";
        std::fs::write(&path, markdown).unwrap();
        if let Some(dir) = aimio_config::cache_dir() {
            for domain in [
                aimio_workspace::TranslationDomain::Free,
                aimio_workspace::TranslationDomain::Model,
            ] {
                let _ = std::fs::remove_file(aimio_workspace::translation_cache_path(
                    &dir,
                    &path,
                    &[],
                    domain,
                ));
            }
        }
        let setup = Setup::new()
            .size(1000, 720)
            .theme(crate::theme(false))
            .fonts(crate::preview::fonts::document_fonts());
        let mut harness = Harness::with(
            setup,
            crate::boot::offscreen("document", Some(path.clone()), None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.app.config_file = None;
        let deadline = Instant::now() + Duration::from_secs(5);
        while !harness.app.units_ready {
            assert!(Instant::now() < deadline, "document parse timeout");
            harness.frame();
            std::thread::sleep(Duration::from_millis(5));
        }
        // 手动进入对照视图（不触发窗口自动续译，逐帧由测试控制）。
        harness.app.translation_on = true;
        harness.app.translation_side_by_side = true;
        harness.app.rebuild_translation_projection();
        harness.frame();
        harness.app.pumped_window = harness.app.visible_blocks.clone();
        let label = aimio_i18n::t!("preview-translate-this").to_string();
        let source_before = harness.app.source.clone();
        let link = harness
            .all(cpui_test::Role::Link)
            .into_iter()
            .find(|entry| entry.name() == Some(label.as_str()))
            .expect("translate-this link")
            .rect();
        harness.click_at((link.x + link.w * 0.5, link.y + link.h * 0.5));
        let mut started = false;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            harness.frame();
            started |= harness.app.running;
            let rendered = harness
                .app
                .translation_projection
                .as_ref()
                .is_some_and(|doc| {
                    doc.blocks
                        .iter()
                        .any(|block| block.text.text.contains("【译文】"))
                });
            if started && !harness.app.running && rendered {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "clicking translate-this did not translate (started={started})"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            harness
                .app
                .translation_projection
                .as_ref()
                .is_some_and(|doc| doc
                    .blocks
                    .iter()
                    .any(|block| block.text.text.contains("【译文】")))
        );
        assert_eq!(harness.app.source, source_before);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), markdown);
        let _ = std::fs::remove_dir_all(&root);
    }
}
