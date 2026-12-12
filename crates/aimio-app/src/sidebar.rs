//! 侧栏：自绘文件夹树、顶部按钮（添加文件夹 / 收起）、底部设置入口。
//!
//! 几何按 Quiet 基准（standards/10 §2 视觉真源）：宽 280、树行 30、圆角 9、每级缩进 14、
//! 图标 18px、文字 13px；颜色一律走 gpui-kit 主题派生，唯一例外是侧栏底色取 Quiet 基准
//! `#EFF0F1`（见 `rail_base`：主题自带 token 太浅，不透明度调节会看不出差别）。
//!
//! 为什么自绘而不用 gpui-kit `tree`：`tree()` 的 `render_item` 签名限定返回 `ListItem`、
//! 组件内部强制 `.selected(...)` 覆盖选中样式，且展开收起是**直接增删行**（没有高度过渡）——
//! 三条都挡住「相邻高亮间隙 2px」「折叠展开动效」「图标两态」这三项要求。
//!
//! 高亮与行距：行高 30、高亮块 28（上下各留 1px）→ 相邻两个高亮之间正好 2px。

use std::path::{Path, PathBuf};
use std::time::Duration;

use aimio_i18n::{Text, tr};
use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::actions;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, ThemeMode, h_flex, v_flex};
use gpui_kit::gpui::{
    Animation, AnimationExt as _, AnyElement, App as GpuiApp, Context, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _,
    PathPromptOptions, SharedString, Styled as _, Window, div, ease_in_out, px,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::App;
use crate::file_icons::{RowIcon, file_icon};
use crate::menu::MenuTarget;
use crate::panes::MainView;
use crate::rail::{RAIL_PAD, RAIL_TOP_HEIGHT, rail_colors, rail_panel};
use crate::title_bar::icon;
use crate::workspace::{self, Entry, Kind};

actions!([AddFolder, ToggleSidebar]);

/// 树行几何。
pub(crate) const ROW_HEIGHT: f32 = 30.;
pub(crate) const HIGHLIGHT_HEIGHT: f32 = 28.;
pub(crate) const ROW_RADIUS: f32 = 9.;
pub(crate) const INDENT: f32 = 14.;
pub(crate) const ROW_ICON: f32 = 18.;
pub(crate) const ROW_TEXT: f32 = crate::typography::TEXT;
pub(crate) const RAIL_INSET: f32 = 10.;

/// 折叠 / 展开过渡时长，以及侧栏整体收缩的过渡时长。
pub(crate) const FOLD_MOTION: Duration = Duration::from_millis(200);

/// 文字与图标的四级明暗：ink > ink-2 > muted > subtle。
pub(crate) fn ink(cx: &GpuiApp) -> Hsla {
    cx.theme().foreground
}
pub(crate) fn ink2(cx: &GpuiApp) -> Hsla {
    cx.theme().foreground.alpha(0.8)
}
pub(crate) fn muted(cx: &GpuiApp) -> Hsla {
    cx.theme().muted_foreground
}

/// 悬停与选中的填充：Quiet 是黑 4.5% / 7.2%，暗色下换成白 6% / 10%。
pub(crate) fn hover_fills(cx: &GpuiApp) -> (Hsla, Hsla) {
    let ink = cx.theme().foreground;
    match cx.theme().mode {
        ThemeMode::Dark => (ink.alpha(0.06), ink.alpha(0.10)),
        _ => (ink.alpha(0.045), ink.alpha(0.072)),
    }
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
                this.gallery.invalidate();
                // 扫描结果里可能就有当前文档：展开它的各级祖先目录。
                this.reveal_document();
                // 快照主动抓取（ADR-0013）：扫描一落地就把整棵树的文档交给后台
                // 并行队列，不等用户进目录；未变更的由 worker 按内容哈希跳过。
                crate::thumb_shot::enqueue_workspace(&this.scanned, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 展开当前文档的各级祖先目录，让它在树里可见（自绘高亮按 `document_path` 判定）。
    pub(crate) fn reveal_document(&mut self) {
        let Some(path) = self.document_path.clone() else {
            return;
        };
        for ancestor in path.ancestors().skip(1) {
            self.expanded.insert(ancestor.to_path_buf());
        }
    }

    /// 展开 / 收起一个目录：收起时保留子行把高度过渡播完，再停止渲染。
    pub(crate) fn toggle_directory(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.expanded.remove(&path) {
            self.collapsing.insert(path.clone());
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FOLD_MOTION).await;
                this.update(cx, |this, cx| {
                    this.collapsing.remove(&path);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        } else {
            self.collapsing.remove(&path);
            self.expanded.insert(path);
        }
        cx.notify();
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

    pub(crate) fn render_sidebar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.sidebar_visible(window);
        let motion = self.rail_motion(window);
        let width = self.rail_width();
        let alpha = self.config.rail_alpha();
        let (bg, border) = rail_colors(cx, alpha);
        let (hover, _) = hover_fills(cx);
        let locale = self.locale;

        // 面板（弹簧 + 底色 + 右边框）与设置页左栏共用 `rail_panel`：
        // 「隐藏」只有一种表达（宽度收到 0，元素仍在），两页因此不会各长一套动效。
        rail_panel(
            "rail",
            open,
            motion,
            width,
            bg,
            border,
            // 内层固定宽度：外层收缩时内容不跟着压扁。
            v_flex()
                .w(px(width))
                .h_full()
                .relative()
                .text_color(ink2(cx))
                .child(
                    h_flex()
                        .h(px(RAIL_TOP_HEIGHT))
                        .px(px(RAIL_PAD))
                        .items_center()
                        .justify_end()
                        .gap(px(3.))
                        .child(icon_button(
                            "add-folder",
                            IconName::FolderPlus,
                            hover,
                            crate::toolbar_button::Hint::new(tr(locale, Text::AddFolder))
                                .keys(self.shortcut("add_folder")),
                            cx,
                            |this, window, cx| this.add_workspace(window, cx),
                        ))
                        .child(icon_button(
                            "toggle-rail",
                            IconName::PanelLeft,
                            hover,
                            crate::toolbar_button::Hint::new(tr(locale, Text::ToggleSidebar))
                                .keys(self.shortcut("toggle_sidebar")),
                            cx,
                            |this, _, cx| {
                                this.sidebar_open = false;
                                cx.notify();
                            },
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .px(px(RAIL_PAD))
                        .child(if self.scanned.is_empty() {
                            self.sidebar_empty(locale, cx).into_any_element()
                        } else {
                            v_flex()
                                .children(self.scanned.iter().enumerate().map(
                                    |(index, (root, entries))| {
                                        self.render_workspace(root, entries, index, cx)
                                    },
                                ))
                                .into_any_element()
                        }),
                )
                // 设置入口放侧栏底部：同一动作只放一处（顶栏不重复）。
                .child(div().px(px(RAIL_PAD)).pb(px(10.)).child(self.render_row(
                    "open-settings",
                    IconName::Settings.into(),
                    tr(locale, Text::Settings).into(),
                    0,
                    false,
                    false,
                    None,
                    cx,
                    |this, _, cx| {
                        this.main_view = MainView::Settings;
                        cx.notify();
                    },
                )))
                .into_any_element(),
        )
    }

    /// 一个工作区：标题行（带两态箭头）+ 可折叠的子树。
    fn render_workspace(
        &self,
        root: &Path,
        entries: &[Entry],
        index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = root
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .unwrap_or_else(|| root.display().to_string());
        let open = self.expanded.contains(root);
        let collapsing = self.collapsing.contains(root);
        let root_path = root.to_path_buf();
        let height =
            workspace::visible_rows(entries, &self.expanded, &self.collapsing) as f32 * ROW_HEIGHT;
        let (hover, active) = hover_fills(cx);
        let selected = self.main_view == MainView::Gallery
            && self.gallery.stack.len() == 1
            && self.gallery.stack.first().map(|path| path.as_path()) == Some(root);
        let fold_root = root_path.clone();
        let root_menu = MenuTarget::Workspace(root_path.clone());
        let hover_key = format!("ws-{index}");
        let menu_key = SharedString::from(hover_key.clone());
        let new_key = SharedString::from(format!("{hover_key}-new"));
        let rail = self.rail_width();
        let plus_edge = rail - 34.;
        let dots_edge = rail - 68.;
        let dots = self.menu_dots(&hover_key, cx);
        let plus = self.menu_plus(&hover_key, &format!("{hover_key}-new"), cx);

        v_flex()
            .child(
                div().h(px(ROW_HEIGHT)).child(
                    div()
                        .id(SharedString::from(format!("ws-{index}")))
                        .h(px(HIGHLIGHT_HEIGHT))
                        .px(px(RAIL_INSET))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(ROW_TEXT))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ink(cx))
                        .rounded(px(ROW_RADIUS))
                        .when(selected, |this| this.bg(active))
                        .hover(move |this| this.bg(hover))
                        .cursor_pointer()
                        // 悬停记录：「…」按它加深（与树行同一套）。
                        .on_hover(cx.listener(move |this, on, _, cx| {
                            this.hover_row(&hover_key, *on, cx);
                        }))
                        // 右键与行尾「…」是同一份工作区菜单（Q-051）。
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener({
                                let root_menu = root_menu.clone();
                                move |this, event: &MouseDownEvent, window, cx| {
                                    this.open_menu_at(
                                        root_menu.clone(),
                                        event.position,
                                        None,
                                        window,
                                        cx,
                                    );
                                    cx.stop_propagation();
                                }
                            }),
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener({
                                let root_menu = root_menu.clone();
                                move |this, event: &MouseDownEvent, window, cx| {
                                    let x = f32::from(event.position.x);
                                    if x >= plus_edge {
                                        this.open_new_menu_at(
                                            root_menu.clone(),
                                            event.position,
                                            Some(new_key.clone()),
                                            window,
                                            cx,
                                        );
                                    } else if x >= dots_edge {
                                        this.open_menu_at(
                                            root_menu.clone(),
                                            event.position,
                                            Some(menu_key.clone()),
                                            window,
                                            cx,
                                        );
                                    } else {
                                        return;
                                    }
                                    cx.stop_propagation();
                                }
                            }),
                        )
                        // 整行可点：展开 / 收起该工作区，并让宫格跳到它的根目录。
                        .on_click(cx.listener(move |this, _, window, cx| {
                            // 点行尾开菜单的那一次 click 不再折叠 / 进宫格。
                            if this.menu_just_opened() {
                                return;
                            }
                            let was_open = this.expanded.contains(&fold_root);
                            this.open_gallery_to(root_path.clone(), root_path.clone(), window, cx);
                            if was_open {
                                this.toggle_directory(fold_root.clone(), cx);
                            }
                        }))
                        // 名称 + 折叠三角紧挨着（三角跟名字走），剩余空间留给行尾「…」。
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(4.))
                                .child(div().min_w_0().truncate().child(name))
                                .child(icon(
                                    if open {
                                        IconName::ChevronDown
                                    } else {
                                        IconName::ChevronRight
                                    },
                                    14.,
                                    muted(cx),
                                )),
                        )
                        .child(dots)
                        .child(plus),
                ),
            )
            .child(self.render_kids(
                &format!("ws-{index}"),
                entries,
                0,
                open,
                collapsing,
                height,
                cx,
            ))
            .into_any_element()
    }

    /// 子树容器：高度过渡（展开 0→H，收起 H→0）。
    #[allow(clippy::too_many_arguments)]
    fn render_kids(
        &self,
        key: &str,
        entries: &[Entry],
        depth: usize,
        open: bool,
        collapsing: bool,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !open && !collapsing {
            return div().into_any_element();
        }
        // 展开时从父目录图标中心向下拉一条竖线，层级一眼可辨（depth 0 是工作区根，没有图标）。
        let guide = (depth > 0).then(|| {
            let left = RAIL_INSET + INDENT * (depth as f32 - 1.) + ROW_ICON / 2.;
            div()
                .absolute()
                .top(px(0.))
                .bottom(px(0.))
                .left(px(left))
                .w(px(1.))
                .bg(ink(cx).alpha(0.10))
        });
        div()
            .id(SharedString::from(format!("kids-{key}-{open}")))
            .relative()
            .overflow_y_scrollbar()
            .children(
                entries
                    .iter()
                    .map(|entry| self.render_entry(entry, depth, cx)),
            )
            // 放在子行之后：1px 线要压在高亮底色上，否则被行背景盖住。
            .when_some(guide, |this, guide| this.child(guide))
            .with_animation(
                SharedString::from(format!("fold-{key}-{open}")),
                Animation::new(FOLD_MOTION).with_easing(ease_in_out),
                move |kids, delta| {
                    let ratio = if open { delta } else { 1. - delta };
                    kids.h(px(height * ratio))
                },
            )
            .into_any_element()
    }

    /// 一个树节点：目录带可折叠子树，文件只渲染一行。
    fn render_entry(&self, entry: &Entry, depth: usize, cx: &mut Context<Self>) -> AnyElement {
        let is_dir = entry.kind == Kind::Directory;
        let open = is_dir && self.expanded.contains(&entry.path);
        let collapsing = is_dir && self.collapsing.contains(&entry.path);
        let gallery_here = is_dir
            && self.main_view == MainView::Gallery
            && self.gallery.stack.last().map(|path| path.as_path()) == Some(entry.path.as_path());
        let selected = gallery_here
            || (!is_dir && self.document_path.as_deref() == Some(entry.path.as_path()));
        let hovered = is_dir && self.hovered_dir.as_deref() == Some(entry.path.as_path());
        // 悬停目录时换成三角：告诉用户这一行可展开 / 可收起。
        let icon: RowIcon = match (is_dir, hovered, open) {
            (false, ..) => file_icon(&entry.path),
            (true, true, true) => IconName::ChevronDown.into(),
            (true, true, false) => IconName::ChevronRight.into(),
            (true, false, true) => IconName::FolderOpen.into(),
            (true, false, false) => IconName::FolderClosed.into(),
        };
        let path = entry.path.clone();
        let hover_path = entry.path.clone();
        let menu = if is_dir {
            MenuTarget::Folder(entry.path.clone())
        } else {
            MenuTarget::Document(entry.path.clone())
        };
        let row = self.render_row(
            &format!("row-{}", entry.path.display()),
            icon,
            SharedString::from(entry.name.clone()),
            depth,
            selected,
            false,
            Some(menu),
            cx,
            move |this, window, cx| {
                if is_dir {
                    // 整行可点：展开 / 收起，同时宫格跳到这个目录。
                    let was_open = this.expanded.contains(&path);
                    this.open_gallery_for_dir(path.clone(), window, cx);
                    if was_open {
                        this.toggle_directory(path.clone(), cx);
                    }
                } else {
                    this.open_document(path.clone(), window, cx);
                }
            },
        );
        if !is_dir {
            return row;
        }
        // 目录行记录悬停，图标据此在文件夹与三角之间切换。
        let row = div()
            .id(SharedString::from(format!(
                "hover-{}",
                entry.path.display()
            )))
            .on_hover(cx.listener(move |this, on, _, cx| {
                let is_current = this.hovered_dir.as_deref() == Some(hover_path.as_path());
                if *on && !is_current {
                    this.hovered_dir = Some(hover_path.clone());
                    cx.notify();
                } else if !*on && is_current {
                    this.hovered_dir = None;
                    cx.notify();
                }
            }))
            .child(row)
            .into_any_element();
        let height = workspace::visible_rows(&entry.children, &self.expanded, &self.collapsing)
            as f32
            * ROW_HEIGHT;
        v_flex()
            .child(row)
            .child(self.render_kids(
                &entry.path.display().to_string(),
                &entry.children,
                depth + 1,
                open,
                collapsing,
                height,
                cx,
            ))
            .into_any_element()
    }

    /// 侧栏空态：告诉用户下一步做什么（standards/10 §4）。
    fn sidebar_empty(
        &self,
        locale: aimio_i18n::Locale,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        v_flex()
            .gap_1()
            .px(px(RAIL_INSET))
            .pt(px(8.))
            .child(
                div()
                    .text_size(px(ROW_TEXT))
                    .font_weight(FontWeight::MEDIUM)
                    .child(tr(locale, Text::SidebarEmptyTitle)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(muted(cx))
                    .child(tr(locale, Text::SidebarEmptyHint)),
            )
    }
}

/// 侧栏顶部的图标按钮：32×32、圆角 8、悬停换底色；悬停延迟后弹气泡说明。
pub(crate) fn icon_button(
    id: &str,
    icon_name: IconName,
    hover: Hsla,
    hint: crate::toolbar_button::Hint,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Window, &mut Context<App>) + 'static,
) -> AnyElement {
    // 只做参数适配，样式与行为全在 `title_bar::icon_button` 那一份里：
    // 两个页面共用一套按钮，不会一边 32/18 一边别的规格。
    crate::toolbar_button::icon_button(id, icon_name, ink2(cx), hover, false, hint, cx, on_click)
}
