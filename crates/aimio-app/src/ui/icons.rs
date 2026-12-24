//! 应用层图标封装（Q-197 A1）：统一委托官方 `ui.icon` / `Painter::icon`，
//! 不再维护自研笔画封顶与路径构造。

use aimio_workspace::{FileKind, file_kind};
use cpui::{Color, IconName, Painter, Rect, Response, Ui};

/// 文件属性类别 → cpui 现成文件图标（默认浅灰由调用点决定；目录展开态由调用点处理）。
pub(crate) fn file_kind_icon(kind: FileKind) -> IconName {
    match kind {
        FileKind::Folder => IconName::Folder,
        FileKind::Markdown => IconName::FileMarkdown,
        FileKind::Image => IconName::FileImage,
        FileKind::Code => IconName::FileCode,
        FileKind::Shell => IconName::FileShell,
        FileKind::Config => IconName::FileConfig,
        FileKind::Json => IconName::FileJson,
        FileKind::Data => IconName::FileData,
        FileKind::Text => IconName::FileText,
        FileKind::Archive => IconName::FileArchive,
        FileKind::Audio => IconName::FileAudio,
        FileKind::Video => IconName::FileVideo,
        FileKind::Font => IconName::FileFont,
        FileKind::Other => IconName::File,
    }
}

/// 按原始文件名属性取文件图标（侧栏等有扩展名的场景）。
pub(crate) fn file_icon(name: &str) -> IconName {
    file_kind_icon(file_kind(name))
}

/// 在 `p` 上绘制 `name`（官方 `Painter::icon`；`_scale` 仅为兼容既有调用点保留）。
pub(crate) fn paint(p: &mut Painter<'_>, name: IconName, rect: Rect, color: Color, _scale: f32) {
    p.icon(name, rect, color);
}

/// 占位绘制一个纯图标（官方 `ui.icon` 装饰，不接收指针、无无障碍角色）。
pub(crate) fn icon(ui: &mut Ui<'_>, name: IconName, size: f32, color: Color) -> Response {
    ui.icon(name).size(size).text_color(color).response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Setup};

    struct AllIcons;

    impl cpui::App for AllIcons {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            let scale = ui.scale_factor();
            ui.column().gap(2.).children(|ui| {
                for &name in IconName::ALL.iter() {
                    ui.canvas(24., 24.).paint(|p| {
                        paint(
                            p,
                            name,
                            Rect::new(0.0, 0.0, 24.0, 24.0),
                            p.theme().foreground,
                            scale,
                        );
                    });
                }
            });
        }
    }

    #[test]
    fn every_icon_paints_ink_without_panicking() {
        let mut harness = Harness::with(Setup::new().size(200, 600), AllIcons);
        harness.settle();
        let snapshot = harness.snapshot();
        let background = snapshot.pixels[snapshot.pixels.len() - 1] & 0x00ff_ffff;
        let ink = snapshot
            .pixels
            .iter()
            .filter(|&&pixel| (pixel & 0x00ff_ffff) != background)
            .count();
        assert!(ink > 0, "icons leave ink on the canvas");
    }

    #[test]
    fn file_icons_map_markdown_and_other_types() {
        assert_eq!(file_kind_icon(FileKind::Folder), IconName::Folder);
        assert_eq!(file_kind_icon(FileKind::Markdown), IconName::FileMarkdown);
        assert_ne!(
            file_kind_icon(FileKind::Markdown),
            file_kind_icon(FileKind::Other),
            "markdown gets its own file icon"
        );
        assert_eq!(file_icon("notes.md"), IconName::FileMarkdown);
        assert_eq!(file_icon("cover.png"), IconName::FileImage);
        assert_eq!(file_icon("main.rs"), IconName::FileCode);
        assert_eq!(file_icon("LICENSE"), IconName::File);
    }

    #[test]
    fn icon_widget_draws_in_its_box() {
        struct One;
        impl cpui::App for One {
            fn ui(&mut self, ui: &mut Ui<'_>) {
                let color = ui.theme().foreground;
                ui.row().children(|ui| {
                    icon(ui, IconName::Close, 16.0, color);
                });
            }
        }
        let mut harness = Harness::with(Setup::new().size(120, 80), One);
        harness.settle();
        let snapshot = harness.snapshot();
        let background = snapshot.pixels[snapshot.pixels.len() - 1] & 0x00ff_ffff;
        let ink = snapshot
            .pixels
            .iter()
            .filter(|&&pixel| (pixel & 0x00ff_ffff) != background)
            .count();
        assert!(ink > 4, "icon widget paints strokes");
    }
}
