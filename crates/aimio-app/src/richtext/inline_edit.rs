//! 行内对象就地编辑：行内公式锚定浮层（TeX 输入 + 实时预览）。
//! 图片 / 引用图不再从点击弹出顶部裸条（链接编辑走 Phase-22 锚定「编辑链接」浮层）；
//! 命中与锚点几何来自基座 `Scene.hits`（`HitPayload::InlineObject`/`ImageLightbox.anchor`）。

use aimio_i18n::t;
use aimio_markdown::document::{BlockId, DocPos, InlineObject, PlacePath, RichDoc};
use aimio_markdown::query;
use aimio_markdown::scene::{HitPayload, Point, Scene};
use cpui::accesskit::Role;
use cpui::{Font, Key, Place, Style, Ui};

use crate::app::App;

use super::command::{after_edit, toast_unsupported, with_editor};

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

/// 对象选区按 Enter：仅行内公式打开浮层（图片 / 引用图返回 false 走正常回车）。
pub(crate) fn open_selected(app: &mut App) -> bool {
    selected_object_pos(app).is_some_and(|pos| open_at(app, pos))
}

/// 打开行内对象编辑入口：仅行内公式弹锚定浮层；图片 / 引用图不弹顶部条（返回 false 让点击落光标）。
pub(crate) fn open_at(app: &mut App, pos: DocPos) -> bool {
    let Some(InlineObject::Math(tex)) = app
        .rich_editor
        .editor
        .as_ref()
        .and_then(|editor| inline_object_at(&editor.doc, &pos))
    else {
        return false;
    };
    app.rich_editor.link_edit = None;
    app.rich_editor.math_edit = Some(MathEdit {
        block: pos.block,
        path: pos.path,
        offset: pos.offset,
        tex,
    });
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
    app.rich_editor.focused = false;
    true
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
        .base_reading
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
