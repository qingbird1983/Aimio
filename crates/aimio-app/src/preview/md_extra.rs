//! 通用块布局的辅助件：frontmatter 元数据表与系统浏览器打开（表格 W5 迁 `table.rs`）。
//!
//! 自 `md_view.rs` 拆出（W4 守单文件 600 行）；接口与数值行为不变，排版数值取 `ReadingStyle.typo`。

use aimio_md::{Document, Node, NodeKind};
use cpui::{IconName, Ui};

use crate::preview::document_theme::{ReadingStyle, Typography};

/// frontmatter 元数据表:默认折叠为一行(首行摘要 + 展开/收起),展开后 `key: value` 列表。
pub(crate) fn render_frontmatter(ui: &mut Ui<'_>, value: &str, colors: &ReadingStyle) {
    let open = ui.local_mut("aimio-frontmatter-open", || false, |open| *open);
    let summary = value
        .lines()
        .find(|line| line.trim_start().starts_with("title:"))
        .or_else(|| value.lines().next())
        .unwrap_or("")
        .trim()
        .to_owned();
    let z = colors.typo.body.size / 16.;
    if colors.still {
        // 缩略静态：元数据不声明折叠按钮（界面控件尺寸不随正文缩放），只留摘要行。
        ui.text(summary)
            .text_size(colors.typo.caption_size)
            .text_color(colors.caption);
        return;
    }
    ui.row().w_fill().items_center().gap(4. * z).children(|ui| {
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
    let spec = &colors.typo.code;
    ui.column()
        .w_fill()
        .bg(colors.code_fill)
        .border(spec.border, colors.code_border)
        .rounded(spec.fallback_radius)
        .px(spec.fallback_pad_x)
        .py(spec.fallback_pad_y)
        .gap(2. * z)
        .children(|ui| {
            for line in value.lines() {
                let Some((key, val)) = line.split_once(':') else {
                    continue;
                };
                ui.row().w_fill().gap(8. * z).children(|ui| {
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

/// 是否为 GitHub Callout 引用（首段文本以 `[!` 开头）。
fn is_callout_quote(node: &Node) -> bool {
    let Some(first) = node.children().first() else {
        return false;
    };
    matches!(first.kind(), NodeKind::Paragraph)
        && first.children().iter().any(|child| match child.kind() {
            NodeKind::Text { value } => value.trim_start().starts_with("[!"),
            _ => false,
        })
}

/// 是否独立成块的图片（`![..](..)` 段落或链接包裹的图片）。
fn is_image_block(node: &Node) -> bool {
    match node.kind() {
        NodeKind::Image { .. } => true,
        NodeKind::Paragraph => match node.children() {
            [only] => match only.kind() {
                NodeKind::Image { .. } => true,
                NodeKind::Link { .. } => {
                    matches!(only.children(), [inner] if matches!(inner.kind(), NodeKind::Image { .. }))
                }
                _ => false,
            },
            _ => false,
        },
        _ => false,
    }
}

/// 相邻顶层块的上下间距：标题取规格表；表格上下 22z、图片块上 16z / 下 18z（ArcMD）；
/// 其余块取 block_gap。
pub(crate) fn block_spacing(node: &Node, index: usize, typo: &Typography) -> (f32, f32) {
    let z = typo.body.size / 16.;
    match node.kind() {
        NodeKind::Heading { depth } => {
            let spec = typo.heading_at(*depth, index == 0);
            (spec.top, spec.bottom)
        }
        NodeKind::Table { .. } => (22. * z, 22. * z),
        // GitHub Callout（W4）：块上下 16z + 下另加 8z。
        NodeKind::Blockquote if is_callout_quote(node) => (16. * z, 24. * z),
        _ if is_image_block(node) => (16. * z, 18. * z),
        _ => (typo.block_gap, typo.block_gap),
    }
}

/// 译文行与相邻行合并间距用的首/尾块间距。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct RowSpacing {
    pub(crate) before: f32,
    pub(crate) after: f32,
}

/// 一行（译文/对照块）的首块上间距与末块下间距；空文档为 0。
pub(crate) fn row_spacing(doc: &Document, typo: &Typography) -> RowSpacing {
    let blocks = doc.blocks();
    let (Some(first), Some(last)) = (blocks.first(), blocks.last()) else {
        return RowSpacing::default();
    };
    RowSpacing {
        before: block_spacing(first, 0, typo).0,
        after: block_spacing(last, blocks.len() - 1, typo).1,
    }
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
