//! 侧栏顶级分组：纯数据枚举在 `aimio-workspace::sidebar`；这里保留 UI 映射与 App 编排。

use aimio_i18n::t;
use cpui::IconName;

use crate::app::{ActiveSurface, App, MainView};

pub(crate) use aimio_workspace::SectionId;

pub(crate) fn title(id: SectionId) -> &'static str {
    match id {
        SectionId::Home => t!("sidebar-section-home"),
        SectionId::Library => t!("sidebar-section-library"),
    }
}

pub(crate) fn icon(id: SectionId) -> IconName {
    match id {
        SectionId::Home => IconName::Home,
        SectionId::Library => IconName::FolderOpen,
    }
}

impl App {
    /// 当前右栏表面:设置页覆盖层 > 主页 > 资料库概览 > 资料库内容。
    pub(crate) fn active_surface(&self) -> ActiveSurface {
        if self.main_view == MainView::Settings {
            return ActiveSurface::Settings;
        }
        if self.active_section == SectionId::Home {
            return ActiveSurface::Home;
        }
        if self.library_roots {
            return ActiveSurface::LibraryRoots;
        }
        ActiveSurface::LibraryContent
    }

    /// 进入工作区详情页的左栏模式（左栏只显示该工作区文件树）。
    pub(crate) fn enter_workspace_detail(&mut self, root: std::path::PathBuf) {
        self.workspace_detail = Some(root.clone());
        self.sidebar_selected = Some(root.clone());
        self.active_workspace = Some(root);
    }

    /// 退出工作区详情页的左栏模式，恢复主页/资料库分区侧栏。
    pub(crate) fn leave_workspace_detail(&mut self) {
        self.workspace_detail = None;
    }

    /// 切到主页分组(不破坏资料库内容状态;转场由调用方的 press/start 驱动)。
    pub(crate) fn enter_home(&mut self) {
        self.active_section = SectionId::Home;
        self.leave_workspace_detail();
        // 目录跟随动画挂在 App 上跨帧存在,离开文档表面后 cpui 动画条目会被
        // prune——带着残留状态切回来会瞬跳过期目标(审计 33·9)。
        self.outline_follow = None;
        self.rich_editor.blur();
    }

    /// 切到资料库根视图(点击资料库分组头):右栏显示工作区文件夹卡片宫格/列表
    /// (Q-187);不改展开状态,不动内容层状态。
    pub(crate) fn enter_library_roots(&mut self) {
        if self.workspace_detail.take().is_some() {
            self.sidebar_selected = None;
        }
        self.active_section = SectionId::Library;
        self.library_roots = true;
        // 根视图与工作区宫格共用 gallery_scroll:进入/返回根视图时滚动复位。
        self.gallery_scroll_reset = true;
        self.outline_follow = None;
        self.rich_editor.blur();
    }

    /// 进入资料库内容层(打开文档/宫格、点击资料库条目、主页最近打开)。
    pub(crate) fn enter_library_content(&mut self) {
        self.active_section = SectionId::Library;
        self.library_roots = false;
    }

    /// 进设置页并记住原主视图(设置页覆盖主区,侧栏隐藏)。
    pub(crate) fn open_settings(&mut self) {
        if self.main_view != MainView::Settings {
            self.settings_return = self.main_view;
            self.settings_nav_width = crate::workspace::sidebar::clamp_width(self.sidebar_width);
            self.main_view = MainView::Settings;
            self.storage.usage = None;
            self.outline_follow = None;
            self.rich_editor.blur();
        }
    }

    /// 离开设置页,回到进入前的主视图/分组表面。
    pub(crate) fn close_settings(&mut self) {
        if self.main_view == MainView::Settings {
            self.main_view = self.settings_return;
            if self.main_view == MainView::Settings {
                self.main_view = MainView::Document;
            }
        }
    }
}
