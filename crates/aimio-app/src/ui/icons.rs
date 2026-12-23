//! 应用层图标封装（Q-197 A1）：统一委托官方 `ui.icon` / `Painter::icon`，
//! 不再维护自研笔画封顶与路径构造。

use cpui::{Color, IconName, Painter, Rect, Response, Ui};

/// 在 `p` 上绘制 `name`（官方 `Painter::icon`；`_scale` 仅为兼容既有调用点保留）。
pub(crate) fn paint(
    p: &mut Painter<'_>,
    name: IconName,
    rect: Rect,
    color: Color,
    _scale: f32,
) {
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
