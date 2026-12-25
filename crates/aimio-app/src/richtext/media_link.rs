//! 链接图片 / 徽标就地浮层（Phase-22）：标题「编辑链接」+ 链接名称 / 链接地址输入框 +
//! 底部右对齐「打开链接 / 移除链接 / 应用链接」三按钮；默认光标落在链接地址输入框。

use aimio_i18n::t;
use aimio_markdown::document::{BlockId, DocPos, PlacePath};
use aimio_markdown::scene::{HitPayload, Scene};
use cpui::{Key, Place, Rect, Style, Ui};

use crate::app::App;

use super::command::{after_edit, toast_unsupported};

pub(crate) struct ImageLinkEdit {
    pub(crate) block: BlockId,
    pub(crate) path: PlacePath,
    pub(crate) offset: usize,
    /// HTML 容器内的零基图序（Markdown 图恒 0）。
    pub(crate) index: u32,
    pub(crate) name: String,
    pub(crate) url: String,
    /// 点击的 Link 按钮窗口坐标 rect（锚定与翻转）。
    pub(crate) anchor: Rect,
    pub(crate) focus: bool,
    pub(crate) error: Option<String>,
}

impl ImageLinkEdit {
    fn pos(&self) -> DocPos {
        DocPos {
            block: self.block,
            path: self.path.clone(),
            offset: self.offset,
        }
    }
}

fn openable_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

fn close_other_panels(app: &mut App) {
    app.rich_editor.link_edit = None;
    app.rich_editor.image_edit = None;
    app.rich_editor.math_edit = None;
    app.rich_editor.lang_edit = None;
    app.rich_editor.callout_edit = None;
    app.rich_editor.focused = false;
}

/// 打开链接图片 / 徽标浮层（点击某个徽标的 Link 按钮）。
pub(crate) fn open(
    app: &mut App,
    pos: DocPos,
    index: u32,
    name: String,
    url: String,
    anchor: Rect,
) {
    close_other_panels(app);
    app.rich_editor.image_link_edit = Some(ImageLinkEdit {
        block: pos.block,
        path: pos.path,
        offset: pos.offset,
        index,
        name,
        url,
        anchor,
        focus: true,
        error: None,
    });
    app.rich_editor.clear_pending();
}

fn hit_link_button(
    scene: &Scene,
    canvas: &cpui::Response,
    pointer: (f32, f32),
) -> Option<(DocPos, u32, String, String, Rect)> {
    let origin = canvas.rect();
    let point = aimio_markdown::scene::Point::new(pointer.0 - origin.x, pointer.1 - origin.y);
    scene.hits.iter().find_map(|hit| {
        if !hit.rect.contains(point) {
            return None;
        }
        match &hit.payload {
            HitPayload::ImageLinkEdit {
                pos,
                index,
                name,
                url,
            } => Some((
                pos.clone(),
                *index,
                name.clone(),
                url.clone(),
                Rect::new(
                    origin.x + hit.rect.x,
                    origin.y + hit.rect.y,
                    hit.rect.width,
                    hit.rect.height,
                ),
            )),
            _ => None,
        }
    })
}

/// 渲染锚定浮层（canvas 之后、画布输入之前）。
pub(crate) fn render_panel(app: &mut App, ui: &mut Ui<'_>, scene: &Scene, canvas: &cpui::Response) {
    let Some(mut edit) = app.rich_editor.image_link_edit.take() else {
        return;
    };
    let escape = ui.take_key(Key::Escape);
    let (win_w, win_h) = ui.window_size();
    let width = 360.0f32.min((win_w - 16.0).max(240.0));
    let inner_w = (width - 24.0).max(120.0);
    let estimate_h = 214.0f32;
    let x = (edit.anchor.x + edit.anchor.w - width).clamp(8.0, (win_w - width - 8.0).max(8.0));
    let below = edit.anchor.y + edit.anchor.h + 6.0;
    let y = if below + estimate_h <= win_h - 8.0 {
        below
    } else {
        (edit.anchor.y - 6.0 - estimate_h).max(8.0)
    };
    let title = t!("richtext-media-link-edit").to_string();
    let name_label = t!("richtext-media-link-name-label").to_string();
    let url_label = t!("richtext-link-url-label").to_string();
    let url_placeholder = t!("richtext-link-placeholder").to_string();
    let open_label = t!("richtext-media-link-open").to_string();
    let remove_label = t!("richtext-link-remove-action").to_string();
    let apply_label = t!("richtext-media-link-apply").to_string();
    let required = t!("richtext-media-link-required").to_string();
    let theme = ui.theme();
    let (surface, border, radius, shadow, muted, danger, font_size) = (
        theme.surface,
        theme.border,
        theme.radius_lg,
        theme.shadow,
        theme.muted_foreground,
        theme.danger,
        theme.font_size,
    );
    let mut cancel = escape;
    let mut submit = false;
    let mut remove = false;
    let mut open_link = false;
    let mut switch: Option<(DocPos, u32, String, String, Rect)> = None;
    // 全窗透明遮罩：点外部取消；若命中另一个徽标的 Link 按钮则切换目标。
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
        if let Some(pointer) = ui.pointer()
            && let Some(hit) = hit_link_button(scene, canvas, pointer)
        {
            switch = Some(hit);
        } else {
            cancel = true;
        }
    }
    if let Some((pos, index, name, url, anchor)) = switch {
        open(app, pos, index, name, url, anchor);
        return;
    }
    if cancel {
        app.rich_editor.refocus = true;
        return;
    }
    let take_focus = edit.focus;
    edit.focus = false;
    let can_open = openable_url(&edit.url);
    ui.overlay(Place::At(x, y))
        .style(
            Style::column()
                .w(width)
                .p(12)
                .gap(10)
                .bg(surface)
                .border(1, border)
                .rounded(radius)
                .shadow(16, 4, shadow),
        )
        .children(|ui| {
            ui.text(title.as_str()).text_size(font_size);
            ui.column().w(inner_w).gap(4).children(|ui| {
                ui.text(name_label.as_str())
                    .text_size(font_size - 2.0)
                    .text_color(muted);
                let input = crate::ui::input::TextField::new(&mut edit.name)
                    .aria_label(name_label.as_str())
                    .w(inner_w);
                if ui.add(input).submitted() {
                    submit = true;
                }
            });
            ui.column().w(inner_w).gap(4).children(|ui| {
                ui.text(url_label.as_str())
                    .text_size(font_size - 2.0)
                    .text_color(muted);
                let mut input = crate::ui::input::TextField::new(&mut edit.url)
                    .placeholder(url_placeholder.as_str())
                    .aria_label(url_label.as_str())
                    .w(inner_w);
                if take_focus {
                    input = input.autofocus();
                }
                if ui.add(input).submitted() {
                    submit = true;
                }
            });
            if let Some(error) = edit.error.as_deref() {
                ui.text(error).text_size(font_size - 2.0).text_color(danger);
            }
            ui.row().w(inner_w).justify_end().gap(8).children(|ui| {
                if ui
                    .button(open_label.as_str())
                    .small()
                    .disabled(!can_open)
                    .clicked()
                {
                    open_link = true;
                }
                if ui.button(remove_label.as_str()).small().clicked() {
                    remove = true;
                }
                if ui.button(apply_label.as_str()).primary().small().clicked() {
                    submit = true;
                }
            });
        });
    if open_link && can_open {
        crate::workspace::reading_base::open_in_browser(edit.url.trim());
    }
    let pos = edit.pos();
    if remove {
        let ok = app
            .rich_editor
            .editor
            .as_mut()
            .is_some_and(|editor| editor.remove_image_link_at(&pos, edit.index).is_ok());
        if ok {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
        toast_unsupported(app);
        edit.error = Some(required);
    } else if submit {
        let name = edit.name.trim().to_owned();
        let url = edit.url.trim().to_owned();
        if name.is_empty() || url.is_empty() {
            edit.error = Some(required);
            edit.focus = false;
        } else {
            let ok = app.rich_editor.editor.as_mut().is_some_and(|editor| {
                editor
                    .set_image_link_at(&pos, edit.index, &name, &url)
                    .is_ok()
            });
            if ok {
                after_edit(app, true);
                app.rich_editor.refocus = true;
                return;
            }
            toast_unsupported(app);
            edit.error = Some(required);
        }
    }
    if edit.error.is_some() && take_focus {
        edit.focus = true;
    }
    app.rich_editor.image_link_edit = Some(edit);
}
