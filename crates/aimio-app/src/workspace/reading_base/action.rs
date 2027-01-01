//! 阅读/译文覆盖层的链接点击语义（Phase-12 M4c-2 自旧 `preview::md_view`/`link_action` 迁出）：
//! 翻译入口 / 脚注跳转 / 任务勾选 / 文档内链接记入 [`LinkClick`] 由 App 消费，普通外链直接
//! 交系统浏览器（先校验协议，文档内容不可信）。

use aimio_markdown::semantic::footnote::{FOOTNOTE_DEF_PREFIX, FOOTNOTE_REF_PREFIX};

/// 行内链接点击的结果：翻译入口、脚注跳转、任务勾选，或文档内链接（锚点 / 相对 `.md`）；
/// 普通外链已在 [`click_link`] 内直接打开。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LinkClick {
    /// 「翻译此段」单元键（译文视图消费）。
    Translate(String),
    /// 正文脚注引用 → 跳对应编号的脚注定义。
    FootnoteDef(u32),
    /// 脚注 `↩` 回链 → 跳对应编号的第 `index` 次引用处（`index` 从 0 起）。
    FootnoteRef { number: u32, index: usize },
    /// 任务列表勾选框点击：原文里 `[ ]` / `[x]` 的字节偏移。
    Task { start: usize },
    /// 文内锚点（`#slug`）或相对 `.md` 链接原文（由 App 解析跳转/打开）。
    Link(String),
}

/// 目录定位结果：标题块相对内容顶的 y（滚动跟随）与跳转目标位置。
pub(crate) struct OutlineMap {
    /// (顶层块索引, 相对内容顶的 y)，只收标题块。
    pub(crate) tops: Vec<(usize, f32)>,
    /// 目标块已渲染时为其窗口 y；未渲染时为按排版估计的内容 y。
    pub(crate) jump: Option<f32>,
    /// 目标块顶相对滚动内容顶的 y（不含页首留白），用于平滑跳转的目标 offset。
    pub(crate) jump_offset: Option<f32>,
    /// `jump` 是否是本帧实际渲染的目标块窗口 y（而非估计内容坐标）。
    pub(crate) jump_rendered: bool,
    /// 本帧点击了脚注引用/回链时要跳转的顶层块索引。
    pub(crate) link_jump: Option<usize>,
    /// 本帧其余链接动作（任务勾选 / 文内锚点 / 相对文档链接），交 App 处理。
    pub(crate) link_action: Option<LinkClick>,
    /// 本帧预览右键菜单触发的异步/对话框动作（交 App 在借用归还后执行）。
    pub(crate) preview_action: Option<super::PreviewAction>,
}

pub(crate) fn click_link(url: &str, links: &mut Option<LinkClick>) {
    if let Some(key) = url.strip_prefix(aimio_translate::TRANSLATE_LINK_PREFIX) {
        *links = Some(LinkClick::Translate(key.to_owned()));
        return;
    }
    if let Some(number) = url
        .strip_prefix(FOOTNOTE_DEF_PREFIX)
        .and_then(|rest| rest.parse::<u32>().ok())
    {
        *links = Some(LinkClick::FootnoteDef(number));
        return;
    }
    if let Some(rest) = url.strip_prefix(FOOTNOTE_REF_PREFIX)
        && let Some((number, index)) = rest.split_once('/')
        && let (Ok(number), Ok(index)) = (number.parse::<u32>(), index.parse::<usize>())
    {
        *links = Some(LinkClick::FootnoteRef { number, index });
        return;
    }
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return;
    }
    if aimio_workspace::is_wiki_href(trimmed) {
        *links = Some(LinkClick::Link(trimmed.to_owned()));
        return;
    }
    if trimmed.starts_with('#') || !has_scheme(trimmed) {
        *links = Some(LinkClick::Link(trimmed.to_owned()));
        return;
    }
    open_in_browser(trimmed);
}

/// 是否带 URL 协议（`scheme:` 在首个 `/` `?` `#` 之前）。
fn has_scheme(url: &str) -> bool {
    let Some(colon) = url.find(':') else {
        return false;
    };
    if url
        .find(['/', '?', '#'])
        .is_some_and(|delimiter| delimiter < colon)
    {
        return false;
    }
    let scheme = &url[..colon];
    !scheme.is_empty()
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// 只打开有明确协议的链接：文档内容不可信，别把任意字符串交给系统。
fn openable_link(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

/// 链接点击：系统默认浏览器打开（Windows 用协议处理器；macOS `open`；Linux `xdg-open`）。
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

/// 用系统默认关联程序打开本地文件（PDF / 图片等非 Markdown 链接目标）。
///
/// Windows 直接调 `ShellExecuteW("open")`，不经过 shell（路径不拼命令串，避免注入）；
/// macOS `open`；Linux `xdg-open`。
pub(crate) fn open_in_default_app(path: &std::path::Path) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "shell32")]
        unsafe extern "system" {
            fn ShellExecuteW(
                hwnd: *mut std::ffi::c_void,
                operation: *const u16,
                file: *const u16,
                parameters: *const u16,
                directory: *const u16,
                show: i32,
            ) -> *mut std::ffi::c_void;
        }
        fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
            value.encode_wide().chain(std::iter::once(0)).collect()
        }
        let verb = wide(std::ffi::OsStr::new("open"));
        let file = wide(path.as_os_str());
        let _ = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(path).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn internal_links_map_to_app_actions() {
        let mut action = None;
        click_link("aimio://translate/abc", &mut action);
        assert_eq!(action, Some(LinkClick::Translate("abc".to_owned())));
        click_link("aimio://footnote/def/2", &mut action);
        assert_eq!(action, Some(LinkClick::FootnoteDef(2)));
        click_link("aimio://footnote/ref/2/1", &mut action);
        assert_eq!(
            action,
            Some(LinkClick::FootnoteRef {
                number: 2,
                index: 1
            })
        );
        click_link("#heading", &mut action);
        assert_eq!(action, Some(LinkClick::Link("#heading".to_owned())));
    }
}
