//! 文内链接动作（Phase-6 W3）：任务勾选等长回写、`#slug` 标题锚点跳转、相对 `.md` 链接打开。

use std::collections::{HashMap, HashSet};
use std::path::Path;

use aimio_md::Heading;

use crate::app::App;
use crate::preview::md_view::LinkClick;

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
    fn toggle_task_at(&mut self, start: usize) {
        // 防抖期间编辑器与解析源偏移不一致：等同步落地后再点，避免改错位置。
        // 解析在途时预览仍显示旧 AST，旧偏移同样不能用于当前 source。
        if self.editor != self.source || !self.units_ready {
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
        self.editor = text.clone();
        self.dirty = self.editor != self.saved_text;
        self.source_dirty_at = None;
        self.apply_source(text);
    }

    /// `#slug` 标题锚点 / 相对路径 `.md`（可带 `#anchor`）链接。
    fn follow_document_link(&mut self, raw: &str) {
        let raw = raw.trim();
        if raw.is_empty() {
            return;
        }
        let (path_part, fragment) = match raw.split_once('#') {
            Some((path, anchor)) => (path, Some(anchor)),
            None => (raw, None),
        };
        let anchor = fragment.map(percent_decode).filter(|a| !a.is_empty());
        if path_part.is_empty() {
            if let Some(anchor) = anchor {
                self.jump_to_anchor(&anchor);
            }
            return;
        }
        let path_part = percent_decode(path_part);
        if !is_markdown_link(&path_part) {
            return;
        }
        let Some(current) = self.document_path.clone() else {
            return;
        };
        let base = current.parent().map(Path::to_path_buf).unwrap_or_default();
        let target = base.join(&path_part);
        if !target.is_file() {
            return;
        }
        if same_file(&target, &current) {
            if let Some(anchor) = anchor {
                self.jump_to_anchor(&anchor);
            }
            return;
        }
        self.open_document(target);
        // 有未保存改动时先弹确认（同步切换未发生）：确认后再打开时不带锚点，避免误跳。
        if self.unsaved.is_none() {
            self.pending_anchor = anchor;
        }
    }

    /// 按 GitHub 标题 slug 跳到对应大纲项（复用目录的平滑跳转）。
    pub(crate) fn jump_to_anchor(&mut self, anchor: &str) -> bool {
        let anchor = anchor.trim().trim_start_matches('#').to_lowercase();
        if anchor.is_empty() {
            return false;
        }
        let Some(index) = heading_slugs(&self.outline)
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

/// 大纲标题 → GitHub 风格 slug（小写、去标点、空白换 `-`、重复加 `-1`/`-2`…）。
pub(crate) fn heading_slugs(outline: &[Heading]) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut used: HashSet<String> = HashSet::new();
    let mut slugs = Vec::with_capacity(outline.len());
    for heading in outline {
        let base = github_slug(&heading.text);
        let mut suffix = *counts.get(&base).unwrap_or(&0);
        let mut candidate = if suffix == 0 {
            base.clone()
        } else {
            format!("{base}-{suffix}")
        };
        while used.contains(&candidate) {
            suffix += 1;
            candidate = format!("{base}-{suffix}");
        }
        counts.insert(base, suffix + 1);
        used.insert(candidate.clone());
        slugs.push(candidate);
    }
    slugs
}

fn github_slug(text: &str) -> String {
    let mut slug = String::new();
    for ch in text.trim().chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' {
            slug.extend(ch.to_lowercase());
        } else if ch.is_whitespace() {
            slug.push('-');
        }
    }
    slug
}

fn is_markdown_link(path: &str) -> bool {
    crate::workspace::is_markdown(Path::new(path))
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok();
            if let Some(value) = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use cpui_test::{Harness, Role, Setup};

    use super::*;
    use crate::preview::md_view::LinkClick;

    fn outline(titles: &[&str]) -> Vec<Heading> {
        titles
            .iter()
            .map(|title| Heading {
                depth: 1,
                text: (*title).to_owned(),
                range: 0..0,
            })
            .collect()
    }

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
        app.editor = app.source.clone();
        app.saved_text = app.source.clone();
        app.units_ready = false;
        app.handle_link_click(LinkClick::Task { start: 0 });
        assert_eq!(app.source, "[ ] item");
    }

    #[test]
    fn slugs_follow_github_rules_and_dedupe() {
        let slugs = heading_slugs(&outline(&[
            "Hello, World!",
            "中文 标题",
            "Hello, World!",
            "A  B",
            "snake_case-name",
        ]));
        assert_eq!(
            slugs,
            vec![
                "hello-world",
                "中文-标题",
                "hello-world-1",
                "a--b",
                "snake_case-name"
            ]
        );
        assert_eq!(percent_decode("%E4%B8%AD%E6%96%87"), "中文");
    }

    #[test]
    fn task_toggle_rewrites_source_in_place_and_marks_dirty() {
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
        let deadline = Instant::now() + Duration::from_secs(5);
        while harness.find(Role::Label, "待办一项").is_none() {
            assert!(Instant::now() < deadline, "文档未落地");
            harness.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        let label = aimio_i18n::t!("preview-task-toggle", text = "待办一项".to_owned());
        harness.click(Role::CheckBox, &label);
        harness.settle();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !harness.app.units_ready {
            assert!(Instant::now() < deadline, "重解析未落地");
            harness.frame();
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(
            harness.app.source,
            "# 任务\n\n- [x] 待办一项\n- [x] 已完成项\n"
        );
        assert_eq!(harness.app.editor, harness.app.source);
        assert!(harness.app.dirty);
        assert_eq!(harness.app.saved_text, markdown);
        let doc = harness.app.source_doc.as_ref().expect("doc");
        let checked = doc
            .blocks()
            .iter()
            .flat_map(|block| block.children())
            .filter_map(|item| match item.kind() {
                aimio_md::NodeKind::ListItem { checked, .. } => Some(*checked),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(checked, vec![Some(true), Some(true)]);

        // 再点已完成项：回写为 `[ ]`。
        let done_label = aimio_i18n::t!("preview-task-toggle", text = "已完成项".to_owned());
        harness.click(Role::CheckBox, &done_label);
        harness.settle();
        assert!(harness.app.source.contains("- [ ] 已完成项"));
        assert!(harness.app.source.contains("- [x] 待办一项"));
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
        let deadline = Instant::now() + Duration::from_secs(5);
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
        harness.settle();
        let deadline = Instant::now() + Duration::from_secs(5);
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
}
