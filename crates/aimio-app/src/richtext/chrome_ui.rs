//! 自绘 chrome 的可访问浮层按钮（W5）：代码卡语言 pill / 复制按钮、callout 头、
//! frontmatter 展开/折叠、行内对象胶囊。画布视觉不变；叠透明非聚焦 canvas 提供
//! Role::Button + aria label + tooltip，点击路由与画布内命中同一动作。

use aimio_i18n::t;
use aimio_richtext::{BlockId, DocPos, InlineObject};
use cpui::accesskit::Role;
use cpui::{FontSystem, Place, Rect, Style, Ui};

use crate::app::App;

use super::command::LangEdit;
use super::display::{DisplayKind, SourceKind};
use super::layout::object_label;
use super::{callout_panel, chrome, inline_panels};

enum Action {
    Language(BlockId),
    CopyCode { block: BlockId, text: String },
    ToggleFrontmatter(BlockId),
    EditCallout(BlockId),
    EditObject(DocPos, InlineObject),
}

struct Spec {
    rect: Rect,
    label: String,
    action: Action,
}

fn collect(app: &App, fonts: &FontSystem) -> Vec<Spec> {
    let state = &app.rich_editor;
    let view_top = state.view_offset;
    let view_bottom = view_top + state.view_h.max(1.0);
    let mut out = Vec::new();
    let start = state
        .ys
        .partition_point(|&top| top < view_top)
        .saturating_sub(1);
    for index in start..state.blocks.len() {
        let Some(&origin_y) = state.ys.get(index) else {
            break;
        };
        if origin_y > view_bottom {
            break;
        }
        let block = &state.blocks[index];
        let Some(cached) = state.cache.get(&block.key) else {
            continue;
        };
        if cached.rev != block.rev {
            continue;
        }
        let layout = &cached.layout;
        match block.kind {
            DisplayKind::Code => {
                let origin_x = state.col_x + layout.card_x;
                if let Some(pill) = layout.chrome_pill {
                    out.push(Spec {
                        rect: Rect::new(
                            origin_x + pill.x,
                            origin_y + pill.y,
                            pill.width,
                            pill.height,
                        ),
                        label: t!("richtext-code-language-action").to_string(),
                        action: Action::Language(block.own_id),
                    });
                }
                if let Some(copy) = layout.chrome_copy {
                    let copied = state.copied_code.is_some_and(|(id, _)| id == block.own_id);
                    let label = if copied {
                        t!("richtext-code-copied")
                    } else {
                        t!("richtext-code-copy-action")
                    };
                    out.push(Spec {
                        rect: Rect::new(
                            origin_x + copy.x,
                            origin_y + copy.y,
                            copy.width,
                            copy.height,
                        ),
                        label: label.to_string(),
                        action: Action::CopyCode {
                            block: block.own_id,
                            text: block.text.clone(),
                        },
                    });
                }
            }
            DisplayKind::CalloutHead => out.push(Spec {
                rect: Rect::new(
                    state.col_x,
                    origin_y,
                    state.col_w.max(1.0),
                    layout.height.max(16.0),
                ),
                label: t!("richtext-callout-edit").to_string(),
                action: Action::EditCallout(block.own_id),
            }),
            DisplayKind::Frontmatter => out.push(Spec {
                rect: Rect::new(
                    state.col_x,
                    origin_y,
                    state.col_w.max(1.0),
                    layout.height.max(16.0),
                ),
                label: t!("richtext-frontmatter-expand").to_string(),
                action: Action::ToggleFrontmatter(block.id),
            }),
            DisplayKind::Source(SourceKind::Frontmatter) => {
                if let Some(fold) = layout.chrome_fold {
                    out.push(Spec {
                        rect: Rect::new(
                            state.col_x + layout.card_x + fold.x,
                            origin_y + fold.y,
                            fold.width,
                            fold.height,
                        ),
                        label: t!("richtext-frontmatter-fold").to_string(),
                        action: Action::ToggleFrontmatter(block.id),
                    });
                }
            }
            kind if block.editable && !kind.is_source() => {
                let table_off = if block.table.is_some() {
                    state
                        .tables
                        .get(&block.own_id)
                        .map_or(0.0, |table| table.offset_x)
                } else {
                    0.0
                };
                for span in &layout.spans {
                    let Some(object) = span
                        .object
                        .as_ref()
                        .filter(|object| chrome::editable_object(object))
                    else {
                        continue;
                    };
                    let Some(rect) = chrome::object_rect_in_layout(
                        state,
                        origin_y,
                        layout,
                        &layout.display_text,
                        fonts,
                        span,
                    ) else {
                        continue;
                    };
                    let prefix = match object {
                        InlineObject::Math(_) => t!("richtext-inline-math-edit"),
                        _ => t!("richtext-image-edit"),
                    };
                    out.push(Spec {
                        rect: Rect::new(rect.x - table_off, rect.y, rect.w, rect.h),
                        label: format!("{prefix} {}", object_label(object)),
                        action: Action::EditObject(
                            DocPos {
                                block: block.id,
                                path: block.path.clone(),
                                offset: span.model.start,
                            },
                            object.clone(),
                        ),
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// 在编辑 canvas 之后、浮层遮罩之前绘制透明可访问按钮。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>, canvas: &cpui::Response) {
    let fonts = ui.font_system().clone();
    let specs = collect(app, &fonts);
    if specs.is_empty() {
        return;
    }
    let rect = canvas.rect();
    let view_offset = app.rich_editor.view_offset;
    let view_h = app.rich_editor.view_h.max(1.0);
    let mut pending = Vec::new();
    for spec in specs {
        if spec.rect.w <= 0.5 || spec.rect.h <= 0.5 {
            continue;
        }
        let x = rect.x + spec.rect.x;
        let y = rect.y + spec.rect.y - view_offset;
        if y + spec.rect.h < rect.y || y > rect.y + view_h {
            continue;
        }
        let label = spec.label;
        let (w, h) = (spec.rect.w, spec.rect.h);
        let mut clicked = false;
        ui.overlay(Place::At(x, y))
            .style(Style::row().w(w).h(h))
            .children(|ui| {
                let aria = label.clone();
                let resp = ui
                    .canvas(w, h)
                    .aria_role(Role::Button)
                    .aria_label(aria)
                    .paint(|_| {});
                if resp.pressed() {
                    ui.focus(canvas);
                }
                if resp.clicked() {
                    clicked = true;
                }
                ui.tooltip(&resp, &label);
            });
        if clicked {
            pending.push(spec.action);
        }
    }
    for action in pending {
        match action {
            Action::Language(block) => {
                let value = app
                    .rich_editor
                    .blocks
                    .iter()
                    .find(|item| item.kind == DisplayKind::Code && item.own_id == block)
                    .and_then(|item| item.code_lang.clone())
                    .unwrap_or_default();
                app.rich_editor.lang_edit = Some(LangEdit {
                    block,
                    value,
                    focus: true,
                });
            }
            Action::CopyCode { block, text } => {
                ui.copy_text(text);
                let now = ui.elapsed().as_millis() as u64;
                app.rich_editor.copied_code = Some((block, now + 1200));
                app.rich_editor.refocus = true;
            }
            Action::ToggleFrontmatter(id) => {
                chrome::toggle_frontmatter(app, id);
                app.rich_editor.refocus = true;
            }
            Action::EditCallout(id) => callout_panel::open_callout(app, id),
            Action::EditObject(pos, object) => {
                if let Some(editor) = app.rich_editor.editor.as_mut() {
                    editor.select_caret(pos.clone());
                }
                inline_panels::open_object_edit(app, pos, &object);
            }
        }
        ui.request_repaint();
    }
}
