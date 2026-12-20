//! 译文视图:块级行数据 + 逐行 Markdown 渲染(原版 translate_view.rs 同一模型)。
//!
//! 每行是 `render_blocks` 生成的 Markdown(对照 = 原文 + 引用译文;仅译文 = 译文),
//! 由阅读滚动容器 + `RowWindow` 窗口化;流式回填用 `render_blocks_for_key` 只改当前块
//! (见 `translate.rs`)。行间距规则与原文预览共用 `md_view::row_spacing`。

use std::path::Path;
use std::sync::{Arc, Mutex};

use cpui::Ui;

use crate::app::App;
use crate::preview::document_theme::{ReadingStyle, Typography};
use crate::preview::md_view::{self, LinkClick};
use crate::workspace::reading_geometry::ReadingGeometry;

/// 在飞段的部分译文:后台线程只追加;UI 150ms 节拍读取上屏。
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

/// 未测行的高度估计：按字符数估行；表格按行数给更大的下限，减少首次跳转误差。
/// 口径与原文预览一致，消费同一 [`Typography`]（随字号/行距缩放）。
pub(crate) fn estimate_row(markdown: &str, typo: &Typography) -> f32 {
    let z = typo.body.size / 16.;
    let table_lines = markdown
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
        .count();
    if table_lines >= 2 {
        return (table_lines as f32 * typo.table.row_height() + 24. * z).clamp(120. * z, 640. * z);
    }
    let chars = markdown.chars().count() as f32;
    let per_line = (60. / z).max(8.);
    ((chars / per_line).ceil().max(1.) * typo.body.line_height + 24. * z).clamp(48. * z, 640. * z)
}

/// 对照 / 仅译文视图：阅读滚动容器 + 行窗口化，一行一个顶层块。
///
/// 借用面：滚动闭包期间只读 `translation_rows`；「翻译此段」点击收集到 `pending`，
/// 渲染后统一执行（需要 `&mut App`）。
pub(crate) fn render(
    app: &mut App,
    ui: &mut Ui<'_>,
    base: &Path,
    colors: &ReadingStyle,
    geo: ReadingGeometry,
) {
    if app.base_reading.enabled {
        super::translate_base::render(app, ui, base, colors, geo);
        return;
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
    let count = app.translation_rows.len();
    let mut window = std::mem::take(&mut app.translation_window);
    let offset = app.translation_scroll;
    let rows = &app.translation_rows;
    let typo = colors.typo;
    let plan = window.plan(count, offset, ui.window_size().1, |index| {
        rows.get(index)
            .map_or(48. * typo.body.size / 16., |markdown| {
                estimate_row(markdown, &typo)
            })
    });
    let stable = window.same_range(plan.start, plan.end);
    let mut measured: Vec<(usize, f32)> = Vec::new();
    let mut target_y = None;
    if app.scroll_jump.is_none()
        && let Some(block) = jump_block
        && let Some(target) = plan.tops.get(block).copied()
    {
        app.scroll_jump = Some(crate::workspace::scroll_motion::ScrollJump::new(
            block,
            offset,
            target.max(0.),
        ));
    }

    let mut code_session = std::mem::take(&mut app.code_session);
    let mut math_cache = std::mem::take(&mut app.math_cache);
    let mut mermaid_cache = std::mem::take(&mut app.mermaid_cache);
    let mut remote_images = std::mem::take(&mut app.remote_images);
    let mut lightbox = std::mem::take(&mut app.lightbox);
    let mut image_cache = std::mem::take(&mut app.image_cache);
    remote_images.configure(
        crate::settings::settings_proxy::effective_proxy(app),
        aimio_config::cache_dir(),
    );
    let mut code = crate::preview::code::CodeCtx::new(
        &mut code_session,
        &mut math_cache,
        &mut mermaid_cache,
        &mut remote_images,
        &mut lightbox,
        &mut image_cache,
    );
    let docs = &mut app.row_docs;

    let scroll = ui
        .scroll()
        .w_fill()
        .h_fill()
        .children_with_response(|ui| {
            ui.column().w_fill().items_center().children(|ui| {
                ui.column()
                    .w(geo.column)
                    .pt(typo.page.top)
                    .pb(typo.page.bottom)
                    .children(|ui| {
                        ui.column().w_fill().children(|ui| {
                            if plan.start > 0 {
                                ui.column()
                                    .w_fill()
                                    .h(plan.tops[plan.start])
                                    .children(|_| {});
                            }
                            let mut previous_after: f32 = 0.;
                            for index in plan.start..plan.end {
                                let Some(markdown) = rows.get(index) else {
                                    continue;
                                };
                                let parsed = docs.get_mut(index).and_then(|slot| {
                                    if slot.is_none() {
                                        *slot = aimio_md::Document::parse(markdown).ok();
                                    }
                                    slot.as_ref()
                                });
                                let spacing = parsed
                                    .map(|doc| crate::preview::md_extra::row_spacing(doc, &typo))
                                    .unwrap_or_default();
                                let gap = if index == 0 {
                                    0.
                                } else if index == plan.start {
                                    spacing.before
                                } else {
                                    previous_after.max(spacing.before)
                                };
                                let response = ui
                                    .column()
                                    .w_fill()
                                    .pt(gap)
                                    .children_with_response(|ui| match parsed {
                                        Some(doc) => {
                                            let (click, _) = md_view::render_markdown(
                                                ui,
                                                base,
                                                doc,
                                                colors,
                                                &mut code,
                                                index == 0,
                                            );
                                            match click {
                                                Some(LinkClick::Translate(key)) => {
                                                    pending = Some(key);
                                                }
                                                // 任务勾选只对原文生效；译文行的局部范围不写回原文。
                                                Some(LinkClick::Task { .. }) | None => {}
                                                Some(other) => link_action = Some(other),
                                            }
                                        }
                                        // 解析失败(库 panic 已被兜底)按原文显示，下一帧再试。
                                        None => {
                                            ui.text(markdown.clone()).text_color(colors.text);
                                        }
                                    })
                                    .1;
                                if stable {
                                    measured.push((index, response.rect().h));
                                    if jump_block == Some(index) {
                                        target_y = Some(response.rect().y);
                                    }
                                }
                                previous_after = spacing.after;
                            }
                            if plan.end < count {
                                ui.column()
                                    .w_fill()
                                    .h((plan.total - plan.tops[plan.end]).max(0.))
                                    .children(|_| {});
                            }
                        });
                    });
            });
        })
        .1;

    window.set_range(plan.start, plan.end);
    for (index, height) in measured {
        window.measure(index, height);
    }
    app.translation_window = window;
    app.code_session = code_session;
    app.math_cache = math_cache;
    app.image_cache = image_cache;
    app.mermaid_cache = mermaid_cache;
    app.remote_images = remote_images;
    app.lightbox = lightbox;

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
                if let Some(rect_y) = target_y {
                    let delta = rect_y - scroll.rect().y - typo.page.top;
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
    // 可见行 → 顶层块窗口(行与块一一对应):滚动到哪,窗口化翻译就续到哪。
    if count > 0 {
        app.visible_blocks = Some(plan.start..plan.end);
        let block = plan
            .tops
            .partition_point(|top| *top <= app.translation_scroll)
            .saturating_sub(1)
            .min(count - 1);
        crate::workspace::outline::sync_active_block(app, block);
    }
    if let Some(key) = pending {
        app.start_translation(Some(vec![key]), ui);
    }
    if let Some(click) = link_action {
        app.handle_link_click(click);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_estimate_grows_with_text_and_tables() {
        let typo = Typography::from_reading(16, 1.625);
        assert!(estimate_row("短句", &typo) >= 48.);
        let long = "字".repeat(180);
        assert!(estimate_row(&long, &typo) > estimate_row("短句", &typo));
        let table = "| a | b |\n|---|---|\n| 1 | 2 |";
        assert!(estimate_row(table, &typo) >= 120.);
        // 字号放大后估高跟随同一排版规格（z = 1.5）。
        let large = Typography::from_reading(24, 1.625);
        assert!(estimate_row(&long, &large) > estimate_row(&long, &typo));
        assert!(estimate_row(table, &large) > estimate_row(table, &typo));
    }
}
