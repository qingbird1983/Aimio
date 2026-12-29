//! 页面导航历史：左上「主页 / 后退 / 前进」按钮共用。
//!
//! 页面 = 右栏表面快照（主页 / 资料库根视图 / 宫格目录（含是否工作区详情侧栏）/ 文档（含详情侧栏））。
//! 每帧末尾按当前状态自动记录（无需在每个导航入口埋点）；后退/前进恢复页面，
//! 若目标文档切换撞上未保存确认，待确认落地后再移动历史游标（取消则放弃）。

use std::path::PathBuf;

use crate::app::{ActiveSurface, App, MainView};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NavPage {
    Home,
    LibraryRoots,
    Gallery {
        dir: PathBuf,
        detail: Option<PathBuf>,
    },
    Document {
        path: PathBuf,
        detail: Option<PathBuf>,
    },
    Empty,
}

#[derive(Default)]
pub(crate) struct History {
    entries: Vec<NavPage>,
    index: usize,
    /// 后退/前进待落地的目标下标（未保存确认挂起期间保留）。
    pending: Option<usize>,
}

/// 历史条目上限：长会话重度导航数月也不无限增长；超限从头成批丢弃（审计 41）。
const MAX_ENTRIES: usize = 256;

impl History {
    pub(crate) fn observe(&mut self, page: NavPage, unsaved_pending: bool) {
        if let Some(target) = self.pending.take() {
            if self.entries.get(target) == Some(&page) {
                self.index = target;
                return;
            }
            if unsaved_pending {
                self.pending = Some(target);
                return;
            }
        }
        if self.entries.get(self.index) == Some(&page) {
            return;
        }
        self.entries.truncate(self.index + 1);
        self.entries.push(page);
        self.index = self.entries.len() - 1;
        if self.entries.len() > MAX_ENTRIES {
            let dropped = self.entries.len() - MAX_ENTRIES;
            self.entries.drain(..dropped);
            self.index -= dropped;
            // pending 不在此路径：observe 开头已 take，仅保险平移防未来改动破坏游标。
            if let Some(pending) = self.pending.as_mut() {
                *pending = pending.saturating_sub(dropped);
            }
        }
    }

    pub(crate) fn can_back(&self) -> bool {
        self.pending.is_none() && self.index > 0
    }

    pub(crate) fn can_forward(&self) -> bool {
        self.pending.is_none() && self.index + 1 < self.entries.len()
    }

    fn target(&self, forward: bool) -> Option<NavPage> {
        let index = if forward {
            self.can_forward().then_some(self.index + 1)?
        } else {
            self.can_back().then_some(self.index - 1)?
        };
        Some(self.entries[index].clone())
    }
}

impl App {
    /// 当前页面（设置页不参与历史：设置页不显示左上导航且由其返回入口回到原页）。
    pub(crate) fn current_nav_page(&self) -> NavPage {
        match self.active_surface() {
            ActiveSurface::Home => NavPage::Home,
            ActiveSurface::LibraryRoots => NavPage::LibraryRoots,
            ActiveSurface::LibraryContent => match self.main_view {
                MainView::Gallery => match self.gallery_stack.last() {
                    Some(dir) => NavPage::Gallery {
                        dir: dir.clone(),
                        detail: self.workspace_detail.clone(),
                    },
                    None => NavPage::LibraryRoots,
                },
                MainView::Document => match &self.document_path {
                    Some(path) => NavPage::Document {
                        path: path.clone(),
                        detail: self.workspace_detail.clone(),
                    },
                    None => NavPage::Empty,
                },
                MainView::Settings => NavPage::Home,
            },
            ActiveSurface::Settings => NavPage::Home,
        }
    }

    pub(crate) fn sync_nav_history(&mut self) {
        if self.main_view == MainView::Settings {
            return;
        }
        let page = self.current_nav_page();
        self.history.observe(page, self.unsaved.is_some());
    }

    pub(crate) fn can_nav_back(&self) -> bool {
        self.history.can_back()
    }

    pub(crate) fn can_nav_forward(&self) -> bool {
        self.history.can_forward()
    }

    pub(crate) fn nav_back(&mut self) -> bool {
        let Some(page) = self.history.target(false) else {
            return false;
        };
        let Some(index) = self.history.index.checked_sub(1) else {
            return false;
        };
        self.history.pending = Some(index);
        self.restore_nav_page(page);
        self.sync_nav_history();
        true
    }

    pub(crate) fn nav_forward(&mut self) -> bool {
        let Some(page) = self.history.target(true) else {
            return false;
        };
        let index = self.history.index + 1;
        self.history.pending = Some(index);
        self.restore_nav_page(page);
        self.sync_nav_history();
        true
    }

    fn restore_nav_page(&mut self, page: NavPage) {
        if self.main_view == MainView::Settings {
            self.close_settings();
        }
        match page {
            NavPage::Home => self.enter_home(),
            NavPage::LibraryRoots => {
                self.enter_library_roots();
                self.main_view = MainView::Gallery;
            }
            NavPage::Gallery { dir, detail } => {
                crate::gallery::open(self, dir);
                if let Some(root) = detail {
                    self.enter_workspace_detail(root);
                } else {
                    self.leave_workspace_detail();
                }
            }
            NavPage::Document { path, detail } => {
                if let Some(root) = detail {
                    self.enter_workspace_detail(root);
                } else {
                    self.leave_workspace_detail();
                }
                self.open_document(path);
            }
            NavPage::Empty => {
                self.leave_workspace_detail();
                self.enter_library_content();
                self.main_view = MainView::Document;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{History, MAX_ENTRIES, NavPage};

    /// 历史上限（审计 41）：超限从头成批丢弃，游标指向最新页，回退仍可用。
    #[test]
    fn history_caps_entries_and_keeps_cursor() {
        let mut history = History::default();
        let page = |i: usize| NavPage::Document {
            path: PathBuf::from(format!("p{i}.md")),
            detail: None,
        };
        for i in 0..MAX_ENTRIES + 20 {
            history.observe(page(i), false);
        }
        assert_eq!(history.entries.len(), MAX_ENTRIES, "entries stay capped");
        assert_eq!(history.index, MAX_ENTRIES - 1, "cursor on the newest page");
        assert!(history.can_back() && !history.can_forward());
        // 最旧条目已被丢弃：第一条是第 20 页。
        assert_eq!(history.entries.first(), Some(&page(20)));
        // 回退后新导航：截尾 + 平移后游标仍指向尾部。
        let target = history.target(false).expect("can go back");
        assert_eq!(target, page(MAX_ENTRIES + 18));
    }

    use cpui_test::{Harness, Role, Setup};

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "aimio-history-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("sub")).expect("temp dir");
        std::fs::write(root.join("a.md"), "# A\n").expect("write");
        std::fs::write(root.join("sub/b.md"), "# B\n").expect("write");
        root
    }

    fn open_home(root: &std::path::Path) -> Harness<crate::app::App> {
        let mut harness = Harness::with(
            Setup::new()
                .size(1200, 800)
                .fonts(crate::preview::fonts::document_fonts()),
            crate::boot::offscreen("home", None, Some(root.to_path_buf()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness
    }

    #[test]
    fn left_nav_buttons_stay_visible_and_home_lives_in_top_bar() {
        let root = temp_root("buttons");
        let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
        let mut harness = open_home(&root);
        // 左上固定按钮组常显示：回到主页 / 后退 / 前进；侧栏不再有主页行。
        harness.get(Role::Button, "回到主页");
        harness.get(Role::Button, "后退");
        harness.get(Role::Button, "前进");
        assert!(harness.find(Role::TreeItem, "主页").is_none());

        // 初始无历史：后退/前进点击无效，仍停主页。
        harness.click(Role::Button, "后退");
        harness.settle();
        harness.get(Role::Label, "Aimio");
        harness.click(Role::Button, "前进");
        harness.settle();
        harness.get(Role::Label, "Aimio");

        // 切到资料库根视图：后退回主页，前进回根视图。
        harness.click(Role::TreeItem, "资料库");
        harness.settle();
        harness.get(Role::Button, &root_name);
        harness.click(Role::Button, "后退");
        harness.settle();
        harness.get(Role::Label, "Aimio");
        harness.click(Role::Button, "前进");
        harness.settle();
        harness.get(Role::Button, &root_name);
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn history_tracks_workspace_detail_gallery_and_document() {
        let root = temp_root("pages");
        let root_name = root.file_name().unwrap().to_string_lossy().into_owned();
        let mut harness = open_home(&root);
        // 主页 → 资料库根视图 → 点工作区卡片进入详情页。
        harness.click(Role::TreeItem, "资料库");
        harness.settle();
        harness.click(Role::Button, &root_name);
        harness.settle();
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.get(Role::Button, "sub");
        // 进入子目录宫格。
        harness.click(Role::Button, "sub");
        harness.settle();
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        harness.get(Role::Button, "b");
        // 打开文档。
        harness.click(Role::Button, "b");
        harness.settle();
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        assert!(
            harness
                .all(Role::Label)
                .iter()
                .any(|element| element.name() == Some("b.md"))
        );
        // 后退：文档 → 子目录宫格 → 工作区根宫格；前进回到子目录宫格。
        harness.click(Role::Button, "后退");
        harness.settle();
        harness.get(Role::Button, "b");
        assert!(
            harness
                .all(Role::Label)
                .iter()
                .all(|element| element.name() != Some("b.md") || element.rect().x < 290.),
            "back from the document returns to the subdirectory gallery"
        );
        harness.click(Role::Button, "后退");
        harness.settle();
        harness.get(Role::Button, "sub");
        harness.click(Role::Button, "前进");
        harness.settle();
        harness.get(Role::Button, "b");
        // 再前进回文档：同路径短路也必须切回文档视图（不能停在上一个宫格）。
        harness.click(Role::Button, "前进");
        harness.settle();
        assert!(
            harness.find(Role::Button, "b").is_none(),
            "forward returns to the document view"
        );
        assert!(
            harness
                .all(Role::Label)
                .iter()
                .any(|element| element.name() == Some("b.md") && element.rect().x > 290.)
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn settings_page_hides_left_buttons_and_is_skipped_by_history() {
        let root = temp_root("settings");
        let mut harness = open_home(&root);
        harness.click(Role::TreeItem, "资料库");
        harness.settle();
        // 从资料库根视图进设置：主页/后退/前进不显示，侧栏开关保留。
        let settings_label = aimio_i18n::tr("workspace-settings");
        harness.click(Role::Link, settings_label);
        harness.settle();
        harness.get(Role::Button, "收起 / 展开侧栏 (Ctrl+])");
        assert!(harness.find(Role::Button, "回到主页").is_none());
        assert!(harness.find(Role::Button, "后退").is_none());
        assert!(harness.find(Role::Button, "前进").is_none());
        // 设置返回原页；后退按历史回主页（设置不入历史）。
        harness.click(Role::Link, aimio_i18n::tr("settings-back"));
        harness.settle();
        harness.get(Role::Button, "回到主页");
        harness.click(Role::Button, "后退");
        harness.settle();
        harness.get(Role::Label, "Aimio");
        std::fs::remove_dir_all(&root).ok();
    }
}
