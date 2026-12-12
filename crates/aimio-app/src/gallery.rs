//! 文档库宫格(M6):目录栈下钻 + 文件夹 / 文档卡片网格。
//!
//! 造型对齐原版实物(briefs/111):文件夹 = 顶部标签 + 灰背板 + 叠纸;
//! 文档 = 白纸 + 标题 + 正文缩略。原版缩略是整页排版快照,这里读文件头部
//! 纯文本降级(ADR-0001);几何按实物量值:宽高比 1.2、页边 24、间距 20。

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use aimio_i18n::tr;
use cpui::{IconName, Ui};

use crate::app::{App, MainView};
use crate::menu::{self, MenuAction, MenuState, MenuTarget};
use crate::workspace::{Entry, Kind};

/// 卡片宽高比(原版 215×259)。
const CARD_RATIO: f32 = 1.2;
/// 网格页边距 / 间距(原版 24 / 20)。
const GRID_PAD: f32 = 24.;
const GRID_GAP: f32 = 20.;
/// 卡片最小列宽:宽屏 4 列(原版口径)。
const COLUMN_MIN: f32 = 240.;
/// 缩略最多抓几行非空正文。
const PREVIEW_LINES: usize = 24;
/// 卡片圆角 / 悬停上浮(原版悬停微抬)。
const CARD_RADIUS: f32 = 12.;
const HOVER_LIFT: f32 = 2.;

/// 进入某个目录的宫格:栈从工作区根起逐级到该目录(面包屑完整,原版 open_gallery_to)。
pub(crate) fn open(app: &mut App, dir: PathBuf) {
    let dir = dir.canonicalize().unwrap_or(dir);
    app.gallery_stack.clear();
    match crate::workspace::workspace_root_for(&dir, &app.workspaces) {
        Some(root) => {
            let root = root.canonicalize().unwrap_or(root);
            app.gallery_stack.push(root.clone());
            if let Ok(relative) = dir.strip_prefix(&root) {
                let mut current = root;
                for component in relative.components() {
                    if let std::path::Component::Normal(part) = component {
                        current.push(part);
                        app.gallery_stack.push(current.clone());
                    }
                }
            }
        }
        None => app.gallery_stack.push(dir),
    }
    app.main_view = MainView::Gallery;
}

/// 宫格入口(侧栏 / 顶栏共用):栈空时从当前工作区根开始,否则回到原目录。
pub(crate) fn show(app: &mut App) {
    if app.gallery_stack.is_empty()
        && let Some(root) = app
            .active_workspace
            .clone()
            .or_else(|| app.workspaces.first().cloned())
    {
        open(app, root);
        return;
    }
    app.main_view = MainView::Gallery;
}

/// 当前宫格目录(栈顶;空栈 = 第一工作区根)。
fn current_dir(app: &App) -> Option<PathBuf> {
    app.gallery_stack.last().cloned()
}

/// 宫格页渲染:卡片网格(顶栏面包屑由 [`breadcrumb`] 提供)。
pub(crate) fn render(app: &mut App, ui: &mut Ui<'_>) {
    ui.column().w_fill().h_fill().children(|ui| {
        let dir_count = app.dir_count();
        let cards: Vec<Card> = entries_for(app)
            .iter()
            .map(|entry| card_data(app, entry))
            .collect();
        let mut open: Option<(bool, PathBuf)> = None;
        let mut actions: Vec<MenuAction> = Vec::new();

        if cards.is_empty() {
            ui.column()
                .w_fill()
                .h_fill()
                .items_center()
                .justify_center()
                .children(|ui| {
                    ui.text(app.tr(aimio_i18n::Text::GalleryEmpty)).muted();
                });
            return;
        }

        ui.scroll().w_fill().h_fill().children(|ui| {
            // 网格几何自算:列数由最小列宽决定,卡片高 = 宽 × 1.2(原版比例)。
            // 留 6px 余量:available_width 与滚动视口差几个像素,直接算会挤出最后一列。
            let available = (ui.available_width() - GRID_PAD * 2. - 6.).max(COLUMN_MIN);
            let cols = (((available + GRID_GAP) / (COLUMN_MIN + GRID_GAP)).floor() as usize).max(1);
            let card_w = ((available - GRID_GAP * (cols - 1) as f32) / cols as f32).floor();
            let card_h = (card_w * CARD_RATIO).round();
            ui.column()
                .w_fill()
                .p(GRID_PAD)
                .gap(GRID_GAP)
                .children(|ui| {
                    for row in cards.chunks(cols) {
                        ui.row().w_fill().gap(GRID_GAP).children(|ui| {
                            for card in row {
                                let response = card_view(ui, card, card_w, card_h);
                                if response.clicked() {
                                    open = Some((card.dir, card.path.clone()));
                                }
                                if response.secondary_clicked() {
                                    let target = if card.dir {
                                        MenuTarget::Folder(card.path.clone())
                                    } else {
                                        MenuTarget::Document(card.path.clone())
                                    };
                                    let state = MenuState { dir_count };
                                    ui.context_menu(&response).children(|ui| {
                                        for item in menu::menu_items(&target, &state) {
                                            let element = ui
                                                .menu_item(tr(app.locale, item.label))
                                                .icon(item.icon);
                                            let element = if item.danger {
                                                element.danger()
                                            } else {
                                                element
                                            };
                                            let element = element.disabled(!item.enabled);
                                            if element.clicked() {
                                                actions.push(item.action);
                                            }
                                            if item.divider_after {
                                                ui.menu_separator();
                                            }
                                        }
                                    });
                                }
                            }
                        });
                    }
                });
        });

        match open {
            Some((true, dir)) => app.gallery_stack.push(dir),
            Some((false, path)) => {
                // 先回文档视图,再走打开(未保存确认在 open_document 里)。
                app.main_view = MainView::Document;
                app.open_document(path);
            }
            None => {}
        }
        for action in actions {
            app.menu_action(action, ui);
        }
    });
}

/// 宫格面包屑(顶栏):目录栈链,点某一级回到该目录。
pub(crate) fn breadcrumb(app: &mut App, ui: &mut Ui<'_>) {
    let size = ui.theme().font_size_sm + 1.;
    if app.gallery_stack.is_empty() {
        ui.text(app.tr(aimio_i18n::Text::SettingsLibrary))
            .font_medium()
            .text_size(size);
        return;
    }
    let chevron = ui.theme().border_strong;
    // 按可用宽度截断(与原版同一规则:≥1260 全显 / ≥900 两段 / 否则一段)。
    let sidebar = app.sidebar_visible(ui.window_size().0);
    let available = ui.window_size().0 - if sidebar { app.sidebar_width } else { 0. };
    let keep = if available >= 1260. {
        usize::MAX
    } else if available >= 900. {
        2
    } else {
        1
    };
    let start = app.gallery_stack.len().saturating_sub(keep);
    let last = app.gallery_stack.len() - 1;
    let mut back_to: Option<usize> = None;
    ui.row().gap(6.).items_center().children(|ui| {
        if start > 0 {
            ui.text("…").muted().text_size(size);
            ui.icon(IconName::ChevronRight)
                .size(10.)
                .text_color(chevron);
        }
        for (index, dir) in app.gallery_stack.iter().enumerate().skip(start) {
            if index > start {
                ui.icon(IconName::ChevronRight)
                    .size(10.)
                    .text_color(chevron);
            }
            let label = if index == 0 {
                root_label(dir)
            } else {
                dir.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("")
                    .to_owned()
            };
            if index == last {
                ui.text(label).font_medium().text_size(size).truncate();
            } else if ui.button(label).ghost().small().clicked() {
                back_to = Some(index);
            }
        }
    });
    if let Some(index) = back_to {
        app.gallery_stack.truncate(index + 1);
    }
}

/// 工作区根的显示名(面包屑第一级)。
fn root_label(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .unwrap_or_else(|| root.display().to_string())
}

// ===== 卡片数据 =====

/// 一张卡片(渲染阶段只读;点击/菜单在外层处理)。
struct Card {
    path: PathBuf,
    dir: bool,
    /// 显示名(文件去掉 `.md`)。
    name: String,
    /// 目录项数("N 项")。
    count: usize,
    /// 正文缩略行(目录取第一个文件的)。
    lines: Vec<PreviewLine>,
}

/// 缩略行:块类型决定字重 / 缩进 / 装饰。
#[derive(Clone)]
pub(crate) struct PreviewLine {
    kind: LineKind,
    text: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Heading,
    Bullet,
    Quote,
    Code,
    Text,
}

/// 当前目录的直接子项(从扫描树摘出;目录在前)。
fn entries_for(app: &App) -> Vec<Entry> {
    let Some(dir) = current_dir(app) else {
        return Vec::new();
    };
    for (root, entries) in &app.scanned {
        // 宫格根 = 工作区根:扫描树的顶层就是它的子项。
        if same_path(root, &dir) {
            return sorted(entries.clone());
        }
        if let Some(children) = subtree_for(entries, &dir) {
            return sorted(children.clone());
        }
    }
    Vec::new()
}

/// 目录在前、文件在后(原版顺序),组内保持扫描的字母序。
fn sorted(mut items: Vec<Entry>) -> Vec<Entry> {
    items.sort_by_key(|entry| !matches!(entry.kind, Kind::Directory));
    items
}

/// 路径同一性(相对 / 绝对、大小写差异都归一后比较)。
fn same_path(a: &Path, b: &Path) -> bool {
    a == b || a.canonicalize().ok() == b.canonicalize().ok()
}

/// 在扫描树里找 `dir` 的直接子项。
fn subtree_for<'a>(entries: &'a [Entry], dir: &Path) -> Option<&'a Vec<Entry>> {
    for entry in entries {
        if same_path(&entry.path, dir) {
            return Some(&entry.children);
        }
        if matches!(entry.kind, Kind::Directory)
            && let Some(found) = subtree_for(&entry.children, dir)
        {
            return Some(found);
        }
    }
    None
}

/// 抓一张卡的数据;目录借用其第一个文件做叠纸预览。
fn card_data(app: &mut App, entry: &Entry) -> Card {
    let (dir, count, first) = match entry.kind {
        Kind::Directory => (
            true,
            entry.children.len(),
            entry
                .children
                .iter()
                .find(|child| matches!(child.kind, Kind::File))
                .map(|child| child.path.clone()),
        ),
        Kind::File => (false, 0, Some(entry.path.clone())),
    };
    let lines = first
        .as_deref()
        .map(|path| cached_preview(app, path))
        .unwrap_or_default();
    Card {
        path: entry.path.clone(),
        dir,
        name: display_name(entry),
        count,
        lines,
    }
}

/// 卡片显示名:Markdown 文件去掉 `.md`,目录原样。
fn display_name(entry: &Entry) -> String {
    match entry.kind {
        Kind::File => entry
            .name
            .strip_suffix(".md")
            .unwrap_or(&entry.name)
            .to_owned(),
        Kind::Directory => entry.name.clone(),
    }
}

/// 读卡片缩略行;mtime 未变时复用缓存(宫格每帧只读新文件)。
fn cached_preview(app: &mut App, path: &Path) -> Vec<PreviewLine> {
    let modified: Option<SystemTime> = std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok();
    if let Some((stamp, lines)) = app.gallery_previews.get(path)
        && *stamp == modified
    {
        return lines.clone();
    }
    let lines = read_preview(path);
    app.gallery_previews
        .insert(path.to_owned(), (modified, lines.clone()));
    lines
}

/// 文件头 4KB 里的缩略行:按块类型保留层级(标题 / 列表 / 引用 / 代码 / 正文)。
fn read_preview(path: &Path) -> Vec<PreviewLine> {
    use std::io::Read;

    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let mut buffer = [0u8; 4096];
    let Ok(read) = file.read(&mut buffer) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&buffer[..read]);
    let mut raw: Vec<&str> = text.split('\n').collect();
    if read == buffer.len() {
        // 末尾可能是半个 UTF-8 字符,丢掉。
        raw.pop();
    }
    let mut out = Vec::new();
    let mut fenced = false;
    for line in raw {
        if out.len() >= PREVIEW_LINES {
            break;
        }
        let line = line.trim();
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            if !line.is_empty() {
                out.push(PreviewLine {
                    kind: LineKind::Code,
                    text: clip(line),
                });
            }
            continue;
        }
        if let Some(parsed) = parse_line(line) {
            out.push(parsed);
        }
    }
    out
}

/// 一行的块类型。
fn parse_line(line: &str) -> Option<PreviewLine> {
    if line.is_empty() || line.starts_with("---") || line.starts_with("***") {
        return None;
    }
    if let Some(rest) = line.strip_prefix('#') {
        let text = clip(rest.trim_start_matches('#'));
        return (!text.is_empty()).then_some(PreviewLine {
            kind: LineKind::Heading,
            text,
        });
    }
    if let Some(rest) = line.strip_prefix('>') {
        let text = clip(rest);
        return (!text.is_empty()).then_some(PreviewLine {
            kind: LineKind::Quote,
            text,
        });
    }
    for marker in ["- ", "* ", "+ "] {
        if let Some(rest) = line.strip_prefix(marker) {
            return Some(PreviewLine {
                kind: LineKind::Bullet,
                text: clip(rest),
            });
        }
    }
    // 有序列表:1. / 1)
    if let Some(dot) = line.find(['.', ')'])
        && dot > 0
        && dot <= 3
        && line[..dot].chars().all(|c| c.is_ascii_digit())
    {
        let text = clip(line[dot + 1..].trim_start());
        return (!text.is_empty()).then_some(PreviewLine {
            kind: LineKind::Bullet,
            text,
        });
    }
    // 表格行:竖向拼成一排字段。
    if line.starts_with('|') {
        let cells: Vec<&str> = line
            .split('|')
            .map(str::trim)
            .filter(|cell| !cell.is_empty() && !cell.chars().all(|c| c == '-'))
            .collect();
        if !cells.is_empty() {
            return Some(PreviewLine {
                kind: LineKind::Text,
                text: clip(&cells.join(" · ")),
            });
        }
    }
    Some(PreviewLine {
        kind: LineKind::Text,
        text: clip(line),
    })
}

/// 去掉行内标记,超长截断。
fn clip(text: &str) -> String {
    let inline = text
        .replace("**", "")
        .replace("__", "")
        .replace("~~", "")
        .replace('`', "")
        .replace("![", "")
        .replace("](", " ");
    inline
        .chars()
        .take(60)
        .collect::<String>()
        .trim()
        .to_owned()
}

mod card;

use card::card_view;
