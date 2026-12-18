//! 主页（简单版）：欢迎区 + 最近打开列表。
//!
//! 最近列表复用 `config.recent`（最新在前，过滤已不存在的路径，最多 8 条）；
//! 点击条目切回资料库文档内容层并走现有打开链路。

use aimio_i18n::t;
use cpui::{Font, IconName, Rect, Sizing, Ui};
use std::path::PathBuf;

use crate::app::App;
use crate::ui::tokens::{RADIUS_ITEM, row_fills};
use crate::workspace::sidebar::paint::truncate_text;

const MAX_RECENT: usize = 8;
const CONTENT_WIDTH: f32 = 720.;
const PAD_X: f32 = 24.;
const ROW_HEIGHT: f32 = 30.;

/// 主页快照与实时渲染共用的最近打开条目（窄克隆，不持有 App）。
#[derive(Clone)]
pub(crate) struct RecentItem {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) folder: String,
}

pub(crate) fn recent_items(app: &App) -> Vec<RecentItem> {
    app.config
        .recent
        .iter()
        .filter_map(|item| {
            let path = PathBuf::from(&item.path);
            if !path.is_file() {
                return None;
            }
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_owned)
                .unwrap_or_else(|| path.display().to_string());
            let folder = path
                .parent()
                .map(|dir| dir.display().to_string())
                .unwrap_or_default();
            Some(RecentItem { path, name, folder })
        })
        .take(MAX_RECENT)
        .collect()
}

/// 主页右栏：欢迎区 + 最近打开列表。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    let items = recent_items(app);
    let (pressed, open) = view(&items, ui);
    if pressed {
        // 旧画面快照由帧首 poll 捕获；新页为文档（不可快照）→ 旧主页淡出覆盖实时文档。
        crate::gallery::snapshot::press_nav(
            app,
            ui,
            crate::gallery::transition::Dir::Switch,
            false,
        );
    }
    if let Some(path) = open {
        let same = app.active_surface() == crate::app::ActiveSurface::LibraryContent
            && app.main_view == crate::app::MainView::Document
            && app.document_path.as_deref() == Some(path.as_path());
        app.enter_library_content();
        app.main_view = crate::app::MainView::Document;
        app.open_document(path);
        if !same && app.unsaved.is_none() {
            crate::gallery::transition::start(app);
        }
    }
}

/// 离屏快照渲染主页（忽略交互结果，只画画面）。
pub(crate) fn snapshot(items: &[RecentItem], ui: &mut Ui<'_>) {
    let _ = view(items, ui);
}

/// 主页视图本体：返回 `(按下任意最近项, 点击打开的路径)`。
fn view(items: &[RecentItem], ui: &mut Ui<'_>) -> (bool, Option<PathBuf>) {
    let mut pressed = false;
    let mut open: Option<PathBuf> = None;
    let title = t!("home-welcome-title");
    let hint = t!("home-welcome-hint");
    let recent_title = t!("home-recent-title");
    let empty = t!("home-recent-empty");
    let theme = ui.theme();
    let ink = theme.foreground;
    let muted = theme.muted_foreground;
    let body = theme.font_size;
    let small = theme.font_size_sm;
    ui.scroll().w_fill().h_fill().children(|ui| {
        ui.column().w_fill().items_center().children(|ui| {
            ui.column()
                .w_fill()
                .max_w(CONTENT_WIDTH)
                .px(PAD_X)
                .pt(40.)
                .pb(60.)
                .gap(8.)
                .children(|ui| {
                    ui.row().items_center().gap(8.).children(|ui| {
                        crate::ui::icons::icon(
                            ui,
                            IconName::Home,
                            crate::ui::tokens::ICON_MD,
                            muted,
                        );
                        ui.text(title).text_size(20.).text_color(ink);
                    });
                    ui.text(hint).text_size(small).text_color(muted);
                    ui.row().w_fill().mt(20.).items_center().children(|ui| {
                        ui.text(recent_title).text_size(body).text_color(ink);
                    });
                    if items.is_empty() {
                        ui.text(empty).text_size(small).text_color(muted);
                    }
                    for item in items {
                        let path = item.path.clone();
                        let name = item.name.clone();
                        let folder = item.folder.clone();
                        let scale = ui.scale_factor();
                        let row = ui
                            .canvas(Sizing::FILL, ROW_HEIGHT)
                            .aria_role(cpui::accesskit::Role::Button)
                            .aria_label(name.clone())
                            .aria_description(folder.clone())
                            .rounded(RADIUS_ITEM)
                            .paint(move |p| {
                                let (w, h) = p.size();
                                let theme = *p.theme();
                                let hovered = p.response().hovered();
                                let (hover_fill, selected_fill) = row_fills(&theme);
                                let fill = if hovered { selected_fill } else { hover_fill };
                                if hovered {
                                    p.rounded(
                                        Rect::new(8., 1., (w - 16.).max(0.), h - 2.),
                                        RADIUS_ITEM,
                                        fill,
                                    );
                                }
                                let icon_color = if hovered {
                                    theme.foreground
                                } else {
                                    theme.muted_foreground
                                };
                                crate::ui::icons::paint(
                                    p,
                                    IconName::FileText,
                                    Rect::new(16., (h - 16.) / 2., 16., 16.),
                                    icon_color,
                                    scale,
                                );
                                let name_font = Font::ui(13.);
                                let path_font = Font::ui(11.);
                                let path_w = p.measure(path_font, &folder);
                                let path_reserve = if folder.is_empty() {
                                    0.
                                } else {
                                    path_w.min((w * 0.5).max(0.)) + 16.
                                };
                                let name_max = (w - 48. - path_reserve).max(0.);
                                let name_text = truncate_text(p, name_font, &name, name_max);
                                let name_y = (h - 18.) / 2.;
                                p.text(name_font, (40., name_y), &name_text, theme.foreground);
                                if !folder.is_empty() && w > 48. + name_max + 24. {
                                    let path_max = (w - 40. - name_max - 16.).max(0.);
                                    let path_text = truncate_text(p, path_font, &folder, path_max);
                                    let text_w = p.measure(path_font, &path_text);
                                    p.text(
                                        path_font,
                                        ((w - 16. - text_w).max(40.), (h - 15.) / 2.),
                                        &path_text,
                                        theme.muted_foreground,
                                    );
                                }
                            });
                        if row.pressed() {
                            pressed = true;
                        }
                        if row.clicked() {
                            open = Some(path);
                        }
                    }
                });
        });
    });
    (pressed, open)
}
