//! 阅读页基座覆盖层：图片层 / 无障碍 Label / 链接·任务·胶囊命中 / 选区高亮与选择交互（Phase-12 W2）。

use aimio_i18n::t;
use aimio_richtext::BlockId;
use cpui::accesskit::Role;
use cpui::{CursorIcon, Key, Rect, Sizing, Ui};

use crate::md_base::{self, Item, LaidDoc};
use crate::preview::lightbox::Lightbox;
use crate::preview::md_image::gif::GifPlayer;
use crate::preview::md_image::{ImageContent, Raster};
use crate::preview::md_view::{LinkClick, click_link};

use super::{
    COPY_FEEDBACK, OVERLAY_MARGIN, ReadingBase, Selection, leaf_range_hit, word_range_hit,
};

/// 绘制一个 `Item::Image`（位图 / GIF 帧 / SVG），点击打开 lightbox。
#[allow(clippy::too_many_arguments)]
fn draw_image(
    ui: &mut Ui<'_>,
    content: &ImageContent,
    alt: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    shadow: cpui::Color,
    z: f32,
    source: Option<std::path::PathBuf>,
    lightbox: &mut Lightbox,
    gifs: &mut GifPlayer,
) {
    let cell = ui
        .column()
        .absolute()
        .left(x)
        .top(y)
        .w(w.max(1.0))
        .h(h.max(1.0))
        .rounded(radius)
        .overflow_hidden()
        .shadow(10.0 * z, 2.0 * z, shadow);
    cell.children(|ui| match content {
        ImageContent::Bitmap(raster) => {
            let response = ui
                .image(raster.bitmap())
                .size(w, h)
                .alt(alt.to_owned())
                .response();
            if response.clicked() {
                lightbox.open(content.clone(), alt.to_owned(), source.clone());
            }
            if response.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
        ImageContent::Gif(animation) => {
            let key = std::rc::Rc::as_ptr(animation) as *const () as usize;
            let now = ui.elapsed().as_secs_f64();
            let reduce = ui.theme().motion <= 0.0;
            let (index, wait) = gifs.advance(animation, key, now, reduce);
            let bitmap = animation
                .frames
                .get(index)
                .map_or(&animation.frames[0].bitmap, |frame| &frame.bitmap);
            let response = ui.image(bitmap).size(w, h).alt(alt.to_owned()).response();
            if let Some(wait) = wait {
                ui.request_repaint_after(wait);
            }
            if response.clicked() {
                let open = ImageContent::Bitmap(Raster::from_parts(
                    bitmap.clone(),
                    (animation.width, animation.height),
                ));
                lightbox.open(open, alt.to_owned(), None);
            }
            if response.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
        ImageContent::Svg(doc) => {
            let system = ui.font_system().clone();
            let label = if alt.is_empty() {
                "SVG".to_owned()
            } else {
                alt.to_owned()
            };
            let open = content.clone();
            let open_alt = alt.to_owned();
            let response = ui
                .canvas(w.max(1.0), h.max(1.0))
                .aria_role(Role::Image)
                .aria_label(label)
                .paint(move |p| {
                    let scale = (w / doc.width.max(1.0)).min(h / doc.height.max(1.0));
                    crate::preview::md_image::svg::paint(p, doc, (0.0, 0.0), scale, &system);
                });
            if response.clicked() {
                lightbox.open(open, open_alt, None);
            }
            if response.hovered() {
                ui.set_cursor(CursorIcon::Pointer);
            }
        }
    });
}

/// 叠加层与输入处理：返回本帧触发的链接/任务动作。
#[allow(clippy::too_many_arguments)]
pub(super) fn layers(
    ui: &mut Ui<'_>,
    laid: &LaidDoc,
    fonts: &cpui::FontSystem,
    state: &mut ReadingBase,
    viewport: (f32, f32),
    page_top: f32,
    width: f32,
    total_h: f32,
    canvas_rect: Rect,
    canvas_response: &cpui::Response,
    scroll_view: (f32, f32),
    style: &crate::preview::document_theme::ReadingStyle,
    lightbox: &mut Lightbox,
    gifs: &mut GifPlayer,
) -> Option<LinkClick> {
    let z = style.typo.body.size / 16.0;
    let visible: Vec<usize> = (0..laid.blocks.len())
        .filter(|&index| {
            let top = laid.tops[index];
            top + laid.blocks[index].height >= viewport.0 - OVERLAY_MARGIN
                && top <= viewport.1 + OVERLAY_MARGIN
        })
        .collect();
    let now = ui.elapsed();
    let mut link_action: Option<LinkClick> = None;
    let previous_hover = std::mem::take(&mut state.action_hover);
    // 选区高亮（内容坐标；半透明覆盖）。
    if let Some(selection) = state.selection.clone() {
        let rects =
            md_base::query::text_selection_rects(laid, fonts, selection.anchor, selection.caret);
        let color = ui.theme().selection;
        let highlight: Vec<Rect> = rects
            .into_iter()
            .filter(|r| r.y + r.h >= viewport.0 && r.y <= viewport.1)
            .collect();
        if !highlight.is_empty() {
            ui.column()
                .absolute()
                .left(0.0)
                .top(page_top)
                .w(width)
                .h(total_h)
                .children(|ui| {
                    ui.canvas(width, total_h)
                        .pointer_events_none()
                        .paint(move |p| {
                            for rect in &highlight {
                                p.rect(*rect, color);
                            }
                        });
                });
        }
    }

    // 图片层（按基座给出的矩形叠加位图/GIF/SVG，不重算尺寸）。
    for &index in &visible {
        let block = &laid.blocks[index];
        let top = page_top + laid.tops[index];
        for item in &block.items {
            if let Item::Image {
                content,
                rect,
                radius,
                alt,
                source,
            } = item
            {
                draw_image(
                    ui,
                    content,
                    alt,
                    rect.x,
                    top + rect.y,
                    rect.w,
                    rect.h,
                    *radius,
                    style.colors.image_shadow,
                    z,
                    source.clone(),
                    lightbox,
                    gifs,
                );
            }
        }
    }

    // 横向滚动代理（宽表 / 不折行代码）：手势与滚动条走 cpui scroll，偏移驱动基座重排裁剪。
    let reset_scroll = state.scroll_reset;
    for &index in &visible {
        let block = &laid.blocks[index];
        let top = page_top + laid.tops[index];
        for region in &block.scrolls {
            let (_, response) = ui
                .scroll()
                .flex_row()
                .absolute()
                .left(region.rect.x)
                .top(top + region.rect.y)
                .w(region.rect.w.max(1.0))
                .h(region.rect.h.max(1.0))
                .children_with_response(|ui| {
                    ui.column()
                        .w(region.content_w.max(region.rect.w + 1.0))
                        .h(region.rect.h.max(1.0))
                        .children(|_| {});
                });
            if reset_scroll {
                ui.set_scroll_offset(&response, 0.0);
            }
            let offset = if reset_scroll {
                0.0
            } else {
                ui.scroll_metrics(&response).map_or(0.0, |m| m.offset)
            };
            let next = offset.round() as i32;
            if state.scroll_x.get(&block.id).copied().unwrap_or(0) != next {
                state.scroll_x.insert(block.id, next);
                ui.request_repaint();
            }
        }
    }
    if reset_scroll {
        state.scroll_reset = false;
    }

    // 无障碍 Label（按基座文本叶；透明、不拦指针）。
    for &index in &visible {
        let block = &laid.blocks[index];
        let top = page_top + laid.tops[index];
        for leaf in &block.leaves {
            let rect = leaf.rect;
            if rect.w <= 0.5 || rect.h <= 0.5 {
                continue;
            }
            ui.column()
                .absolute()
                .left(rect.x)
                .top(top + rect.y)
                .w(rect.w.max(1.0))
                .h(rect.h.max(1.0))
                .children(|ui| {
                    ui.canvas(Sizing::FILL, Sizing::FILL)
                        .pointer_events_none()
                        .aria_role(Role::Label)
                        .aria_value(leaf.text.as_str())
                        .paint(|_| {});
                });
        }
    }

    // 链接热点 + 任务勾选 + 块级操作胶囊（透明可访问元素）。
    for &index in &visible {
        let block = &laid.blocks[index];
        let top = page_top + laid.tops[index];
        for item in &block.items {
            match item {
                Item::Link {
                    rect,
                    url,
                    label,
                    underline_y,
                    thickness,
                    color,
                } => {
                    let mut activated = false;
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(top + rect.y)
                        .children(|ui| {
                            let width = rect.w.max(1.0);
                            let hot = ui
                                .canvas(width, rect.h.max(1.0))
                                .keys(&[Key::Enter, Key::Space])
                                .aria_role(Role::Link)
                                .aria_label(label.as_str())
                                .paint(move |p| {
                                    let response = p.response();
                                    if response.hovered() || response.focused() {
                                        p.rect(
                                            Rect::new(0.0, *underline_y, width, *thickness),
                                            *color,
                                        );
                                    }
                                });
                            if hot.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if hot.clicked()
                                || ui.key_pressed_on(&hot, Key::Enter)
                                || ui.key_pressed_on(&hot, Key::Space)
                            {
                                activated = true;
                            }
                        });
                    if activated {
                        click_link(url, &mut link_action);
                    }
                }
                Item::Task {
                    rect,
                    start: Some(start),
                    label,
                    ..
                } => {
                    let text = t!("preview-task-toggle", text = label.as_str()).to_string();
                    let mut toggled = false;
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(top + rect.y)
                        .children(|ui| {
                            let hit = ui
                                .canvas(rect.w.max(1.0), rect.h.max(1.0))
                                .keys(&[Key::Enter, Key::Space])
                                .aria_role(Role::CheckBox)
                                .aria_label(text.as_str())
                                .paint(|_| {});
                            if hit.hovered() {
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if hit.clicked()
                                || ui.key_pressed_on(&hit, Key::Enter)
                                || ui.key_pressed_on(&hit, Key::Space)
                            {
                                toggled = true;
                            }
                        });
                    if toggled && link_action.is_none() {
                        link_action = Some(LinkClick::Task { start: *start });
                    }
                }
                Item::Math { rect, label, .. } => {
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(top + rect.y)
                        .children(|ui| {
                            ui.canvas(rect.w.max(1.0), rect.h.max(1.0))
                                .pointer_events_none()
                                .aria_role(Role::Image)
                                .aria_label(label.as_str())
                                .paint(|_| {});
                        });
                }
                Item::A11yImage { rect, label } => {
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(top + rect.y)
                        .children(|ui| {
                            ui.canvas(rect.w.max(1.0), rect.h.max(1.0))
                                .pointer_events_none()
                                .aria_role(Role::Image)
                                .aria_label(label.as_str())
                                .paint(|_| {});
                        });
                }
                Item::Mermaid {
                    layout,
                    x,
                    y,
                    label,
                } => {
                    let (w, h) = layout.canvas_size();
                    ui.column()
                        .absolute()
                        .left(*x)
                        .top(top + *y)
                        .children(|ui| {
                            ui.canvas(w.max(1.0), h.max(1.0))
                                .pointer_events_none()
                                .aria_role(Role::Image)
                                .aria_label(label.as_str())
                                .paint(|_| {});
                        });
                }
                Item::Label { rect, text } => {
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(top + rect.y)
                        .children(|ui| {
                            ui.canvas(rect.w.max(1.0), rect.h.max(1.0))
                                .pointer_events_none()
                                .aria_role(Role::Label)
                                .aria_value(text.as_str())
                                .paint(|_| {});
                        });
                }
                Item::Action {
                    kind,
                    rect,
                    payload,
                } => {
                    let opened = state.frontmatter_open.contains(&block.id);
                    let unwrapped = state.unwrapped.contains(&block.id);
                    let copied = state.copied.contains_key(&block.id);
                    let label = match kind {
                        md_base::ActionKind::CodeWrap => if unwrapped {
                            t!("preview-code-wrap")
                        } else {
                            t!("preview-code-scroll")
                        }
                        .to_string(),
                        md_base::ActionKind::CodeCopy => if copied {
                            t!("preview-code-copied")
                        } else {
                            t!("preview-code-copy")
                        }
                        .to_string(),
                        md_base::ActionKind::TableCopy => if copied {
                            t!("preview-table-copied")
                        } else {
                            t!("preview-table-copy")
                        }
                        .to_string(),
                        md_base::ActionKind::FrontmatterToggle => if opened {
                            t!("richtext-frontmatter-fold")
                        } else {
                            t!("richtext-frontmatter-expand")
                        }
                        .to_string(),
                    };
                    let mut clicked = false;
                    ui.column()
                        .absolute()
                        .left(rect.x)
                        .top(top + rect.y)
                        .children(|ui| {
                            let button = ui
                                .canvas(rect.w.max(1.0), rect.h.max(1.0))
                                .keys(&[Key::Enter, Key::Space])
                                .aria_role(Role::Button)
                                .aria_label(label.as_str())
                                .paint(|_| {});
                            if button.hovered() {
                                state.action_hover = Some((block.id, *kind));
                                ui.set_cursor(CursorIcon::Pointer);
                            }
                            if button.clicked()
                                || ui.key_pressed_on(&button, Key::Enter)
                                || ui.key_pressed_on(&button, Key::Space)
                            {
                                clicked = true;
                            }
                        });
                    if clicked {
                        use md_base::ActionKind;
                        match kind {
                            ActionKind::CodeWrap => {
                                if !state.unwrapped.remove(&block.id) {
                                    state.unwrapped.insert(block.id);
                                }
                            }
                            ActionKind::CodeCopy | ActionKind::TableCopy => {
                                ui.copy_text(payload.clone());
                                state.copied.insert(block.id, now + COPY_FEEDBACK);
                                ui.request_repaint_after(COPY_FEEDBACK);
                            }
                            ActionKind::FrontmatterToggle => {
                                if !state.frontmatter_open.remove(&block.id) {
                                    state.frontmatter_open.insert(block.id);
                                }
                            }
                        }
                        ui.request_repaint();
                    }
                }
                _ => {}
            }
        }
    }
    if state.action_hover != previous_hover {
        ui.request_repaint();
    }

    // 选择/复制（只读选择；拖选可跨块，双击选词，三击/Ctrl+A 选叶，Ctrl+C 复制）。
    let (pressed, down, released, copy_key, select_all) = {
        let input = ui.input();
        (
            input.pressed,
            input.down,
            input.released,
            input.keys.contains(&Key::Copy),
            input.keys.contains(&Key::SelectAll),
        )
    };
    let pointer = ui.pointer();
    let inside = pointer.is_some_and(|(px, py)| {
        px >= canvas_rect.x
            && px <= canvas_rect.x + canvas_rect.w
            && py >= scroll_view.0
            && py <= scroll_view.0 + scroll_view.1
    });
    let local = pointer.map(|(px, py)| (px - canvas_rect.x, py - canvas_rect.y));
    let hit_at = |local: (f32, f32)| -> Option<(BlockId, usize)> {
        let hit = md_base::query::hit_test(laid, fonts, local)?;
        let id = laid.blocks.get(hit.block)?.id;
        let offset = hit.text_offset.unwrap_or(0);
        Some((id, offset))
    };
    let on_control = local.is_some_and(|(x, y)| {
        let point = (x, y);
        md_base::query::link_at(laid, point).is_some()
            || md_base::query::task_at(laid, point).is_some()
            || laid.blocks.iter().enumerate().any(|(index, block)| {
                let top = laid.tops[index];
                block.items.iter().any(|item| {
                    matches!(item, Item::Action { rect, .. }
                        if Rect::new(rect.x, top + rect.y, rect.w, rect.h).contains(point.0, point.1))
                })
            })
    });

    if pressed
        && inside
        && !on_control
        && let Some(local) = local
        && let Some(at) = hit_at(local)
    {
        state.selection = Some(Selection {
            anchor: at,
            caret: at,
        });
        state.dragging = true;
        ui.clear_focus();
        ui.request_repaint();
    }
    if down
        && state.dragging
        && let Some(local) = local
        && let Some(at) = hit_at(local)
        && let Some(selection) = state.selection.as_mut()
        && selection.caret != at
    {
        selection.caret = at;
        ui.request_repaint();
    }
    if released {
        state.dragging = false;
    }
    if canvas_response.clicked()
        && inside
        && !on_control
        && let Some(local) = local
        && let Some(at) = hit_at(local)
    {
        let count = canvas_response.clicks();
        let range = if count >= 3 {
            leaf_range_hit(laid, at)
        } else if count == 2 {
            word_range_hit(laid, at)
        } else {
            None
        };
        if let Some((id, start, end)) = range {
            state.selection = Some(Selection {
                anchor: (id, start),
                caret: (id, end),
            });
            state.dragging = false;
            ui.request_repaint();
        }
    }
    if select_all
        && inside
        && !on_control
        && let Some(local) = local
        && let Some(at) = hit_at(local)
        && let Some((id, start, end)) = leaf_range_hit(laid, at)
    {
        state.selection = Some(Selection {
            anchor: (id, start),
            caret: (id, end),
        });
        state.dragging = false;
        ui.request_repaint();
    }
    if copy_key && let Some(selection) = state.selection.as_ref() {
        let text = md_base::query::selection_text(laid, selection.anchor, selection.caret);
        if !text.is_empty() {
            ui.copy_text(text);
        }
    }

    link_action
}
