//! 预览页右键菜单（Q-245）：空白全选 / 选区复制·复制为纯文本·全选 / 图片菜单。
//!
//! 打开时按落点快照上下文（选区文本 / 图片元信息与菜单数据），菜单期间不随指针变化；
//! 菜单本身复用 `ui::menu_system::context`，target 为阅读主画布（同一 `App.menu` 会话）。

use std::path::{Path, PathBuf};

use aimio_i18n::t;
use aimio_markdown::document::RichDoc;
use aimio_markdown::media::image::ImageContent;
use aimio_markdown::query;
use aimio_markdown::scene::{HitPayload, Point, Scene};
use aimio_markdown::semantic::ImageGalleryItem;
use aimio_workspace::{ImageMenuData, image_menu_data};
use cpui::{IconName, Response, Ui};

use crate::md_base::{CpuiText, LaidDoc};
use crate::preview::image_actions::{PendingImageSave, image_content_at};
use crate::preview::lightbox::{Lightbox, open_image_content};
use crate::ui::menu_system::{Item, MenuBuilder, MenuSystem};

use super::{LinkClick, PreviewAction, ReadingBase, click_link};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuKind {
    Blank,
    Selection,
    Image,
}

#[derive(Clone)]
struct ImageContext {
    /// 打开菜单时的图片内容快照（克隆廉价）：执行动作时不再按 `AssetId` 回查当前
    /// scene（审计 45·14：菜单打开期间延迟图片完成加载会让资产下标后移）。
    content: Option<ImageContent>,
    url: String,
    raw_alt: String,
    title: Option<String>,
    link: Option<String>,
    source: Option<PathBuf>,
    data: ImageMenuData,
}

/// 菜单打开期间的上下文快照（关闭后清空）。
#[derive(Clone)]
pub(super) struct PreviewMenuState {
    kind: MenuKind,
    image: Option<ImageContext>,
    selection_text: String,
    blank: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Copy,
    CopyPlain,
    SelectAll,
    ZoomImage,
    OpenLink,
    CopyImage,
    CopyRelativePath,
    CopyAbsolutePath,
    CopyMarkdown,
    SaveImageAs,
    RevealFile,
    OpenWithDefaultApp,
}

fn image_hit_at(scene: &Scene, point: Point) -> Option<&HitPayload> {
    // 图片上的悬停按钮（小图时几乎覆盖整图）不挡图片右键菜单；非图片的 Action 按钮上不弹菜单。
    if let Some(hit) = scene.hits.iter().find(|hit| {
        matches!(hit.payload, HitPayload::ImageLightbox { .. }) && hit.rect.contains(point)
    }) {
        return Some(&hit.payload);
    }
    if scene
        .hits
        .iter()
        .any(|hit| matches!(hit.payload, HitPayload::Action { .. }) && hit.rect.contains(point))
    {
        return None;
    }
    None
}

fn image_context(scene: &Scene, base: &Path, payload: &HitPayload) -> Option<ImageContext> {
    let HitPayload::ImageLightbox {
        asset,
        url,
        raw_alt,
        title,
        link,
        source,
        ..
    } = payload
    else {
        return None;
    };
    let content = image_content_at(scene, *asset);
    let data = image_menu_data(
        url,
        raw_alt,
        title.as_deref(),
        source.as_deref(),
        Some(base),
    );
    Some(ImageContext {
        content,
        url: url.clone(),
        raw_alt: raw_alt.clone(),
        title: title.clone(),
        link: link.clone(),
        source: source.clone(),
        data,
    })
}

fn selection_hit(
    laid: &LaidDoc,
    rich: &RichDoc,
    engine: &CpuiText<'_>,
    selection: aimio_markdown::document::SourceSelection,
    point: Point,
    viewport: (f32, f32),
) -> Option<String> {
    if selection.is_empty() {
        return None;
    }
    let anchor = query::source_to_reading_pos(rich, laid, selection.anchor)?;
    let caret = query::source_to_reading_pos(rich, laid, selection.caret)?;
    let text = query::selection_text(laid, rich, anchor, caret);
    if text.is_empty() {
        return None;
    }
    let rects = query::text_selection_rects(laid, engine, anchor, caret, Some(viewport));
    rects
        .iter()
        .any(|rect| {
            point.x >= rect.x - 2.0
                && point.x <= rect.x + rect.width + 2.0
                && point.y >= rect.y - 2.0
                && point.y <= rect.y + rect.height + 2.0
        })
        .then_some(text)
}

/// 右键菜单处理：打开判定、上下文快照、菜单渲染与命令执行。
/// 返回本帧触发的链接动作与需由 App 执行的异步/对话框动作。
#[allow(clippy::too_many_arguments)]
pub(super) fn handle(
    ui: &mut Ui<'_>,
    canvas: &Response,
    laid: &LaidDoc,
    scene: &Scene,
    rich: &RichDoc,
    base: &Path,
    state: &mut ReadingBase,
    lightbox: &mut Lightbox,
    menu: &mut MenuSystem,
    engine: &CpuiText<'_>,
    viewport: (f32, f32),
    selection: &mut aimio_markdown::document::SourceSelection,
) -> (Option<LinkClick>, Option<PreviewAction>, bool) {
    let mut link_action: Option<LinkClick> = None;
    let mut action: Option<PreviewAction> = None;

    let canvas_rect = canvas.rect();
    let was_open = menu.is_open_on(canvas);
    if !was_open
        && !lightbox.is_open()
        && ui.input().secondary
        && let Some(pointer) = ui.pointer()
        && pointer.0 >= canvas_rect.x
        && pointer.0 <= canvas_rect.x + canvas_rect.w
        && pointer.1 >= canvas_rect.y
        && pointer.1 <= canvas_rect.y + canvas_rect.h
        && let Some(ctx) = open_context(
            laid,
            scene,
            rich,
            base,
            *selection,
            engine,
            viewport,
            pointer,
            canvas_rect,
        )
    {
        state.preview_menu = Some(ctx);
        menu.open_at(canvas, pointer);
    }
    if !crate::ui::menu_system::context_would_open(menu, canvas) {
        state.preview_menu = None;
        return (link_action, action, false);
    }
    let Some(snapshot) = state.preview_menu.clone() else {
        state.preview_menu = None;
        return (link_action, action, true);
    };
    let Some(command) = crate::ui::menu_system::context(ui, menu, canvas, |m| show(m, &snapshot))
    else {
        return (link_action, action, true);
    };
    execute(
        ui,
        command,
        &snapshot,
        laid,
        rich,
        base,
        state,
        selection,
        lightbox,
        &mut link_action,
        &mut action,
    );
    if !menu.is_open_on(canvas) {
        state.preview_menu = None;
    }
    (link_action, action, true)
}

/// 按落点判定打开后的上下文；指针不在画布可视区或不产生菜单时返回 None。
#[allow(clippy::too_many_arguments)]
fn open_context(
    laid: &LaidDoc,
    scene: &Scene,
    rich: &RichDoc,
    base: &Path,
    selection: aimio_markdown::document::SourceSelection,
    engine: &CpuiText<'_>,
    viewport: (f32, f32),
    pointer: (f32, f32),
    canvas_rect: cpui::Rect,
) -> Option<PreviewMenuState> {
    let local = (pointer.0 - canvas_rect.x, pointer.1 - canvas_rect.y);
    if local.0 < 0.0 || local.1 < 0.0 || local.0 > canvas_rect.w || local.1 > canvas_rect.h {
        return None;
    }
    let point = Point::new(local.0, local.1);
    if let Some(payload) = image_hit_at(scene, point)
        && let Some(image) = image_context(scene, base, payload)
    {
        return Some(PreviewMenuState {
            kind: MenuKind::Image,
            image: Some(image),
            selection_text: String::new(),
            blank: false,
        });
    }
    // 非图片的覆盖层按钮（代码复制/折叠/表格复制等）上右键不弹菜单。
    if scene
        .hits
        .iter()
        .any(|hit| matches!(hit.payload, HitPayload::Action { .. }) && hit.rect.contains(point))
    {
        return None;
    }
    if let Some(text) = selection_hit(laid, rich, engine, selection, point, viewport) {
        return Some(PreviewMenuState {
            kind: MenuKind::Selection,
            image: None,
            selection_text: text,
            blank: false,
        });
    }
    Some(PreviewMenuState {
        kind: MenuKind::Blank,
        image: None,
        selection_text: String::new(),
        blank: query::document_range_hit(laid, rich).is_some(),
    })
}

fn show<'c>(m: &mut MenuBuilder<'c, Command>, ctx: &PreviewMenuState) {
    let select_hint = Some(cpui::Shortcut::command('a').to_string());
    match ctx.kind {
        MenuKind::Blank => {
            m.item(
                Item::new(t!("preview-menu-select-all"))
                    .icon(IconName::SquareCheck)
                    .shortcut_if(select_hint)
                    .disabled(!ctx.blank),
                Command::SelectAll,
            );
        }
        MenuKind::Selection => {
            let copy_hint = Some(cpui::Shortcut::command('c').to_string());
            m.item(
                Item::new(t!("menu-copy"))
                    .icon(IconName::Copy)
                    .shortcut_if(copy_hint)
                    .disabled(ctx.selection_text.is_empty()),
                Command::Copy,
            );
            m.item(
                Item::new(t!("preview-menu-copy-plain"))
                    .icon(IconName::Clipboard)
                    .disabled(ctx.selection_text.is_empty()),
                Command::CopyPlain,
            );
            m.separator();
            m.item(
                Item::new(t!("preview-menu-select-all"))
                    .icon(IconName::SquareCheck)
                    .shortcut_if(select_hint)
                    .disabled(!ctx.blank),
                Command::SelectAll,
            );
        }
        MenuKind::Image => {
            let Some(image) = &ctx.image else {
                debug_assert!(false, "image menu without context");
                return;
            };
            let local = image.data.local_source.is_some();
            m.item(
                Item::new(t!("richtext-media-zoom"))
                    .icon(IconName::ZoomIn)
                    .disabled(image.content.is_none()),
                Command::ZoomImage,
            );
            if image
                .link
                .as_deref()
                .is_some_and(|link| !link.trim().is_empty())
            {
                m.item(
                    Item::new(t!("richtext-media-link-open")).icon(IconName::ExternalLink),
                    Command::OpenLink,
                );
            }
            m.separator();
            m.item(
                Item::new(t!("preview-menu-copy-image"))
                    .icon(IconName::Copy)
                    .disabled(image.content.is_none()),
                Command::CopyImage,
            );
            m.submenu(t!("preview-menu-copy-more"), |sub| {
                sub.item(
                    Item::new(t!("preview-menu-copy-relative"))
                        .disabled(image.data.relative_path.is_none()),
                    Command::CopyRelativePath,
                );
                sub.item(
                    Item::new(t!("preview-menu-copy-absolute"))
                        .disabled(image.data.absolute_path.is_none()),
                    Command::CopyAbsolutePath,
                );
                sub.item(
                    Item::new(t!("preview-menu-copy-markdown"))
                        .disabled(image.data.markdown.is_none()),
                    Command::CopyMarkdown,
                );
            });
            m.item(
                Item::new(t!("preview-image-save-as"))
                    .icon(IconName::Download)
                    .disabled(!local && image.content.is_none()),
                Command::SaveImageAs,
            );
            m.separator();
            m.item(
                Item::new(t!("workspace-reveal")).disabled(!local),
                Command::RevealFile,
            );
            m.item(
                Item::new(t!("viewer-open-default-app")).disabled(!local),
                Command::OpenWithDefaultApp,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn execute(
    ui: &mut Ui<'_>,
    command: Command,
    ctx: &PreviewMenuState,
    laid: &LaidDoc,
    rich: &RichDoc,
    base: &Path,
    state: &mut ReadingBase,
    selection: &mut aimio_markdown::document::SourceSelection,
    lightbox: &mut Lightbox,
    link_action: &mut Option<LinkClick>,
    action: &mut Option<PreviewAction>,
) {
    match command {
        Command::Copy | Command::CopyPlain => {
            if !ctx.selection_text.is_empty() {
                ui.copy_text(ctx.selection_text.clone());
            }
        }
        Command::SelectAll => {
            if let Some((anchor, caret)) = query::document_range_hit(laid, rich)
                && let (Some(a), Some(b)) = (
                    query::reading_pos_to_source(rich, laid, anchor),
                    query::reading_pos_to_source(rich, laid, caret),
                )
            {
                *selection = aimio_markdown::document::SourceSelection::new(a, b);
                state.dragging = false;
                ui.request_repaint();
            }
        }
        Command::ZoomImage => {
            let Some(image) = ctx.image.as_ref() else {
                return;
            };
            let Some(content) = image.content.clone() else {
                return;
            };
            let meta = ImageGalleryItem {
                url: image.url.clone(),
                alt: image.raw_alt.clone(),
                title: image.title.clone(),
                link: image.link.clone(),
                source: image.source.clone(),
            };
            open_image_content(
                lightbox,
                meta,
                content,
                Some((rich, base, ui.theme().is_dark())),
            );
        }
        Command::OpenLink => {
            if let Some(link) = ctx.image.as_ref().and_then(|image| image.link.as_deref()) {
                click_link(link, link_action);
            }
        }
        Command::CopyImage => {
            if let Some(image) = ctx.image.as_ref()
                && let Some(content) = image.content.clone()
            {
                *action = Some(PreviewAction::CopyImage {
                    content,
                    source: image.source.clone(),
                    url: image.url.clone(),
                });
            }
        }
        Command::CopyRelativePath => {
            if let Some(text) = ctx
                .image
                .as_ref()
                .and_then(|i| i.data.relative_path.clone())
            {
                ui.copy_text(text);
            }
        }
        Command::CopyAbsolutePath => {
            if let Some(text) = ctx
                .image
                .as_ref()
                .and_then(|i| i.data.absolute_path.clone())
            {
                ui.copy_text(text);
            }
        }
        Command::CopyMarkdown => {
            if let Some(text) = ctx.image.as_ref().and_then(|i| i.data.markdown.clone()) {
                ui.copy_text(text);
            }
        }
        Command::SaveImageAs => {
            let Some(image) = ctx.image.as_ref() else {
                return;
            };
            let source = image.source.clone().filter(|path| path.is_file());
            let content = if source.is_some() {
                None
            } else {
                image.content.clone()
            };
            if source.is_none() && content.is_none() {
                return;
            }
            *action = Some(PreviewAction::SaveImage(PendingImageSave {
                source,
                content,
                url: image.url.clone(),
                default_name: image.data.default_save_name.clone(),
            }));
        }
        Command::RevealFile => {
            if let Some(path) = ctx
                .image
                .as_ref()
                .and_then(|image| image.data.local_source.as_deref())
            {
                crate::shell::menu_actions::reveal(path);
            }
        }
        Command::OpenWithDefaultApp => {
            if let Some(path) = ctx
                .image
                .as_ref()
                .and_then(|image| image.data.local_source.as_deref())
            {
                super::open_in_default_app(path);
            }
        }
    }
}

#[cfg(test)]
mod image_snapshot_tests {
    use super::*;
    use aimio_markdown::media::image::RasterImage;
    use aimio_markdown::scene::{AssetId, SceneAsset};
    use std::sync::Arc;

    fn raster(red: u8) -> RasterImage {
        RasterImage::from_rgba(
            2,
            1,
            Arc::<[u8]>::from(vec![red, 0, 0, 255, red, 0, 0, 255]),
        )
        .expect("raster")
    }

    #[test]
    fn image_context_snapshots_content_not_asset_index() {
        // 审计 45·14：菜单快照直接持图片内容，不按 AssetId 回查当前场景；
        // 菜单打开期间延迟图完成加载使资产下标后移，动作仍作用于原图 B。
        let b = raster(200);
        let mut scene = Scene::default();
        scene.assets.push(SceneAsset::Raster(b.clone()));
        let payload = HitPayload::ImageLightbox {
            asset: AssetId(0),
            alt: "B".into(),
            source: None,
            anchor: None,
            url: "b.png".into(),
            raw_alt: "B".into(),
            title: None,
            link: None,
        };
        let snapshot = image_context(&scene, Path::new("."), &payload).expect("context");

        // 模拟重排：A（延迟图）插入到 B 之前，旧下标 0 现在指向 A。
        let mut reordered = Scene::default();
        reordered.assets.push(SceneAsset::Raster(raster(10)));
        reordered.assets.push(SceneAsset::Raster(b));
        let current = image_content_at(&reordered, AssetId(0)).expect("A content");
        assert_eq!(current.bytes(), 8);
        match snapshot.content.expect("snapshot content") {
            ImageContent::Bitmap(raster) => assert_eq!(raster.pixels()[0], 200, "still B"),
            _ => panic!("expected bitmap"),
        }
        assert_eq!(snapshot.url, "b.png");
    }
}
