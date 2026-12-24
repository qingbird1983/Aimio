//! 行内对象就地编辑（M1b）：行内公式锚定浮层（TeX 输入 + 实时预览）与行内图片/引用图顶部条；
//! 命中与锚点几何来自基座 `Scene.hits`（`HitPayload::InlineObject`/`ImageLightbox.anchor`），
//! 写入经 `RichEditor::set_inline_image_full`/`set_inline_image_ref`/`set_inline_math`。

use aimio_i18n::t;
use aimio_markdown::document::{BlockId, DocPos, InlineObject, PlacePath, RichDoc};
use aimio_markdown::query;
use aimio_markdown::scene::{HitPayload, Point, Scene};
use cpui::accesskit::Role;
use cpui::{Font, Key, Place, Style, Ui};

use crate::app::App;

use super::command::{after_edit, toast_unsupported, with_editor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageKind {
    Image,
    ImageRef,
}

/// 行内图片 / 引用图编辑状态（顶部条，三字段）。
pub(crate) struct ImageEdit {
    pub(crate) block: BlockId,
    pub(crate) path: PlacePath,
    pub(crate) offset: usize,
    pub(crate) kind: ImageKind,
    /// 图片 URL 或引用图 `identifier`。
    pub(crate) url: String,
    pub(crate) alt: String,
    pub(crate) title: String,
    pub(crate) label: String,
    pub(crate) focus: bool,
}

/// 行内公式 TeX 编辑浮层状态（锚定对象命中区，输入框每帧保持焦点）。
pub(crate) struct MathEdit {
    pub(crate) block: BlockId,
    pub(crate) path: PlacePath,
    pub(crate) offset: usize,
    pub(crate) tex: String,
}

impl MathEdit {
    fn pos(&self) -> DocPos {
        DocPos {
            block: self.block,
            path: self.path.clone(),
            offset: self.offset,
        }
    }
}

impl ImageEdit {
    fn pos(&self) -> DocPos {
        DocPos {
            block: self.block,
            path: self.path.clone(),
            offset: self.offset,
        }
    }
}

/// 锚点处的行内对象（右键菜单判定编辑项）。
pub(crate) fn object_at(app: &App, pos: &DocPos) -> Option<InlineObject> {
    app.rich_editor
        .editor
        .as_ref()
        .and_then(|editor| inline_object_at(&editor.doc, pos))
}

/// 场景命中的行内对象锚点（公式/图片占位/行内图片）。
pub(crate) fn object_pos_at(scene: &Scene, x: f32, y: f32) -> Option<DocPos> {
    let point = Point::new(x, y);
    scene.hits.iter().find_map(|hit| {
        if !hit.rect.contains(point) {
            return None;
        }
        match &hit.payload {
            HitPayload::InlineObject { pos } => Some(pos.clone()),
            HitPayload::ImageLightbox {
                anchor: Some(pos), ..
            } => Some(pos.clone()),
            _ => None,
        }
    })
}

fn inline_object_at(doc: &RichDoc, pos: &DocPos) -> Option<InlineObject> {
    let text = doc.text_at(pos)?;
    text.runs
        .iter()
        .find(|run| run.range.start == pos.offset && run.marks.inline.is_some())
        .and_then(|run| run.marks.inline.clone())
}

/// 当前非空选区是否恰好覆盖一个行内对象 run（Enter 打开对象编辑）。
pub(crate) fn selected_object_pos(app: &App) -> Option<DocPos> {
    let editor = app.rich_editor.editor.as_ref()?;
    let selection = &editor.selection;
    if selection.is_empty() {
        return None;
    }
    let (start, end) = editor.doc.ordered_selection(selection);
    if start.block != end.block || start.path != end.path {
        return None;
    }
    if end.offset != start.offset + aimio_markdown::document::OBJECT_CHAR.len_utf8() {
        return None;
    }
    if !query::caret::editable_pos(&editor.doc, &start) {
        return None;
    }
    let text = editor.doc.text_at(&start)?;
    let run = text
        .runs
        .iter()
        .find(|run| run.range.start == start.offset && run.range.end == end.offset)?;
    run.marks.inline.as_ref()?;
    Some(start)
}

/// 打开行内对象编辑入口：公式 → 锚定浮层；图片/引用图 → 顶部条。
pub(crate) fn open_at(app: &mut App, pos: DocPos) {
    let Some(object) = app
        .rich_editor
        .editor
        .as_ref()
        .and_then(|editor| inline_object_at(&editor.doc, &pos))
    else {
        return;
    };
    match object {
        InlineObject::Math(tex) => {
            app.rich_editor.link_edit = None;
            app.rich_editor.image_edit = None;
            app.rich_editor.math_edit = Some(MathEdit {
                block: pos.block,
                path: pos.path,
                offset: pos.offset,
                tex,
            });
        }
        InlineObject::Image { url, alt, title } => {
            app.rich_editor.link_edit = None;
            app.rich_editor.math_edit = None;
            app.rich_editor.image_edit = Some(ImageEdit {
                block: pos.block,
                path: pos.path,
                offset: pos.offset,
                kind: ImageKind::Image,
                url,
                alt,
                title: title.unwrap_or_default(),
                label: String::new(),
                focus: true,
            });
        }
        InlineObject::ImageRef {
            identifier,
            label,
            alt,
        } => {
            let label = label
                .filter(|value| value != &identifier)
                .unwrap_or_default();
            app.rich_editor.link_edit = None;
            app.rich_editor.math_edit = None;
            app.rich_editor.image_edit = Some(ImageEdit {
                block: pos.block,
                path: pos.path,
                offset: pos.offset,
                kind: ImageKind::ImageRef,
                url: identifier,
                alt,
                title: String::new(),
                label,
                focus: true,
            });
        }
        _ => return,
    }
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
    app.rich_editor.focused = false;
}

/// 行内图片 / 引用图编辑条（每帧在编辑滚动区之前渲染）：三字段 + 应用/取消。
pub(crate) fn render_image_bar(app: &mut App, ui: &mut Ui<'_>) {
    let Some(mut edit) = app.rich_editor.image_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let theme = ui.theme();
    let mut submit = false;
    let mut cancel = escape;
    let label = t!("richtext-image-label");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    let alt_placeholder = t!("richtext-image-alt-placeholder").to_string();
    let (placeholders, arias): (Vec<String>, Vec<String>) = match edit.kind {
        ImageKind::Image => {
            let url = t!("richtext-image-url-placeholder").to_string();
            let title = t!("richtext-image-title-placeholder").to_string();
            (
                vec![url.clone(), alt_placeholder.clone(), title.clone()],
                vec![url, alt_placeholder.clone(), title],
            )
        }
        ImageKind::ImageRef => {
            let ident = t!("richtext-image-ref-placeholder").to_string();
            let label = t!("richtext-image-ref-label-placeholder").to_string();
            let alt = t!("richtext-image-ref-alt-placeholder").to_string();
            (
                vec![ident.clone(), alt.clone(), label.clone()],
                vec![ident, alt, label],
            )
        }
    };
    let take_focus = edit.focus;
    edit.focus = false;
    let mut fields: [&mut String; 3] = match edit.kind {
        ImageKind::Image => [&mut edit.url, &mut edit.alt, &mut edit.title],
        ImageKind::ImageRef => [&mut edit.url, &mut edit.alt, &mut edit.label],
    };
    ui.flow()
        .w_fill()
        .items_center()
        .gap(6)
        .p(6)
        .px(8)
        .bg(theme.surface)
        .children(|ui| {
            ui.text(label).muted();
            for (index, field) in fields.iter_mut().enumerate() {
                let mut input = crate::ui::input::TextField::new(field)
                    .placeholder(placeholders[index].as_str())
                    .aria_label(arias[index].as_str())
                    .w(if index == 0 { 200 } else { 150 });
                if take_focus && index == 0 {
                    input = input.autofocus();
                }
                if ui.add(input).submitted() {
                    submit = true;
                }
            }
            if ui.button(apply_label).small().clicked() {
                submit = true;
            }
            if ui.button(cancel_label).ghost().small().clicked() {
                cancel = true;
            }
        });
    if cancel {
        app.rich_editor.refocus = true;
        return;
    }
    if submit {
        let pos = edit.pos();
        let kind = edit.kind;
        let ok = with_editor(app, |editor| match kind {
            ImageKind::Image => editor
                .set_inline_image_full(&pos, &edit.url, &edit.alt, Some(edit.title.as_str()))
                .is_ok(),
            ImageKind::ImageRef => editor
                .set_inline_image_ref(
                    &pos,
                    &edit.url,
                    Some(edit.label.as_str()),
                    edit.alt.as_str(),
                )
                .is_ok(),
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
        toast_unsupported(app);
        edit.focus = true;
    }
    app.rich_editor.image_edit = Some(edit);
}

fn object_hit_rect(scene: &Scene, pos: &DocPos) -> Option<aimio_markdown::scene::Rect> {
    scene.hits.iter().find_map(|hit| match &hit.payload {
        HitPayload::InlineObject { pos: hit_pos } if hit_pos == pos => Some(hit.rect),
        HitPayload::ImageLightbox {
            anchor: Some(hit_pos),
            ..
        } if hit_pos == pos => Some(hit.rect),
        _ => None,
    })
}

/// 行内公式浮层（canvas 之后调用，窗口坐标 overlay）：锚定对象命中区下方/上方翻转，实时预览。
pub(crate) fn render_math_panel(
    app: &mut App,
    ui: &mut Ui<'_>,
    scene: &Scene,
    canvas: &cpui::Response,
) {
    let Some(mut edit) = app.rich_editor.math_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let fonts = ui.font_system().clone();
    let theme = ui.theme();
    let dark = theme.is_dark();
    let style = app.reading_style(dark);
    let color = style.colors.text;
    let math_size = style.typo.body.size;
    let math = app
        .rich_editor
        .cache
        .layout_math(edit.tex.trim(), false, math_size, color, &fonts);
    let pad = 8.0f32;
    let preview_h = match &math {
        Some(math) => (math.asc + math.desc + pad * 2.0).max(36.0),
        None => 36.0,
    };
    let anchor = object_hit_rect(scene, &edit.pos());
    let rect = canvas.rect();
    let (win_w, win_h) = ui.window_size();
    let width = 320.0f32.min((win_w - 8.0).max(160.0));
    let inner_w = (width - 16.0).max(80.0);
    let input_h = 30.0;
    let button_h = 26.0;
    let gap = 6.0;
    let card_h = 8.0 + input_h + gap + preview_h + gap + button_h + 8.0;
    let (ax, ay, aw, ah) = match anchor {
        Some(hit) => (rect.x + hit.x, rect.y + hit.y, hit.width, hit.height),
        None => (
            rect.x + app.rich_editor.col_x,
            rect.y + rect.h * 0.35,
            1.0,
            0.0,
        ),
    };
    let x = (ax + aw * 0.5 - width * 0.5).clamp(4.0, (win_w - width - 4.0).max(4.0));
    let below = ay + ah + 6.0;
    let y = if below + card_h <= win_h - 4.0 {
        below
    } else {
        (ay - 6.0 - card_h).max(4.0)
    };
    let label = t!("richtext-inline-math-label");
    let placeholder = t!("richtext-inline-math-placeholder");
    let apply_label = t!("richtext-link-apply");
    let cancel_label = t!("workspace-cancel");
    let error_label = t!("richtext-inline-math-error");
    let mut submit = false;
    let mut cancel = escape;
    // 全屏透明遮罩接住外部点击（按取消处理，不误提交）。
    let mut outside = false;
    ui.overlay(Place::Fill)
        .style(Style::column().w(win_w).h(win_h))
        .children(|ui| {
            let mask = ui
                .canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
                .paint(|_| {});
            if mask.pressed() || mask.secondary_clicked() {
                outside = true;
            }
        });
    if outside {
        app.rich_editor.refocus = true;
        return;
    }
    let surface = theme.surface;
    let border = theme.border;
    let radius = theme.radius_lg;
    let shadow = theme.shadow;
    let muted = theme.muted_foreground;
    let font = Font::ui(theme.font_size);
    ui.overlay(Place::At(x, y))
        .style(
            Style::column()
                .w(width)
                .p(8)
                .gap(gap)
                .bg(surface)
                .border(1, border)
                .rounded(radius)
                .shadow(16, 4, shadow),
        )
        .children(|ui| {
            let input = crate::ui::input::TextField::new(&mut edit.tex)
                .placeholder(placeholder)
                .aria_label(label)
                .w(inner_w)
                .autofocus();
            if ui.add(input).submitted() {
                submit = true;
            }
            let math_for_paint = math.clone();
            let fonts_for_paint = fonts.clone();
            ui.canvas(inner_w, preview_h)
                .aria_role(Role::Image)
                .aria_label(t!("richtext-inline-math-preview"))
                .paint(move |p| {
                    let Some(math) = math_for_paint.as_ref() else {
                        p.text(font, (4.0, 8.0), error_label, muted);
                        return;
                    };
                    let ox = ((inner_w - math.w) * 0.5).max(0.0);
                    let baseline =
                        pad + (preview_h - pad * 2.0 - math.asc - math.desc) * 0.5 + math.asc;
                    crate::md_base::paint_math_box(p, math, ox, baseline, &fonts_for_paint);
                });
            ui.row().gap(6).children(|ui| {
                if ui.button(apply_label).small().clicked() {
                    submit = true;
                }
                if ui.button(cancel_label).ghost().small().clicked() {
                    cancel = true;
                }
            });
        });
    if cancel {
        app.rich_editor.refocus = true;
        return;
    }
    if submit {
        let pos = edit.pos();
        let ok = with_editor(app, |editor| {
            editor.set_inline_math(&pos, &edit.tex).is_ok()
        });
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
        toast_unsupported(app);
    }
    app.rich_editor.math_edit = Some(edit);
}
