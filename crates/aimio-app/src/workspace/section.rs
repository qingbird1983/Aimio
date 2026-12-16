//! 侧栏顶级分组：本轮启用主页与资料库；后续分组在同一注册表扩展。

use aimio_i18n::t;
use cpui::IconName;

use crate::app::{ActiveSurface, App, MainView};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) enum SectionId {
    #[default]
    Library,
    Home,
}

impl SectionId {
    pub(crate) fn title(self) -> &'static str {
        match self {
            SectionId::Home => t!("sidebar-section-home"),
            SectionId::Library => t!("sidebar-section-library"),
        }
    }

    pub(crate) fn icon(self) -> IconName {
        match self {
            SectionId::Home => IconName::Home,
            SectionId::Library => IconName::FolderOpen,
        }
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
        if self.library_overview {
            return ActiveSurface::LibraryOverview;
        }
        ActiveSurface::LibraryContent
    }

    /// 切到主页分组(不破坏资料库内容状态)。
    pub(crate) fn enter_home(&mut self) {
        self.active_section = SectionId::Home;
        crate::gallery::transition::cancel_all(self);
    }

    /// 切到资料库概览占位(点击资料库分组头):展开资料库、进入概览,不动内容层状态。
    pub(crate) fn enter_library_overview(&mut self) {
        self.active_section = SectionId::Library;
        self.library_overview = true;
        self.library_expanded = true;
        crate::gallery::transition::cancel_all(self);
    }

    /// 进入资料库内容层(打开文档/宫格、点击资料库条目、主页最近打开)。
    pub(crate) fn enter_library_content(&mut self) {
        self.active_section = SectionId::Library;
        self.library_overview = false;
    }

    /// 进设置页并记住原主视图(设置页覆盖主区,侧栏隐藏)。
    pub(crate) fn open_settings(&mut self) {
        if self.main_view != MainView::Settings {
            self.settings_return = self.main_view;
            self.main_view = MainView::Settings;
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

    /// 切换设置页(侧栏底部设置入口 / 快捷键)。
    pub(crate) fn toggle_settings(&mut self) {
        if self.main_view == MainView::Settings {
            self.close_settings();
        } else {
            self.open_settings();
        }
    }
}
