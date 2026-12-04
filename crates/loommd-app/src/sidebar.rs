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

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::StatefulInteractiveElement as _;
use gpui_kit::actions;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, ThemeMode, h_flex, v_flex};
use gpui_kit::gpui::{
    Animation, AnimationExt as _, AnyElement, App as GpuiApp, Context, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, SharedString,
    SpringAnimation, SpringConfig, Styled as _, Window, div, ease_in_out, px, rgb,
};
use gpui_kit::prelude::FluentBuilder as _;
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
const HIGHLIGHT_HEIGHT: f32 = 28.;
const ROW_RADIUS: f32 = 9.;
const INDENT: f32 = 14.;
const ROW_ICON: f32 = 18.;
pub(crate) const ROW_TEXT: f32 = crate::typography::TEXT;
/// 侧栏左右内边距，以及高亮块内文字的左内缩。
pub(crate) const RAIL_PAD: f32 = 14.;
const RAIL_INSET: f32 = 10.;
pub(crate) const RAIL_TOP_HEIGHT: f32 = 48.;
/// 左栏收起后，各页顶栏第一个图标距窗口左沿的距离。
///
/// 文档页顶栏与设置页顶栏都从这里取：收起左栏时两个页面的展开图标必须落在同一位置，
/// 否则切页时按钮会横向跳 16px（`TOPBAR_PAD_LEFT` 是左栏展开时的缩进，不适用于此）。
pub(crate) const RAIL_HEADER_PAD: f32 = 12.;

/// 折叠 / 展开过渡时长，以及侧栏整体收缩的过渡时长。
const FOLD_MOTION: Duration = Duration::from_millis(200);
/// 侧栏宽度弹簧：临界阻尼（不过冲），固有频率按原 260ms 过渡折算。
const RAIL_SPRING: SpringConfig = SpringConfig::new(576., 48., 1.);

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

/// 图标：走完整图标目录（默认子集缺 `folder-plus` / `languages` / `ellipsis` 等）。
fn icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::default()
        .path(name.path())
        .size(px(size))
        .text_color(color)
}

/// 悬停与选中的填充：Quiet 是黑 4.5% / 7.2%，暗色下换成白 6% / 10%。
pub(crate) fn hover_fills(cx: &GpuiApp) -> (Hsla, Hsla) {
    let ink = cx.theme().foreground;
    match cx.theme().mode {
        ThemeMode::Dark => (ink.alpha(0.06), ink.alpha(0.10)),
        _ => (ink.alpha(0.045), ink.alpha(0.072)),
    }
}

/// 侧栏底色基准：Quiet 的 `#EFF0F1`。
///
/// 主题自带的 `sidebar` token 只比窗口背景浅 5 个色阶，半透明混合后几乎看不出变化
/// （实测 40% / 72% / 100% 三档只差 3 个色阶），不透明度设置项等于没有。
/// 亮色下改用 Quiet 基准色后三档跨度约 10 个色阶；暗色沿用主题 token（本来就够深）。
pub(crate) fn rail_base(cx: &GpuiApp) -> Hsla {
    match cx.theme().mode {
        ThemeMode::Dark => cx.theme().sidebar,
        _ => Hsla::from(rgb(0xEFF0F1)),
    }
}

/// 左栏底色与右边框色（`alpha` 为不透明度 0..1）。两个调用方都在构造元素之前取一次，
/// 避免把 `&App` 与 `&mut Context` 的借用同时塞进一次调用。
pub(crate) fn rail_colors(cx: &GpuiApp, alpha: f32) -> (Hsla, Hsla) {
    (rail_base(cx).alpha(alpha), cx.theme().border.alpha(alpha))
}

/// 左栏在布局里占的位置：**一次性**让出 / 收回 280px，不做逐帧动画。
///
/// 为什么动画不能放在这里：正文（预览是 `TextView`）的滚动列表在宽度变化时会
/// 重新测量**全部**块（`ListState::measure_all`）。宽度若逐帧变化，6.7k 行的文档
/// 每帧就要全文重排一次（实测 release 52ms/帧、debug 425ms/帧）——这不是渲染问题，
/// 是布局 API 的复杂度问题，所以只能把「宽度变化」从动画里拿出来。
pub(crate) fn rail_spacer(open: bool) -> AnyElement {
    div()
        .flex_none()
        .h_full()
        .w(px(if open { SIDEBAR_WIDTH } else { 0. }))
        .into_any_element()
}

/// 左栏本体：绝对定位贴在窗口左侧，宽度弹簧收放（0 ↔ 280）+ 半透明底色 + 右边框，
/// **主页侧栏与设置页导航共用**。
///
/// 它是浮层而不是布局参与者，所以宽度动画不会带动正文重排：收放期间正文只跟着
/// [`rail_spacer`] 变一次宽度，面板自己滑。内层固定 280 宽，外框变窄时裁掉右侧，
/// 观感与「面板从左边滑出」一致。
pub(crate) fn rail_panel(
    id: &'static str,
    open: bool,
    bg: Hsla,
    border: Hsla,
    inner: AnyElement,
) -> AnyElement {
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .overflow_hidden()
        .bg(bg)
        .border_r_1()
        .border_color(border)
        .with_spring(
            SharedString::from(id),
            SpringAnimation::new(RAIL_SPRING).to(px(if open { SIDEBAR_WIDTH } else { 0. })),
            |panel, width| panel.w(width),
        )
        .child(inner)
        .into_any_element()
}

/// 展开后可见的行数（行高固定，动画目标高度可以精确算出来）。
fn visible_rows(entries: &[Entry], expanded: &HashSet<PathBuf>) -> usize {
    entries
        .iter()
        .map(|entry| match entry.kind {
            Kind::Directory if expanded.contains(&entry.path) => {
                1 + visible_rows(&entry.children, expanded)
            }
            _ => 1,
        })
        .sum()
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
                // 扫描结果里可能就有当前文档：展开它的各级祖先目录。
                this.reveal_document();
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

    /// 侧栏当前是否显示：用户没收起，且窗口不是窄到放不下。
    pub(crate) fn sidebar_visible(&self, window: &Window) -> bool {
        self.sidebar_open && window.viewport_size().width >= px(SIDEBAR_HIDE_BELOW)
    }

    pub(crate) fn render_sidebar(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.sidebar_visible(window);
        let alpha = self.config.rail_alpha();
        let (bg, border) = rail_colors(cx, alpha);
        let (hover, _) = hover_fills(cx);
        let locale = self.locale;

        // 面板（弹簧 + 底色 + 右边框）与设置页左栏共用 `rail_panel`：
        // 「隐藏」只有一种表达（宽度收到 0，元素仍在），两页因此不会各长一套动效。
        rail_panel(
            "rail",
            open,
            bg,
            border,
            // 内层固定宽度：外层收缩时内容不跟着压扁。
            v_flex()
                .w(px(SIDEBAR_WIDTH))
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
                            tr(locale, Text::AddFolder),
                            cx,
                            |this, window, cx| this.add_workspace(window, cx),
                        ))
                        .child(icon_button(
                            "toggle-rail",
                            IconName::PanelLeft,
                            hover,
                            tr(locale, Text::ToggleSidebar),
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
                    IconName::Settings,
                    tr(locale, Text::Settings).into(),
                    0,
                    false,
                    false,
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
        let height = visible_rows(entries, &self.expanded) as f32 * ROW_HEIGHT;
        let (hover, _) = hover_fills(cx);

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
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ink(cx))
                        .hover(move |this| this.bg(hover))
                        .rounded(px(ROW_RADIUS))
                        .child(div().truncate().child(name))
                        .child(icon(
                            if open {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            },
                            14.,
                            muted(cx),
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.toggle_directory(root_path.clone(), cx);
                        })),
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
        div()
            .id(SharedString::from(format!("kids-{key}-{open}")))
            .overflow_hidden()
            .children(
                entries
                    .iter()
                    .map(|entry| self.render_entry(entry, depth, cx)),
            )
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
        let selected = !is_dir && self.document_path.as_deref() == Some(entry.path.as_path());
        let icon = if is_dir {
            if open {
                IconName::FolderOpen
            } else {
                IconName::FolderClosed
            }
        } else {
            IconName::FileText
        };
        let path = entry.path.clone();
        let row = self.render_row(
            &format!("row-{}", entry.path.display()),
            icon,
            SharedString::from(entry.name.clone()),
            depth,
            selected,
            false,
            cx,
            move |this, window, cx| {
                if is_dir {
                    this.toggle_directory(path.clone(), cx);
                } else {
                    this.open_document(path.clone(), window, cx);
                }
            },
        );
        if !is_dir {
            return row;
        }
        let height = visible_rows(&entry.children, &self.expanded) as f32 * ROW_HEIGHT;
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

    /// 一行：30px 行容器 + 28px 高亮块（相邻高亮之间正好 2px）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_row(
        &self,
        id: &str,
        icon_name: IconName,
        label: SharedString,
        depth: usize,
        selected: bool,
        bold: bool,
        cx: &mut Context<Self>,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let (hover, active) = hover_fills(cx);
        let text_color = if selected { ink(cx) } else { ink2(cx) };
        let hover_text = ink2(cx);
        let icon_color = if selected { ink(cx) } else { muted(cx) };
        div()
            .h(px(ROW_HEIGHT))
            .child(
                div()
                    .id(SharedString::from(id.to_owned()))
                    .h(px(HIGHLIGHT_HEIGHT))
                    .rounded(px(ROW_RADIUS))
                    .pl(px(RAIL_INSET + INDENT * depth as f32))
                    .pr(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .text_size(px(ROW_TEXT))
                    .text_color(text_color)
                    .when(selected, |this| {
                        this.bg(active).font_weight(FontWeight::MEDIUM)
                    })
                    .when(bold, |this| this.font_weight(FontWeight::SEMIBOLD))
                    .hover(move |this| {
                        if selected {
                            this
                        } else {
                            this.bg(hover).text_color(hover_text)
                        }
                    })
                    .child(icon(icon_name, ROW_ICON, icon_color))
                    .child(div().truncate().child(label))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        on_click(this, window, cx);
                    })),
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
            .px(px(RAIL_INSET))
            .pt(px(8.))
            .child(
                div()
                    .text_size(px(ROW_TEXT))
                    .font_weight(FontWeight::SEMIBOLD)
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
    hint: &'static str,
    cx: &mut Context<App>,
    on_click: impl Fn(&mut App, &mut Window, &mut Context<App>) + 'static,
) -> AnyElement {
    // 只做参数适配，样式与行为全在 `title_bar::icon_button` 那一份里：
    // 两个页面共用一套按钮，不会一边 32/18 一边别的规格。
    crate::title_bar::icon_button(
        id,
        icon_name,
        ink2(cx),
        hover,
        false,
        crate::title_bar::Hint::new(hint),
        cx,
        on_click,
    )
}
