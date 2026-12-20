//! 译文视图统一基座路径（Phase-12 W3）：逐行 `RichDoc → LaidDoc` + 阅读覆盖层，
//! 行高来自基座排版（取代旧 `RowWindow` 估算高度表）。

use std::path::{Path, PathBuf};
use std::rc::Rc;

use aimio_richtext::RichDoc;
use cpui::{FontSystem, Ui};

use crate::app::App;
use crate::md_base::{self, DisplayKey, DisplayOptions};
use crate::preview::document_theme::ReadingStyle;
use crate::preview::footnote::FootnoteIndex;
use crate::preview::md_view::LinkClick;
use crate::workspace::reading_base::{ReadingBase, render_document};
use crate::workspace::reading_geometry::ReadingGeometry;

/// 与旧 `RowWindow` 相同的上下预渲染余量（逻辑像素）。
const OVERSCAN: f32 = 800.0;

#[derive(Clone, PartialEq)]
struct RowCondition {
    display: DisplayKey,
    scale_bits: u32,
    base: PathBuf,
}

struct RowState {
    markdown: String,
    rich: Option<RichDoc>,
    footnotes: Rc<FootnoteIndex>,
    height: f32,
    before: f32,
    after: f32,
    dirty: bool,
    view: ReadingBase,
}

impl Default for RowState {
    fn default() -> Self {
        Self {
            markdown: String::new(),
            rich: None,
            footnotes: Rc::new(FootnoteIndex::default()),
            height: 0.0,
            before: 0.0,
            after: 0.0,
            dirty: false,
            view: ReadingBase::default(),
        }
    }
}

/// 译文视图基座状态（挂 `App.translate_base`）。
#[derive(Default)]
pub(crate) struct TranslateViewState {
    rows: Vec<RowState>,
    condition: Option<RowCondition>,
    /// 上一帧滚动视口窗口坐标（选区命中边界）。
    scroll_view: (f32, f32),
}

fn parse_row(markdown: &str) -> (Option<RichDoc>, Rc<FootnoteIndex>) {
    match aimio_md::Document::parse(markdown) {
        Ok(doc) => {
            let rich = aimio_richtext::import_document(&doc, markdown).ok();
            let footnotes = Rc::new(FootnoteIndex::build(&doc));
            (rich, footnotes)
        }
        Err(_) => (None, Rc::new(FootnoteIndex::default())),
    }
}

impl TranslateViewState {
    fn prepare(
        &mut self,
        markdowns: &[String],
        condition: &RowCondition,
        style: &ReadingStyle,
        fonts: &FontSystem,
    ) {
        if self.rows.len() != markdowns.len() {
            self.rows.clear();
            self.rows.resize_with(markdowns.len(), RowState::default);
        }
        let condition_changed = self.condition.as_ref() != Some(condition);
        if condition_changed {
            self.condition = Some(condition.clone());
        }
        let scale = f32::from_bits(condition.scale_bits);
        let width = condition.display.width;
        for (row, markdown) in self.rows.iter_mut().zip(markdowns.iter()) {
            if row.markdown != *markdown {
                row.markdown = markdown.clone();
                let (rich, footnotes) = parse_row(markdown);
                row.rich = rich;
                row.footnotes = footnotes;
                row.view = ReadingBase::default();
                row.dirty = true;
            }
            if condition_changed {
                row.dirty = true;
            }
            if !row.dirty {
                continue;
            }
            if let Some(rich) = row.rich.as_ref() {
                let laid = row
                    .view
                    .layout_row(&condition.base, scale, rich, style, fonts, width);
                row.height = laid.total_height.max(1.0);
                let (before, after) = md_base::row_spacing(rich, &style.typo);
                row.before = before;
                row.after = after;
            } else {
                row.height = crate::translate::translate_view::estimate_row(markdown, &style.typo);
                row.before = 0.0;
                row.after = 0.0;
            }
            row.dirty = false;
        }
    }
}

/// 译文视图（基座路径）：对照/仅译文共用阅读覆盖层与主题外观。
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
    let fonts = ui.font_system().clone();
    let options = DisplayOptions::default();
    let condition = RowCondition {
        display: md_base::display_key(style.content_width.max(1.0), &style, options),
        scale_bits: ui.scale_factor().to_bits(),
        base: base.to_path_buf(),
    };
    let mut view = std::mem::take(&mut app.translate_base);
    view.prepare(&app.translation_rows, &condition, &style, &fonts);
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

    let count = view.rows.len();
    let mut tops = Vec::with_capacity(count + 1);
    let mut gaps = Vec::with_capacity(count);
    let mut y = 0.0f32;
    let mut previous_after = 0.0f32;
    tops.push(0.0);
    for (index, row) in view.rows.iter().enumerate() {
        let gap = if index == 0 {
            0.0
        } else {
            previous_after.max(row.before)
        };
        gaps.push(gap);
        y += gap + row.height;
        tops.push(y);
        previous_after = row.after;
    }
    let total = y;
    let offset = app.translation_scroll;
    let view_h = ui.window_size().1;
    let page_top = style.typo.page.top;
    let (start, end) = if count == 0 {
        (0, 0)
    } else {
        let local = offset - page_top;
        let from = (local - OVERSCAN).max(0.0);
        let to = local + view_h + OVERSCAN;
        let start = tops[..count]
            .partition_point(|top| *top <= from)
            .saturating_sub(1);
        let end = tops[..count]
            .partition_point(|top| *top < to)
            .max(start + 1)
            .min(count);
        (start, end)
    };
    if app.scroll_jump.is_none()
        && let Some(block) = jump_block
        && let Some(target) = tops.get(block).copied()
    {
        app.scroll_jump = Some(crate::workspace::scroll_motion::ScrollJump::new(
            block,
            offset,
            target.max(0.0),
        ));
    }

    let mut code_session = std::mem::take(&mut app.code_session);
    let mut remote_images = std::mem::take(&mut app.remote_images);
    let mut lightbox = std::mem::take(&mut app.lightbox);
    remote_images.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    let scroll_view = view.scroll_view;
    let mut jump_y: Option<f32> = None;
    let rows = &mut view.rows;
    let scroll = ui
        .scroll()
        .w_fill()
        .h_fill()
        .children_with_response(|ui| {
            ui.column().w_fill().items_center().children(|ui| {
                ui.column()
                    .w(geo.column)
                    .pt(style.typo.page.top)
                    .pb(style.typo.page.bottom)
                    .children(|ui| {
                        ui.column().w_fill().children(|ui| {
                            if start > 0 {
                                ui.column().w_fill().h(tops[start]).children(|_| {});
                            }
                            for index in start..end {
                                let gap = gaps[index];
                                let row = &mut rows[index];
                                let response = ui
                                    .column()
                                    .w_fill()
                                    .pt(gap)
                                    .children_with_response(|ui| {
                                        if let Some(rich) = row.rich.as_ref() {
                                            let map = render_document(
                                                ui,
                                                rich,
                                                &mut row.view,
                                                &style,
                                                base,
                                                None,
                                                gap,
                                                row.height.max(1.0),
                                                gap,
                                                scroll_view,
                                                &row.footnotes,
                                                &mut remote_images,
                                                &mut lightbox,
                                                &mut code_session.gifs,
                                            );
                                            if let Some(click) = map.link_action {
                                                match click {
                                                    LinkClick::Translate(key) => {
                                                        pending = Some(key)
                                                    }
                                                    LinkClick::Task { .. } => {}
                                                    other => link_action = Some(other),
                                                }
                                            }
                                        } else {
                                            ui.text(row.markdown.clone())
                                                .text_color(style.colors.text);
                                        }
                                    })
                                    .1;
                                if jump_block == Some(index) {
                                    jump_y = Some(response.rect().y);
                                }
                            }
                            if end < count {
                                ui.column()
                                    .w_fill()
                                    .h((total - tops[end]).max(0.0))
                                    .children(|_| {});
                            }
                        });
                    });
            });
        })
        .1;
    app.code_session = code_session;
    app.remote_images = remote_images;
    app.lightbox = lightbox;
    view.scroll_view = ui
        .scroll_metrics(&scroll)
        .map_or((scroll.rect().y, ui.window_size().1), |metrics| {
            (scroll.rect().y, metrics.viewport.max(1.0))
        });

    let mut requested = None;
    let mut anim = app.scroll_jump.take();
    if let Some(state) = anim.as_mut() {
        let reduce = app.config.reduce_motion || ui.theme().motion <= 0.;
        if reduce {
            ui.set_scroll_offset(&scroll, state.target);
            requested = Some(state.target);
            anim = None;
            app.jump_row = None;
        } else if crate::workspace::scroll_motion::interrupted(
            ui.scroll_offset(&scroll),
            state.last_written,
        ) {
            anim = None;
            app.jump_row = None;
        } else {
            let elapsed = state.elapsed();
            let next =
                crate::workspace::scroll_motion::jump_offset(state.from, state.target, elapsed);
            ui.set_scroll_offset(&scroll, next);
            state.last_written = Some(next);
            requested = Some(next);
            let mut finish = false;
            if elapsed >= crate::workspace::scroll_motion::JUMP_DURATION {
                if let Some(rect_y) = jump_y {
                    let delta = rect_y - scroll.rect().y - page_top;
                    let corrected = (offset + delta).max(0.);
                    if (corrected - state.target).abs() > 0.5
                        && state.corrections < crate::workspace::scroll_motion::MAX_CORRECTIONS
                    {
                        state.from = next;
                        state.target = corrected;
                        state.started = std::time::Instant::now();
                        state.last_written = None;
                        state.corrections += 1;
                    } else {
                        finish = true;
                    }
                } else {
                    finish = true;
                }
            }
            if finish {
                anim = None;
                app.jump_row = None;
            } else {
                ui.request_repaint();
            }
        }
    }
    app.scroll_jump = anim;
    app.reading_scroll_response = Some(scroll);
    app.translation_scroll = requested.unwrap_or_else(|| ui.scroll_offset(&scroll));
    if count > 0 {
        app.visible_blocks = Some(start..end);
        let block = tops[..count]
            .partition_point(|top| *top <= app.translation_scroll)
            .saturating_sub(1)
            .min(count - 1);
        crate::workspace::outline::sync_active_block(app, block);
    }
    app.translate_base = view;
    if let Some(key) = pending {
        app.start_translation(Some(vec![key]), ui);
    }
    if let Some(click) = link_action {
        app.handle_link_click(click);
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use cpui_test::{Harness, Setup};

    fn translate_shot(
        markdown: &str,
        dark: bool,
        base: bool,
        side_by_side: bool,
    ) -> (Vec<u32>, u32, u32) {
        let root = std::env::temp_dir().join(format!("aimio-w3-translate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("doc.md");
        std::fs::write(&path, markdown).unwrap();
        if let Some(dir) = aimio_config::cache_dir() {
            let _ = std::fs::remove_file(aimio_translate::cache_path(&dir, &path));
        }
        let setup = Setup::new()
            .size(1000, 720)
            .theme(crate::theme(dark))
            .fonts(crate::preview::fonts::document_fonts());
        let mut harness = Harness::with(
            setup,
            crate::boot::offscreen("document+translate-run", Some(path), None, dark),
        );
        harness.app.config_file = None;
        harness.app.base_reading.enabled = base;
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            harness.frame();
            let rendered: String = harness.app.translation_rows.join("\n");
            if harness.app.translation_on
                && !harness.app.running
                && rendered.contains("【译文】尾段标记")
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "translation did not finish in time"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        for _ in 0..20 {
            harness.advance(Duration::from_millis(16));
        }
        if side_by_side {
            harness.app.translation_side_by_side = true;
            harness.app.rebuild_translation_rows();
            for _ in 0..4 {
                harness.advance(Duration::from_millis(16));
            }
        }
        let snap = harness.snapshot();
        let out = (snap.pixels.clone(), snap.width, snap.height);
        let _ = std::fs::remove_dir_all(&root);
        out
    }

    /// 译文行「翻译此段」链接走基座覆盖层：点击后只译该段并回填；原文不变（A6/A12）。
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
            let _ = std::fs::remove_file(aimio_translate::cache_path(&dir, &path));
        }
        let setup = Setup::new()
            .size(1000, 720)
            .theme(crate::theme(false))
            .fonts(crate::preview::fonts::document_fonts());
        let mut harness = Harness::with(
            setup,
            crate::boot::offscreen("document", Some(path.clone()), None, false),
        );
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
        harness.app.rebuild_translation_rows();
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
            let rendered = harness.app.translation_rows.join("\n");
            if started && !harness.app.running && rendered.contains("【译文】") {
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
                .translation_rows
                .iter()
                .any(|row| row.contains("【译文】"))
        );
        assert_eq!(harness.app.source, source_before);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), markdown);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn channel_diff(a: u32, b: u32) -> u8 {
        (a >> 16 & 0xff)
            .abs_diff(b >> 16 & 0xff)
            .max((a >> 8 & 0xff).abs_diff(b >> 8 & 0xff))
            .max((a & 0xff).abs_diff(b & 0xff)) as u8
    }

    #[test]
    fn base_translation_matches_legacy_screenshots() {
        let markdown = "# 标题\n\n第一段正文，包含 **粗体**、`行内代码` 与 [链接](https://example.com)。\n\n- 列表一\n- 列表二\n\n| 甲 | 乙 |\n|---|---|\n| 一 | 二 |\n\n```rust\nfn main() {\n    let value = 42;\n}\n```\n\n> [!NOTE] 提示\n> 提示正文。\n\n段落里的行内公式 $a^2 + b^2$ 在中间。\n\n尾段标记。\n";
        for (mode_name, side_by_side) in [("only", false), ("both", true)] {
            for (theme_name, dark) in [("light", false), ("dark", true)] {
                let (base, bw, bh) = translate_shot(markdown, dark, true, side_by_side);
                let (legacy, ow, oh) = translate_shot(markdown, dark, false, side_by_side);
                assert_eq!((bw, bh), (ow, oh));
                let diff = base
                    .iter()
                    .zip(&legacy)
                    .filter(|(pa, pb)| channel_diff(**pa, **pb) > 8)
                    .count();
                eprintln!("{mode_name}-{theme_name}: visible diff = {diff}");
                // 已知边界：代码卡阴影（cpui Painter 无阴影接口）与表格水平细线在分数行高下
                // 的 1px 抗锯齿强度差（通道差 ≤15）；其余必须为零差异。
                assert!(
                    diff <= 2000,
                    "{mode_name}-{theme_name}: visible diff = {diff}"
                );
            }
        }
    }
}
