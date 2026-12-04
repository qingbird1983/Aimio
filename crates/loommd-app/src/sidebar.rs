//! 侧栏：工作区文件夹树、顶部按钮（收起 / 添加文件夹）、底部设置入口。
//!
//! 几何按 Quiet 基准（standards/10 §2 视觉真源）：宽 280、树行高 30、圆角 9、每级缩进 14、
//! 图标 18px、文字 13px；颜色一律走 gpui-kit 语义 token（`sidebar` / `sidebar_accent` /
//! `sidebar_foreground`），不写裸 hex。

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gpui_kit::actions;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName,
    button::{Button, ButtonVariants as _},
    h_flex,
    list::ListItem,
    tree::{TreeEntry, TreeEvent, TreeItem, tree},
    v_flex,
};
use gpui_kit::gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, PathPromptOptions, SharedString,
    Styled as _, Window, div, px,
};
use loommd_i18n::{Text, tr};

use crate::app::{App, MainView};
use crate::workspace::{self, Entry, Kind};

actions!([AddFolder, ToggleSidebar]);

/// 侧栏宽度（Quiet 基准：默认 280）。
pub(crate) const SIDEBAR_WIDTH: f32 = 280.;
/// 窗口窄于这个宽度时自动隐藏侧栏（Quiet：文档区保底 480 + 侧栏 280）。
const SIDEBAR_HIDE_BELOW: f32 = 760.;

/// 树行几何。
const ROW_HEIGHT: f32 = 30.;
const ROW_RADIUS: f32 = 9.;
const INDENT: f32 = 14.;
const ROW_ICON: f32 = 18.;

/// 节点 id 的种类前缀：树节点 id 必须唯一且能还原回路径。
const DIRECTORY_PREFIX: &str = "d:";
const FILE_PREFIX: &str = "f:";

fn node_id(kind: Kind, path: &Path) -> SharedString {
    let prefix = match kind {
        Kind::Directory => DIRECTORY_PREFIX,
        Kind::File => FILE_PREFIX,
    };
    SharedString::from(format!("{prefix}{}", path.display()))
}

fn path_of(id: &str) -> Option<&Path> {
    id.get(2..).map(Path::new)
}

fn is_file(id: &str) -> bool {
    id.starts_with(FILE_PREFIX)
}

fn to_item(entry: &Entry, expanded: &HashSet<PathBuf>) -> TreeItem {
    let item = TreeItem::new(node_id(entry.kind, &entry.path), entry.name.clone());
    match entry.kind {
        Kind::Directory => item
            .children(entry.children.iter().map(|child| to_item(child, expanded)))
            .expanded(expanded.contains(&entry.path)),
        Kind::File => item,
    }
}

/// 一个工作区在树里的顶层节点（目录名 + 扫描结果）。
fn workspace_item(root: &Path, entries: &[Entry], expanded: &HashSet<PathBuf>) -> TreeItem {
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string());
    TreeItem::new(node_id(Kind::Directory, root), name)
        .children(entries.iter().map(|entry| to_item(entry, expanded)))
        .expanded(expanded.contains(root))
}

impl App {
    /// 在后台扫描全部工作区并重建树；序号对不上的结果丢弃（期间又加了文件夹）。
    pub(crate) fn rescan_workspaces(&mut self, cx: &mut Context<Self>) {
        self.scan_generation += 1;
        let generation = self.scan_generation;
        let roots = self.workspaces.clone();
        cx.spawn(async move |this, cx| {
            let scanned = cx
                .background_executor()
                .spawn(async move {
                    roots
                        .into_iter()
                        .map(|root| {
                            let entries = workspace::scan(&root);
                            (root, entries)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            this.update(cx, |this, cx| {
                if this.scan_generation != generation {
                    return;
                }
                this.scanned = scanned;
                this.rebuild_tree(cx);
                // 扫描结果里可能就有当前文档：展开并高亮它。
                this.reveal_document(cx);
            })
            .ok();
        })
        .detach();
    }

    /// 按缓存的扫描结果与展开集合重建树（不碰磁盘）。
    fn rebuild_tree(&mut self, cx: &mut Context<Self>) {
        let items: Vec<TreeItem> = self
            .scanned
            .iter()
            .map(|(root, entries)| workspace_item(root, entries, &self.expanded))
            .collect();
        self.tree_state
            .update(cx, |state, cx| state.set_items(items, cx));
    }

    /// 让当前文档在树里可见并选中：展开它的各级祖先目录。
    pub(crate) fn reveal_document(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.document_path.clone() else {
            return;
        };
        for ancestor in path.ancestors().skip(1) {
            self.expanded.insert(ancestor.to_path_buf());
        }
        self.rebuild_tree(cx);
        let id = node_id(Kind::File, &path);
        self.tree_state.update(cx, |state, cx| {
            if let Some(index) = state.index_of(&id) {
                state.set_selected_index(Some(index), cx);
            }
        });
    }

    /// 记录树的展开 / 收起，重建时才能保持原样。
    pub(crate) fn on_tree_event(&mut self, event: &TreeEvent, cx: &mut Context<Self>) {
        let (id, expand) = match event {
            TreeEvent::Expanded(id) => (id, true),
            TreeEvent::Collapsed(id) => (id, false),
        };
        let Some(path) = path_of(id) else {
            return;
        };
        if expand {
            self.expanded.insert(path.to_path_buf());
        } else {
            self.expanded.remove(path);
        }
        // 树把选中态挪到了刚点的行上；下一帧拉回当前文档（此刻 TreeState 仍在更新中，
        // 不能同步再动它）。
        cx.spawn(async move |this, cx| {
            this.update(cx, |this, cx| this.highlight_current(cx)).ok();
        })
        .detach();
    }

    /// 把树的高亮拉回当前文档（点过别的行、或取消切换之后）。
    pub(crate) fn highlight_current(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.document_path.as_deref() else {
            return;
        };
        let id = node_id(Kind::File, path);
        self.tree_state.update(cx, |state, cx| {
            if let Some(index) = state.index_of(&id) {
                state.set_selected_index(Some(index), cx);
            }
        });
    }

    /// 弹出文件夹选择器，选中的目录加入工作区。
    pub(crate) fn add_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr(self.locale, Text::AddFolderPrompt).into()),
        });
        let view = cx.entity();
        cx.spawn_in(window, async move |_, window| {
            // 三层 Result：接收失败 → 平台错误 → 用户取消（None）。
            let paths = receiver.await.ok()?.ok()??;
            let directory = paths.into_iter().next()?;
            window
                .update(|_, cx| {
                    view.update(cx, |this, cx| this.add_workspace_path(directory, cx));
                })
                .ok()
        })
        .detach();
    }

    /// 把一个目录加入工作区并写回配置；已存在时什么都不做。
    pub(crate) fn add_workspace_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let path = workspace::native(&path);
        if !self.config.add_workspace(&path.display().to_string()) {
            return;
        }
        self.save_config(cx);
        self.sync_workspace_mirror();
        self.workspaces = self
            .config
            .workspaces
            .iter()
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        self.expanded.insert(path);
        self.rescan_workspaces(cx);
        cx.notify();
    }

    /// 侧栏当前是否显示：用户没收起，且窗口不是窄到放不下。
    pub(crate) fn sidebar_visible(&self, window: &Window) -> bool {
        self.sidebar_open && window.viewport_size().width >= px(SIDEBAR_HIDE_BELOW)
    }

    pub(crate) fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let view = cx.entity();
        let current = self
            .document_path
            .as_deref()
            .map(|path| node_id(Kind::File, path));
        v_flex()
            .w(px(SIDEBAR_WIDTH))
            .flex_none()
            .h_full()
            .bg(cx.theme().sidebar)
            .text_color(cx.theme().sidebar_foreground)
            .child(
                h_flex()
                    .h(px(48.))
                    .px(px(14.))
                    .items_center()
                    .gap(px(2.))
                    .child(
                        Button::new("toggle-sidebar")
                            .ghost()
                            .icon(IconName::PanelLeft)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sidebar_open = !this.sidebar_open;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("add-folder")
                            .ghost()
                            .icon(IconName::Folder)
                            .tooltip(tr(locale, Text::AddFolder))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.add_workspace(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px(px(14.))
                    .child(if self.scanned.is_empty() {
                        self.sidebar_empty(locale, cx).into_any_element()
                    } else {
                        tree(
                            &self.tree_state,
                            move |index, entry, _selected, _window, cx| {
                                view.update(cx, |this, cx| {
                                    this.render_tree_row(index, entry, &current, cx)
                                })
                            },
                        )
                        .into_any_element()
                    }),
            )
            // 设置入口放侧栏底部：同一动作只放一处（顶栏不重复）。
            .child(
                div().px(px(14.)).pb(px(10.)).child(
                    ListItem::new("open-settings")
                        .h(px(ROW_HEIGHT))
                        .rounded(px(ROW_RADIUS))
                        .child(
                            h_flex()
                                .h_full()
                                .items_center()
                                .gap(px(9.))
                                .pl(px(6.))
                                .child(Icon::new(IconName::Settings).size(px(ROW_ICON)))
                                .child(div().text_size(px(13.)).child(tr(locale, Text::Settings))),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.main_view = MainView::Settings;
                            cx.notify();
                        })),
                ),
            )
            .into_any_element()
    }

    /// 侧栏空态：告诉用户下一步做什么（standards/10 §4）。
    fn sidebar_empty(
        &self,
        locale: loommd_i18n::Locale,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        v_flex()
            .gap_1()
            .px(px(6.))
            .pt(px(8.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(gpui_kit::gpui::FontWeight::SEMIBOLD)
                    .child(tr(locale, Text::SidebarEmptyTitle)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(tr(locale, Text::SidebarEmptyHint)),
            )
    }

    /// 一行树节点：目录 / 文件图标 + 名称；文件点击即切换文档。
    fn render_tree_row(
        &self,
        index: usize,
        entry: &TreeEntry,
        current: &Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> ListItem {
        let item = entry.item();
        let id = item.id.clone();
        let file = is_file(&id);
        let selected = current.as_ref() == Some(&id);
        let icon = if !file && entry.is_expanded() {
            IconName::FolderOpen
        } else if !file {
            IconName::Folder
        } else {
            IconName::FileText
        };
        ListItem::new(index)
            .h(px(ROW_HEIGHT))
            .rounded(px(ROW_RADIUS))
            .selected(selected)
            .child(
                h_flex()
                    .h_full()
                    .items_center()
                    .gap(px(9.))
                    .pl(px(6. + INDENT * entry.depth() as f32))
                    .child(Icon::new(icon).size(px(ROW_ICON)))
                    .child(
                        div()
                            .text_size(px(13.))
                            .truncate()
                            .child(item.label.clone()),
                    ),
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                // 目录的展开 / 收起由 Tree 自己处理；只有文件才切换文档。
                if file && let Some(path) = path_of(&id) {
                    this.open_document(path.to_path_buf(), window, cx);
                }
            }))
    }
}
