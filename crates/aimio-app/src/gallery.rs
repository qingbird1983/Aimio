//! 文档库宫格：状态、目录装配与虚拟列表渲染。
//!
//! 数据直接取侧栏已有的扫描结果（`App.scanned`），按 `stack` 向下找当前目录，不重扫盘。
//! 行只做布局，每张卡是独立实体并 `AnyView::cached`：滚动时卡片复用，悬停动效只重绘一张卡。

use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use aimio_i18n::Text;
use gpui_kit::component::{ActiveTheme as _, VirtualListScrollHandle, v_virtual_list};
use gpui_kit::gpui::{
    AnyElement, AppContext as _, Bounds, Context, Entity, IntoElement as _, ParentElement as _,
    Pixels, Point, Styled as _, Window, canvas, div, point, px, size,
};

use crate::app::App;
use crate::gallery_card::GalleryCard;
use crate::gallery_geometry;
use crate::gallery_thumb::{Card, GalleryRow, Thumbs};
use crate::panes::MainView;
use crate::workspace::{Entry, Kind};

/// 当前目录的直接子项摘要（不 clone 整棵 Entry 子树）。
pub(crate) struct Node {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) is_dir: bool,
    pub(crate) count: usize,
    /// 文件夹卡：子文档数（0 = 空文件夹；最多画 3 张纸）。
    pub(crate) papers: usize,
    /// 文件夹卡前纸显示的第一份子文档。
    pub(crate) front: Option<PathBuf>,
}

#[derive(PartialEq)]
struct RebuildKey {
    dir: PathBuf,
    scan: u64,
    items: usize,
    columns: usize,
    col_w: i32,
    locale: aimio_i18n::Locale,
    /// 快照代数（Q-075）：后台每生成一份快照 +1，触发卡片重建贴图。
    snapshots: u64,
    /// 亮暗主题（Q-075）：快照按主题分键，切换主题要重查另一套贴图。
    dark: bool,
}

pub(crate) struct GalleryState {
    pub(crate) root: Option<PathBuf>,
    /// 目录栈：`[root, 子目录, …]`；末项是当前目录。
    pub(crate) stack: Vec<PathBuf>,
    pub(crate) rows: Vec<Entity<GalleryRow>>,
    item_sizes: Rc<Vec<gpui_kit::gpui::Size<gpui_kit::gpui::Pixels>>>,
    key: Option<RebuildKey>,
    pub(crate) scroll: VirtualListScrollHandle,
    thumbs: Thumbs,
}

impl Default for GalleryState {
    fn default() -> Self {
        Self {
            root: None,
            stack: Vec::new(),
            rows: Vec::new(),
            item_sizes: Rc::new(Vec::new()),
            key: None,
            scroll: VirtualListScrollHandle::new(),
            thumbs: Thumbs::default(),
        }
    }
}

impl GalleryState {
    /// 路径迁移 / 删除后让下一帧重建行（Q-052 与菜单共用）。
    pub(crate) fn invalidate(&mut self) {
        self.key = None;
    }
}

impl App {
    /// 宫格当前目录（面包屑末项）；没进过宫格时退回工作区根。
    pub(crate) fn gallery_current_dir(&self) -> Option<PathBuf> {
        self.gallery
            .stack
            .last()
            .cloned()
            .or_else(|| self.gallery.root.clone())
    }

    /// 侧栏点目录：进入该目录的宫格（面包屑第 0 级仍是它所属的工作区根）。
    pub(crate) fn open_gallery_for_dir(
        &mut self,
        dir: PathBuf,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = crate::workspace::workspace_root_for(&dir, &self.workspaces) else {
            return;
        };
        self.open_gallery_to(root, dir, window, cx);
    }

    /// 侧栏展开状态跟随宫格当前目录：展开整条路径，路径外的目录收起（带收起动画）。
    pub(crate) fn sync_sidebar_to_gallery(&mut self, cx: &mut Context<Self>) {
        let keep: HashSet<PathBuf> = self.gallery.stack.iter().cloned().collect();
        if self.expanded == keep {
            return;
        }
        let stale: Vec<PathBuf> = self.expanded.difference(&keep).cloned().collect();
        self.expanded = keep.clone();
        self.collapsing.retain(|dir| !keep.contains(dir));
        self.collapsing.extend(stale.iter().cloned());
        if !stale.is_empty() {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(crate::sidebar::FOLD_MOTION)
                    .await;
                this.update(cx, |this, cx| {
                    for dir in stale {
                        this.collapsing.remove(&dir);
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    /// 文档页面包屑 / 侧栏目录：进入它的宫格，同时保留从工作区根起的完整面包屑链。
    pub(crate) fn open_gallery_to(
        &mut self,
        root: PathBuf,
        dir: PathBuf,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // 从文档 / 设置切进宫格是「进入」；已在宫格时按前后目录关系定方向。
        let nav = if self.main_view == MainView::Gallery {
            crate::gallery_transition::Dir::between(self.gallery_current_dir().as_deref(), &dir)
        } else {
            crate::gallery_transition::Dir::Switch
        };
        self.begin_gallery_transition(nav, None, window, cx);
        let mut stack = vec![root.clone()];
        if let Ok(relative) = dir.strip_prefix(&root) {
            let mut current = root.clone();
            for component in relative.components() {
                current.push(component);
                stack.push(current.clone());
            }
        }
        self.gallery.root = Some(root);
        self.gallery.stack = stack;
        self.gallery.key = None;
        self.reset_gallery_scroll();
        self.main_view = MainView::Gallery;
        self.sync_sidebar_to_gallery(cx);
        cx.notify();
    }

    /// 宫格点文件夹卡：进子目录。
    pub(crate) fn open_gallery_dir(
        &mut self,
        path: PathBuf,
        anchor: Option<Point<Pixels>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let nav = crate::gallery_transition::Dir::between(
            self.gallery_current_dir().as_deref(),
            &path,
        );
        self.begin_gallery_transition(nav, anchor, window, cx);
        self.gallery.stack.push(path);
        self.gallery.key = None;
        self.reset_gallery_scroll();
        self.sync_sidebar_to_gallery(cx);
        cx.notify();
    }

    /// 面包屑点上级：回到 `depth`（0 = 工作区根）。
    pub(crate) fn open_gallery_up_to(
        &mut self,
        depth: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if depth + 1 < self.gallery.stack.len() {
            let target = self.gallery.stack[depth].clone();
            let nav = crate::gallery_transition::Dir::between(
                self.gallery_current_dir().as_deref(),
                &target,
            );
            self.begin_gallery_transition(nav, None, window, cx);
            self.gallery.stack.truncate(depth + 1);
            self.gallery.key = None;
            self.reset_gallery_scroll();
            self.sync_sidebar_to_gallery(cx);
            cx.notify();
        }
    }

    /// 宫格点文档卡：切回文档视图并打开它（脏文档走保存确认）。
    pub(crate) fn open_gallery_document(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 过场进行中打开文档：直接结束动画，不让快照留在下一轮宫格上。
        self.gallery_snap = None;
        self.gallery_gen += 1;
        self.main_view = MainView::Document;
        self.open_document(path, window, cx);
    }

    fn reset_gallery_scroll(&self) {
        self.gallery.scroll.set_offset(point(px(0.), px(0.)));
    }

    /// 宫格主区（顶栏下、侧栏右）的逻辑矩形：快照裁剪与绘制共用。
    fn main_area(&self, window: &Window) -> Bounds<Pixels> {
        let rail = if self.sidebar_visible(window) {
            self.rail_width()
        } else {
            0.
        };
        let viewport = window.viewport_size();
        let top = crate::title_bar::TOPBAR_HEIGHT;
        Bounds::new(
            point(px(rail), px(top)),
            size(
                px(f32::from(viewport.width) - rail),
                px(f32::from(viewport.height) - top),
            ),
        )
    }

    /// 抓导航前的上一帧主区，起缩放过场；抓帧失败时静默降级为直接切换。
    fn begin_gallery_transition(
        &mut self,
        dir: crate::gallery_transition::Dir,
        anchor: Option<Point<Pixels>>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let area = self.main_area(window);
        let anchor = anchor.unwrap_or_else(|| area.center());
        let Some(image) = crate::gallery_transition::capture(window, area) else {
            self.gallery_snap = None;
            return;
        };
        self.gallery_gen += 1;
        let generation = self.gallery_gen;
        self.gallery_snap = Some(crate::gallery_transition::Snapshot::new(
            image, area, anchor, dir,
        ));
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
                let done = this
                    .update(cx, |this, cx| {
                        if this.gallery_gen != generation {
                            return true;
                        }
                        // 旧画面 36% 后不再绘制、新宫格 50% 已全显，之后停表。
                        if this
                            .gallery_snap
                            .as_ref()
                            .is_none_or(|snap| snap.progress() >= 0.5)
                        {
                            this.gallery_snap = None;
                        }
                        cx.notify();
                        this.gallery_gen != generation || this.gallery_snap.is_none()
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
            }
        })
        .detach();
    }

    /// 当前目录的直接子项；工作区/目录不在扫描结果里时为空。
    fn gallery_nodes(&self) -> Vec<Node> {
        let Some(root) = self.gallery.root.as_deref() else {
            return Vec::new();
        };
        let Some((_, children)) = self.scanned.iter().find(|(path, _)| path == root) else {
            return Vec::new();
        };
        let mut nodes = children;
        for dir in self.gallery.stack.iter().skip(1) {
            let Some(entry) = nodes
                .iter()
                .find(|entry| entry.kind == Kind::Directory && &entry.path == dir)
            else {
                return Vec::new();
            };
            nodes = &entry.children;
        }
        summarize(nodes)
    }

    /// 目录、列数、语言或窗口/侧栏宽度变化时重建行实体；否则直接复用。
    pub(crate) fn ensure_gallery(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(root) = self.gallery.root.clone() else {
            self.gallery.rows.clear();
            self.gallery.item_sizes = Rc::new(Vec::new());
            self.gallery.key = None;
            return;
        };
        let nodes = self.gallery_nodes();
        let has_folders = nodes.iter().any(|node| node.is_dir);
        // 侧栏收窄到自动隐藏时不再占位：宫格吃满窗口，最窄也要排两列。
        let rail = if self.sidebar_visible(window) {
            self.rail_width()
        } else {
            0.
        };
        let grid =
            gallery_geometry::grid(f32::from(window.viewport_size().width), rail, has_folders);
        let dark = cx.theme().is_dark();
        let key = RebuildKey {
            dir: self.gallery_current_dir().unwrap_or(root),
            scan: self.scan_generation,
            items: nodes.len(),
            columns: grid.columns,
            col_w: (grid.col_w * 10.).round() as i32,
            locale: self.locale,
            snapshots: crate::thumb_shot::generation(),
            dark,
        };
        if self.gallery.key.as_ref() == Some(&key) {
            return;
        }
        self.gallery.key = Some(key);

        let weak = cx.weak_entity();
        let locale = self.locale;
        // 快照扫描（Q-075）：命中的直接贴图；缺失的插队首交后台并行生成
        // （正在看的目录优先于全量扫描尾队）。
        let mut missing = Vec::new();
        let mut snapshots: Vec<Option<PathBuf>> = Vec::with_capacity(nodes.len());
        for node in &nodes {
            // 文档卡贴自身首页快照；文件夹卡前纸贴第一份子文档的首页快照。
            let target = if node.is_dir {
                node.front.as_ref()
            } else {
                Some(&node.path)
            };
            snapshots.push(match target.and_then(|path| crate::thumb_shot::lookup(path, dark)) {
                Some(file) => Some(file),
                None => {
                    if let Some(path) = target {
                        missing.push(path.clone());
                    }
                    None
                }
            });
        }
        if !missing.is_empty() {
            crate::thumb_shot::enqueue(cx, missing, true);
        }
        // 每张卡一个独立实体；行只负责布局（滚动时卡片实体被 cached 复用）。
        let mut cards = Vec::with_capacity(nodes.len());
        for (node, snapshot) in nodes.iter().zip(snapshots) {
            let model = Card {
                path: node.path.clone(),
                name: node.name.clone(),
                folder_items: node.is_dir.then_some(node.count),
                papers: node.papers,
                // 文件夹卡的前纸快照就是上面查到的那张（第一份子文档的首页）。
                front_snapshot: if node.is_dir { snapshot.clone() } else { None },
                snapshot,
                front_title: node.front.as_ref().map(|path| {
                    path.file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or_default()
                        .to_owned()
                }),
                front_state: if node.is_dir {
                    node.front
                        .as_ref()
                        .map(|path| self.gallery.thumbs.get(path, cx))
                } else {
                    None
                },
                state: (!node.is_dir).then(|| self.gallery.thumbs.get(&node.path, cx)),
            };
            cards.push(cx.new(|_| GalleryCard::new(model, grid, locale, weak.clone())));
        }
        let rows: Vec<_> = cards
            .chunks(grid.columns)
            .map(|chunk| cx.new(|_| GalleryRow::new(chunk.to_vec(), grid)))
            .collect();
        self.gallery.item_sizes = Rc::new(
            rows.iter()
                .map(|_| gpui_kit::gpui::size(px(grid.avail), px(grid.card_h + grid.gap)))
                .collect(),
        );
        self.gallery.rows = rows;
    }

    /// 宫格主体：虚拟列表每行一个 item（卡片实体各自缓存）。
    pub(crate) fn render_gallery_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let locale = self.locale;
        let body = if self.gallery.root.is_none() {
            notice(aimio_i18n::tr(locale, Text::GalleryPickWorkspace), cx)
        } else if self.gallery.rows.is_empty() {
            notice(aimio_i18n::tr(locale, Text::GalleryEmpty), cx)
        } else {
            let entity = cx.entity();
            div()
                .size_full()
                // 水平边距在行上（`gallery_geometry::ROW_PAD`），这里只留上下；列表视口即主区宽，
                // 行 `w_full` 自适应，瞬时宽度不匹配也不会把卡片挤出右侧。
                .py(px(24.))
                .child(
                    v_virtual_list(
                        entity,
                        "gallery-grid",
                        self.gallery.item_sizes.clone(),
                        move |this, range, _window, _cx| {
                            range
                                .map(|row| this.gallery.rows[row].clone().into_any_element())
                                .collect::<Vec<_>>()
                        },
                    )
                    .track_scroll(&self.gallery.scroll),
                )
                .into_any_element()
        };
        // 过场（Q-078）：旧画面在上层缩放淡出，新宫格在下层淡入；快照 36% 后自停。
        let fade = self.gallery_snap.as_ref().map_or(1., |snap| {
            crate::gallery_transition::stage(snap.progress(), 0.06, 0.5)
        });
        let layer = self.gallery_snap.as_ref().map(snapshot_layer);
        div()
            .relative()
            .size_full()
            .child(div().size_full().opacity(fade).child(body))
            .children(layer)
            .into_any_element()
    }
}

/// 上一帧主区快照层：外层 div 承担透明度（canvas 自身不消费 `.opacity()`），
/// canvas 只负责画缩放后的位图。
fn snapshot_layer(snap: &crate::gallery_transition::Snapshot) -> AnyElement {
    let paint = snap.clone();
    let opacity = snap.opacity();
    div()
        .absolute()
        .inset_0()
        .opacity(opacity)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| paint.paint(bounds, window),
            )
            .size_full(),
        )
        .into_any_element()
}

fn notice(text: &str, cx: &mut Context<App>) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(cx.theme().muted_foreground)
        .child(text.to_owned())
        .into_any_element()
}

fn summarize(children: &[Entry]) -> Vec<Node> {
    children
        .iter()
        .map(|entry| {
            let is_dir = entry.kind == Kind::Directory;
            let docs: Vec<&Entry> = entry
                .children
                .iter()
                .filter(|child| child.kind == Kind::File)
                .collect();
            Node {
                path: entry.path.clone(),
                name: display_name(&entry.path, &entry.name, is_dir),
                is_dir,
                count: entry.children.len(),
                papers: docs.len().min(3),
                front: docs.first().map(|child| child.path.clone()),
            }
        })
        .collect()
}

/// 卡片标题：文档用文件名去掉扩展名（`sample.zh.md` → `sample.zh`），文件夹原样保留。
fn display_name(path: &std::path::Path, fallback: &str, is_dir: bool) -> String {
    if is_dir {
        return fallback.to_owned();
    }
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| fallback.to_owned())
}

/// 宫格顶栏面包屑：`[(显示名, 深度)]`，深度 0 = 工作区根。
pub(crate) fn gallery_trail(app: &App) -> Vec<(String, usize)> {
    let Some(root) = app.gallery.root.as_deref() else {
        return Vec::new();
    };
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string());
    let mut trail = vec![(name, 0)];
    for (depth, dir) in app.gallery.stack.iter().enumerate().skip(1) {
        let name = dir
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .unwrap_or_else(|| dir.display().to_string());
        trail.push((name, depth));
    }
    trail
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_name_keeps_dots_for_directories_and_strips_ext_for_files() {
        assert_eq!(
            display_name(std::path::Path::new("C:/docs/v0.1.0"), "v0.1.0", true),
            "v0.1.0"
        );
        assert_eq!(
            display_name(
                std::path::Path::new("C:/docs/sample.zh.md"),
                "sample.zh.md",
                false
            ),
            "sample.zh"
        );
    }
}
