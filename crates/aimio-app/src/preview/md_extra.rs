//! 通用块布局的辅助件：frontmatter 元数据表与系统浏览器打开（表格 W5 迁 `table.rs`）。
//!
//! 自 `md_view.rs` 拆出（W4 守单文件 600 行）；接口与数值行为不变，排版数值取 `TYPOGRAPHY`。

use cpui::{IconName, Ui};

use crate::preview::document_theme::{DocumentColors, TYPOGRAPHY};

/// frontmatter 元数据表:默认折叠为一行(首行摘要 + 展开/收起),展开后 `key: value` 列表。
pub(crate) fn render_frontmatter(ui: &mut Ui<'_>, value: &str, colors: &DocumentColors) {
    let open = ui.local_mut("aimio-frontmatter-open", || false, |open| *open);
    let summary = value
        .lines()
        .find(|line| line.trim_start().starts_with("title:"))
        .or_else(|| value.lines().next())
        .unwrap_or("")
        .trim()
        .to_owned();
    ui.row().w_fill().items_center().gap(4).children(|ui| {
        if ui
            .button("")
            .ghost()
            .small()
            .icon(if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .clicked()
        {
            ui.local_mut(
                "aimio-frontmatter-open",
                || false,
                |open| {
                    *open = !*open;
                },
            );
        }
        ui.text(summary).text_color(colors.caption);
    });
    if !open {
        return;
    }
    let spec = &TYPOGRAPHY.code;
    ui.column()
        .w_fill()
        .bg(colors.code_bg)
        .border(spec.border, colors.border)
        .rounded(spec.radius)
        .p(spec.padding)
        .gap(2)
        .children(|ui| {
            for line in value.lines() {
                let Some((key, val)) = line.split_once(':') else {
                    continue;
                };
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.text(key.trim().to_owned()).text_color(colors.caption);
                    ui.text(val.trim().to_owned()).text_color(colors.text);
                });
            }
        });
}

/// 只打开有明确协议的链接：文档内容不可信，别把任意字符串交给系统。
fn openable_link(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

/// 链接点击:系统默认浏览器打开(Windows 用协议处理器;macOS `open`;Linux `xdg-open`)。
///
/// Windows 不走 `cmd /c start`：`cmd` 会把 URL 里的 `&` / `|` 当命令分隔符，
/// 恶意文档的链接因此可以执行任意命令。`rundll32 url.dll,FileProtocolHandler`
/// 直接接收一个参数，不经过 shell。
pub(crate) fn open_in_browser(url: &str) {
    let url = url.trim();
    if !openable_link(url) {
        return;
    }
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = std::process::Command::new("rundll32.exe");
        command.args(["url.dll,FileProtocolHandler", url]);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = std::process::Command::new("open");
        command.arg(url);
        command
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut command = {
        let mut command = std::process::Command::new("xdg-open");
        command.arg(url);
        command
    };
    let _ = command.spawn();
}

#[cfg(test)]
mod link_tests {
    use super::openable_link;

    #[test]
    fn only_explicit_web_and_mail_links_are_opened() {
        assert!(openable_link("https://example.com/a?b=1&c=2"));
        assert!(openable_link("HTTP://Example.com"));
        assert!(openable_link("mailto:a@example.com"));
        assert!(!openable_link("javascript:alert(1)"));
        assert!(!openable_link("file:///C:/Windows/System32/calc.exe"));
        assert!(!openable_link("calc.exe"));
        assert!(!openable_link(""));
        assert!(!openable_link("aimio://footnote/def/1"));
    }
}
