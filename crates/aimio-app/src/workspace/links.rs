//! 文内链接动作（Phase-6 W3）：任务勾选等长回写、`#slug` 标题锚点跳转、相对 `.md` 链接打开。
//!
//! 链接解析与标题 slug 纯逻辑在 `aimio-workspace::links`；这里只执行打开/跳转/确认框。

use aimio_i18n::t;
use aimio_workspace::{LinkTarget, WikiTarget};

use crate::app::App;
use crate::workspace::reading_base::LinkClick;

impl App {
    /// 原文预览渲染后的链接/勾选动作（脚注跳转与「翻译此段」在别处处理）。
    pub(crate) fn handle_link_click(&mut self, click: LinkClick) {
        match click {
            LinkClick::Task { start } => self.toggle_task_at(start),
            LinkClick::Link(url) => self.follow_document_link(&url),
            _ => {}
        }
    }

    /// 任务勾选：等长替换原文 `[ ]` ↔ `[x]`，同步编辑器并标脏（原文仅由保存写盘）。
    ///
    /// 锁住的阅读页为只读（Phase-10）：任务勾选点击忽略；编辑页的任务框切换走模型事务（W3）。
    fn toggle_task_at(&mut self, start: usize) {
        if self.layout == crate::app::Layout::Preview && self.page_locked {
            return;
        }
        // 防抖期间编辑器与解析源偏移不一致：等同步落地后再点，避免改错位置。
        // 解析在途时预览仍显示旧 AST，旧偏移同样不能用于当前 source。
        if self.text.text() != self.source || !self.units_ready {
            return;
        }
        let Some(current) = self.source.as_bytes().get(start..start + 3) else {
            return;
        };
        let replacement: &[u8; 3] = match current {
            b"[ ]" => b"[x]",
            b"[x]" | b"[X]" => b"[ ]",
            _ => return,
        };
        let mut bytes = self.source.as_bytes().to_vec();
        bytes[start..start + 3].copy_from_slice(replacement);
        let Ok(text) = String::from_utf8(bytes) else {
            return;
        };
        self.replace_source_external(text.clone());
        self.source_dirty_at = None;
        self.apply_source(text);
    }

    /// `#slug` 标题锚点 / 相对路径 `.md`（可带 `#anchor`）/ WikiLink 内部链接。
    fn follow_document_link(&mut self, raw: &str) {
        if aimio_workspace::is_wiki_href(raw) {
            self.open_wiki_link(raw, false);
            return;
        }
        let Some(current) = self.document_path.clone() else {
            return;
        };
        match aimio_workspace::resolve_link(raw, &current) {
            LinkTarget::Anchor(anchor) => {
                self.jump_to_anchor(&anchor);
            }
            LinkTarget::Document { path, anchor } => {
                self.open_document(path);
                // 有未保存改动时先弹确认（同步切换未发生）：确认后再打开时不带锚点，避免误跳。
                if self.unsaved.is_none() {
                    self.pending_anchor = anchor;
                }
            }
            LinkTarget::Unsupported => {}
        }
    }

    /// 执行 WikiLink 目标（Phase-30 M4）：`Anchor` 同文档滚动；`Document` 打开目标文档并跳
    /// 锚点（编辑页 Ctrl+单击沿用既有新窗口规则，阅读页同窗口）；`Missing` 提示「未找到」
    /// 且不新建、不写盘。
    pub(crate) fn open_wiki_link(&mut self, href: &str, new_window: bool) {
        let Some(target) = self.wiki_click_target(href) else {
            self.wiki_missing_toast(href);
            return;
        };
        match target {
            WikiTarget::Anchor(anchor) => {
                if !self.jump_to_anchor(&anchor) {
                    self.wiki_missing_toast(href);
                }
            }
            WikiTarget::Document { path, anchor } => {
                if new_window {
                    self.doc_windows.queue(path, anchor);
                } else {
                    self.open_document(path);
                    if self.unsaved.is_none() {
                        self.pending_anchor = anchor;
                    }
                }
            }
            WikiTarget::Missing => self.wiki_missing_toast(href),
        }
    }

    /// WikiLink 缺失提示：只提示不跳转、不新建文件。
    fn wiki_missing_toast(&mut self, href: &str) {
        let label = aimio_workspace::parse_wiki_href(href)
            .map(|(target, anchor)| match (target.is_empty(), anchor) {
                (true, Some(anchor)) => anchor,
                (false, Some(anchor)) => format!("{target}#{anchor}"),
                (false, None) => target,
                (true, None) => href.to_owned(),
            })
            .unwrap_or_else(|| href.to_owned());
        self.message = Some(t!("workspace-wikilink-missing", target = label).to_string());
    }

    /// 按 GitHub 标题 slug 跳到对应大纲项（复用目录的平滑跳转）。
    pub(crate) fn jump_to_anchor(&mut self, anchor: &str) -> bool {
        let anchor = aimio_workspace::normalize_anchor(anchor);
        if anchor.is_empty() {
            return false;
        }
        let Some(index) = aimio_workspace::heading_slugs(&self.outline)
            .iter()
            .position(|slug| slug == &anchor)
        else {
            return false;
        };
        self.outline_target = Some(index);
        true
    }

    /// 打开新文档后解析落地时兑现 `pending_anchor`。
    pub(crate) fn consume_pending_anchor(&mut self) {
        if let Some(anchor) = self.pending_anchor.take() {
            self.jump_to_anchor(&anchor);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use cpui_test::{Harness, Role, Setup};

    use super::*;
    use crate::workspace::reading_base::LinkClick;

    #[test]
    fn task_toggle_waits_for_fresh_parse() {
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.source = "[ ] item".to_owned();
        app.set_source_text(app.source.clone());
        app.saved_text = app.source.clone();
        app.units_ready = false;
        app.handle_link_click(LinkClick::Task { start: 0 });
        assert_eq!(app.source, "[ ] item");
    }

    /// W2 起阅读页默认锁住（只读）：任务勾选点击忽略，不改原文、不标脏。
    /// 解锁编辑页的任务框切换走模型事务（W3 落位）。
    #[test]
    fn locked_reading_page_ignores_task_toggle() {
        let root = std::env::temp_dir().join(format!("aimio-task-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("doc.md");
        let markdown = "# 任务\n\n- [ ] 待办一项\n- [x] 已完成项\n";
        std::fs::write(&path, markdown).unwrap();
        let mut harness = Harness::with(
            Setup::new().size(1000, 700),
            crate::boot::offscreen("preview", Some(path), None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        let deadline = Instant::now() + Duration::from_secs(30);
        while harness.find(Role::Label, "待办一项").is_none() {
            assert!(Instant::now() < deadline, "文档未落地");
            harness.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            harness.app.page_locked,
            "preview opens the locked reading page"
        );
        let label = aimio_i18n::t!("preview-task-toggle", text = "待办一项".to_owned());
        harness.click(Role::CheckBox, &label);
        harness.settle();
        assert_eq!(harness.app.source, markdown);
        assert_eq!(harness.app.text.text(), markdown);
        assert_eq!(harness.app.saved_text, markdown);
        assert!(!harness.app.dirty);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn anchor_and_relative_markdown_links_navigate() {
        let root = std::env::temp_dir().join(format!("aimio-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let doc = root.join("doc.md");
        std::fs::write(
            &doc,
            "# 甲\n\n正文段落。\n\n## 乙\n\n[跳转](#乙)\n\n[另一篇](other.md#目标)\n",
        )
        .unwrap();
        let other = root.join("other.md");
        std::fs::write(&other, "# 目标\n\n另一篇的内容。\n").unwrap();
        let mut harness = Harness::with(
            Setup::new().size(1000, 700),
            crate::boot::offscreen("preview", Some(doc.clone()), None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        let deadline = Instant::now() + Duration::from_secs(30);
        while harness.find(Role::Label, "正文段落。").is_none() {
            assert!(Instant::now() < deadline, "文档未落地");
            harness.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        // 锚点直调：命中第二个标题。
        assert!(harness.app.jump_to_anchor("乙"));
        assert!(harness.app.outline_target.is_some());
        assert!(!harness.app.jump_to_anchor("不存在"));

        // 点击相对 `.md` 链接：切到目标文档。
        harness.click(Role::Link, "另一篇");
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        let deadline = Instant::now() + Duration::from_secs(30);
        while harness.find(Role::Label, "另一篇的内容。").is_none() {
            assert!(Instant::now() < deadline, "目标文档未打开");
            harness.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(harness.app.document_path.as_deref(), Some(other.as_path()));
        assert!(harness.app.units_ready);

        // 不存在的相对路径 / 非 md 链接不切换文档、不 panic。
        harness
            .app
            .handle_link_click(LinkClick::Link("missing.md".to_owned()));
        assert_eq!(harness.app.document_path.as_deref(), Some(other.as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn click_visible_link(harness: &mut Harness<crate::app::App>, name: &str) {
        let element = harness
            .all(Role::Link)
            .into_iter()
            .find(|element| element.name() == Some(name) && element.rect().w > 0.0)
            .unwrap_or_else(|| panic!("visible link {name} not found"));
        harness.click_at(element.center());
    }

    fn wait_until(
        harness: &mut Harness<crate::app::App>,
        mut ready: impl FnMut(&Harness<crate::app::App>) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !ready(harness) {
            assert!(Instant::now() < deadline, "document did not settle in time");
            harness.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        harness.settle();
    }

    fn open_wiki_doc(
        tag: &str,
        doc_markdown: &str,
        target_markdown: Option<&str>,
    ) -> (
        std::path::PathBuf,
        std::path::PathBuf,
        Harness<crate::app::App>,
    ) {
        let root =
            std::env::temp_dir().join(format!("aimio-wiki-app-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let doc = root.join("doc.md");
        std::fs::write(&doc, doc_markdown).unwrap();
        if let Some(markdown) = target_markdown {
            std::fs::write(root.join("target.md"), markdown).unwrap();
        }
        let mut harness = Harness::with(
            Setup::new().size(1000, 700).motion(false),
            crate::boot::offscreen("preview", Some(doc.clone()), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        wait_until(&mut harness, |h| {
            h.app.units_ready && !h.app.wiki_links.status.is_empty()
        });
        (root, doc, harness)
    }

    #[test]
    fn wikilink_resolution_table_marks_missing_and_click_opens_target_with_anchor() {
        let root = std::env::temp_dir().join(format!("aimio-wiki-nav-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let filler = "填充段落。\n\n".repeat(80);
        let doc = root.join("doc.md");
        std::fs::write(&doc, "[[target#节|去目标]] 与 [[缺失|缺失链接]]\n").unwrap();
        let target = root.join("target.md");
        std::fs::write(&target, format!("# 目标\n\n{filler}## 节\n\n末尾段落。\n")).unwrap();
        let mut harness = Harness::with(
            Setup::new().size(1000, 700).motion(false),
            crate::boot::offscreen("preview", Some(doc.clone()), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.settle();
        assert!(harness.app.units_ready, "document parse should settle");
        assert_eq!(
            harness.app.wiki_links.status.get("[[缺失]]"),
            Some(&aimio_markdown::typeset::WikiLinkStatus::Missing)
        );
        assert!(
            harness.find(Role::Link, "去目标").is_some(),
            "wikilink should render as a link"
        );

        // 解析表注入：存在目标与缺失态；渲染 span 使用缺失态前景 token。
        assert_eq!(
            harness.app.wiki_links.status.get("[[target#节]]"),
            Some(&aimio_markdown::typeset::WikiLinkStatus::Resolved)
        );
        assert!(matches!(
            harness.app.wiki_links.targets.get("[[target#节]]"),
            Some(WikiTarget::Document { path, anchor: Some(anchor) })
                if path == &target && anchor == "节"
        ));
        let laid = harness
            .app
            .base_reading
            .last_layout()
            .expect("reading laid");
        let missing_span = laid
            .blocks
            .iter()
            .flat_map(|block| block.spans.iter())
            .find(|span| span.link.as_deref() == Some("[[缺失]]"))
            .expect("missing wikilink span");
        assert_eq!(
            missing_span.color,
            aimio_markdown::render::colors::colors(false).wiki_missing
        );

        // 缺失点击：不切文档、不新建文件，toast 提示「未找到」。
        harness.click(Role::Link, "缺失链接");
        harness.settle();
        assert_eq!(harness.app.document_path.as_deref(), Some(doc.as_path()));
        assert!(!root.join("缺失.md").exists());
        let toast = harness
            .all(Role::Status)
            .into_iter()
            .filter_map(|element| element.name().map(str::to_owned))
            .any(|name| name.contains("未找到"));
        assert!(toast, "missing toast should be visible");

        // WikiLink 跨文档点击：打开目标文档并跳到 `#节` 锚点（长文档滚动）。
        harness.click(Role::Link, "去目标");
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        wait_until(&mut harness, |h| {
            h.app.units_ready
                && h.app.document_path.as_deref() == Some(target.as_path())
                && h.app.viewport.offset() > 50.0
        });
        assert_eq!(harness.app.document_path.as_deref(), Some(target.as_path()));
        assert!(harness.app.viewport.offset() > 50.0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn wikilink_local_anchor_and_toc_entry_click_scroll() {
        let filler = "填充段落。\n\n".repeat(80);
        let markdown =
            format!("# 开始\n\n[[#本地标题|回本地]]\n\n[TOC]\n\n{filler}## 本地标题\n\n底部。\n");
        let (root, doc, mut harness) = open_wiki_doc("anchor-toc", &markdown, None);
        assert_eq!(harness.app.document_path.as_deref(), Some(doc.as_path()));
        assert!((harness.app.viewport.offset()).abs() < 1.0);

        harness.click(Role::Link, "回本地");
        wait_until(&mut harness, |h| h.app.viewport.offset() > 50.0);
        assert!(harness.app.viewport.offset() > 50.0);

        // 回到顶部后点击 TOC 条目（锚点链接）同样滚动到标题。
        harness
            .app
            .handle_link_click(LinkClick::Link("[[#开始]]".to_owned()));
        wait_until(&mut harness, |h| h.app.viewport.offset() < 1.0);
        click_visible_link(&mut harness, "本地标题");
        wait_until(&mut harness, |h| h.app.viewport.offset() > 50.0);
        assert!(harness.app.viewport.offset() > 50.0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn document_without_wikilinks_does_not_scan_its_directory() {
        let root = std::env::temp_dir().join(format!("aimio-nolink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let doc = root.join("doc.md");
        std::fs::write(&doc, "# 普通文档\n\n没有 WikiLink 的正文。\n").unwrap();
        let mut harness = Harness::with(
            Setup::new().size(1000, 700).motion(false),
            crate::boot::offscreen("preview", Some(doc.clone()), None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.settle();
        assert!(harness.app.units_ready);
        assert!(
            harness.app.wiki_links.cached_files().is_none(),
            "a document without wikilinks must not scan its directory"
        );
        assert!(harness.app.wiki_links.status.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn wikilink_file_table_is_cached_until_scan_epoch_changes() {
        let root = std::env::temp_dir().join(format!("aimio-wikicache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let doc = root.join("doc.md");
        std::fs::write(&doc, "[[newdoc]]\n").unwrap();
        // 不给 workspace：wiki_root = 文档所在目录，文件表走真实目录扫描而非侧栏扫描树。
        let mut harness = Harness::with(
            Setup::new().size(1000, 700).motion(false),
            crate::boot::offscreen("preview", Some(doc.clone()), None, false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        wait_until(&mut harness, |h| {
            h.app.units_ready && !h.app.wiki_links.status.is_empty()
        });
        let cached = harness
            .app
            .wiki_links
            .cached_files()
            .expect("file table cached");
        assert_eq!(cached.0, root);
        assert_eq!(
            harness.app.wiki_links.status.get("[[newdoc]]"),
            Some(&aimio_markdown::typeset::WikiLinkStatus::Missing)
        );

        // 解析代次变化（key 失效）但扫描代次未变：复用文件表，不重扫目录，
        // 因此新出现的文件要等下一次扫描代次变化才被文件表看见。
        std::fs::write(root.join("newdoc.md"), "# 新文档\n").unwrap();
        harness.app.units_generation += 1;
        harness.frame();
        assert_eq!(
            harness.app.wiki_links.status.get("[[newdoc]]"),
            Some(&aimio_markdown::typeset::WikiLinkStatus::Missing),
            "cached file table must be reused across parse stages"
        );

        // 扫描代次变化才重取文件表。
        harness.app.scan_epoch += 1;
        harness.frame();
        assert_eq!(
            harness.app.wiki_links.status.get("[[newdoc]]"),
            Some(&aimio_markdown::typeset::WikiLinkStatus::Resolved)
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
