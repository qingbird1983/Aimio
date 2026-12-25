//! 统一链接浮层（Phase-22）：编辑页点击文字链接 / 图片 / 徽标都弹同一标准面板——
//! 标题「编辑链接」+ 链接名称 / 链接地址输入框 + 底部右对齐「打开链接 / 移除链接 / 应用链接」；
//! 本地相对链接与网络链接一视同仁，默认光标落在链接地址输入框。

use aimio_i18n::t;
use aimio_markdown::document::{BlockId, DocPos, LinkContextMode};
use aimio_markdown::scene::{HitPayload, Scene};
use cpui::{Key, Place, Rect, Style, Ui};

use crate::app::App;
use crate::workspace::reading_base::{LinkClick, open_in_browser};

use super::command::{after_edit, toast_unsupported};

/// 浮层写回目标：图片/徽标外层链接、Markdown 文本链接、HTML 块文本链接。
pub(crate) enum LinkPanelTarget {
    Image { pos: DocPos, index: u32 },
    Text { pos: DocPos, title: Option<String> },
    InlineHtml { pos: DocPos },
    HtmlText { block: BlockId, ordinal: u32 },
}

pub(crate) struct ImageLinkEdit {
    pub(crate) target: LinkPanelTarget,
    pub(crate) name: String,
    pub(crate) url: String,
    /// 点击的 Link 按钮或链接文字窗口坐标 rect（锚定与翻转）。
    pub(crate) anchor: Rect,
    pub(crate) focus: bool,
    pub(crate) error: Option<String>,
}

fn browser_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

/// 无协议的本地面包屑/相对链接与文内锚点（拒绝 `javascript:` / `file:` 等任意协议）。
fn local_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || browser_url(trimmed) {
        return false;
    }
    let Some(colon) = trimmed.find(':') else {
        return true;
    };
    trimmed
        .find(['/', '?', '#'])
        .is_some_and(|delimiter| delimiter < colon)
}

fn close_other_panels(app: &mut App) {
    app.rich_editor.link_edit = None;
    app.rich_editor.math_edit = None;
    app.rich_editor.lang_edit = None;
    app.rich_editor.callout_edit = None;
    app.rich_editor.focused = false;
}

fn clear_pending(app: &mut App) {
    if let Some(editor) = app.rich_editor.editor.as_mut() {
        editor.clear_pending();
    }
}

/// 打开链接图片 / 徽标浮层（点击徽标本体或悬停胶囊的 Link 按钮）。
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
        target: LinkPanelTarget::Image { pos, index },
        name,
        url,
        anchor,
        focus: true,
        error: None,
    });
    clear_pending(app);
}

/// 打开 Markdown/GFM 文本链接浮层（点击链接文字）。
pub(crate) fn open_text(app: &mut App, pos: DocPos, anchor: Rect) {
    let context = app.rich_editor.editor.as_ref().map(|editor| {
        let selection = aimio_markdown::document::DocSelection::caret(pos.clone());
        aimio_markdown::document::link_context(&editor.doc, &selection)
    });
    match context {
        Some(Ok(context)) if context.mode == LinkContextMode::EditExisting => {
            close_other_panels(app);
            app.rich_editor.image_link_edit = Some(ImageLinkEdit {
                target: LinkPanelTarget::Text {
                    pos,
                    title: (!context.title.is_empty()).then_some(context.title),
                },
                name: context.text,
                url: context.url,
                anchor,
                focus: true,
                error: None,
            });
            clear_pending(app);
        }
        _ => toast_unsupported(app),
    }
}

/// 打开行内 RawHtml `<a href>` 包裹 Markdown 文本的链接浮层（点击链接文字）。
pub(crate) fn open_inline_html(app: &mut App, pos: DocPos, anchor: Rect) {
    let context = app
        .rich_editor
        .editor
        .as_ref()
        .map(|editor| aimio_markdown::document::inline_html_link_context(&editor.doc, &pos));
    match context {
        Some(Ok(context)) => {
            close_other_panels(app);
            app.rich_editor.image_link_edit = Some(ImageLinkEdit {
                target: LinkPanelTarget::InlineHtml { pos },
                name: context.text,
                url: context.url,
                anchor,
                focus: true,
                error: None,
            });
            clear_pending(app);
        }
        _ => toast_unsupported(app),
    }
}

/// 打开 HTML 块 raw 文本链接浮层（点击 `<a href>` 链接文字）。
pub(crate) fn open_html_text(app: &mut App, block: BlockId, ordinal: u32, anchor: Rect) {
    let context = app.rich_editor.editor.as_ref().map(|editor| {
        aimio_markdown::document::html_text_link_context(&editor.doc, block, ordinal)
    });
    match context {
        Some(Ok(context)) => {
            close_other_panels(app);
            app.rich_editor.image_link_edit = Some(ImageLinkEdit {
                target: LinkPanelTarget::HtmlText { block, ordinal },
                name: context.text,
                url: context.url,
                anchor,
                focus: true,
                error: None,
            });
            clear_pending(app);
        }
        _ => toast_unsupported(app),
    }
}

fn apply_edit(app: &mut App, edit: &ImageLinkEdit, name: &str, url: &str) -> bool {
    let Some(editor) = app.rich_editor.editor.as_mut() else {
        return false;
    };
    match &edit.target {
        LinkPanelTarget::Image { pos, index } => {
            editor.set_image_link_at(pos, *index, name, url).is_ok()
        }
        LinkPanelTarget::Text { pos, title } => {
            editor.select_caret(pos.clone());
            editor
                .apply_link(Some(name), Some(url), title.as_deref())
                .is_ok()
        }
        LinkPanelTarget::InlineHtml { pos } => editor.set_inline_html_link(pos, name, url).is_ok(),
        LinkPanelTarget::HtmlText { block, ordinal } => editor
            .set_html_text_link(*block, *ordinal, name, url)
            .is_ok(),
    }
}

fn remove_edit(app: &mut App, edit: &ImageLinkEdit) -> bool {
    let Some(editor) = app.rich_editor.editor.as_mut() else {
        return false;
    };
    match &edit.target {
        LinkPanelTarget::Image { pos, index } => editor.remove_image_link_at(pos, *index).is_ok(),
        LinkPanelTarget::Text { pos, .. } => {
            editor.select_caret(pos.clone());
            editor.apply_link(None, None, None).is_ok()
        }
        LinkPanelTarget::InlineHtml { pos } => editor.remove_inline_html_link(pos).is_ok(),
        LinkPanelTarget::HtmlText { block, ordinal } => {
            editor.remove_html_text_link(*block, *ordinal).is_ok()
        }
    }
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
    let can_open = browser_url(&edit.url) || local_url(&edit.url);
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
        let url = edit.url.trim().to_owned();
        if browser_url(&url) {
            open_in_browser(&url);
        } else if local_url(&url) {
            app.rich_editor.image_link_edit = None;
            app.rich_editor.refocus = true;
            app.handle_link_click(LinkClick::Link(url));
            return;
        }
    }
    let name = edit.name.trim().to_owned();
    let url = edit.url.trim().to_owned();
    if remove {
        if remove_edit(app, &edit) {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        }
        toast_unsupported(app);
        edit.error = Some(required);
    } else if submit {
        if name.is_empty() || url.is_empty() {
            edit.error = Some(required);
            edit.focus = false;
        } else if apply_edit(app, &edit, &name, &url) {
            after_edit(app, true);
            app.rich_editor.refocus = true;
            return;
        } else {
            toast_unsupported(app);
            edit.error = Some(required);
        }
    }
    if edit.error.is_some() && take_focus {
        edit.focus = true;
    }
    app.rich_editor.image_link_edit = Some(edit);
}
