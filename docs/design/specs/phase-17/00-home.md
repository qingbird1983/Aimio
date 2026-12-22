# Phase 17 设计稿 00：主页（功能与视觉）

- 状态：已完成，所有者验收通过（2026-12-23，含对照 `briefs/222` 的重排版）· 设计定稿（2026-12-23 两轮
  grilling 所有者确认“按推荐”；同日按所有者反馈重排版：窄列左对齐、应用图标 logo、分组标题、快捷键胶囊、
  最近路径紧随名称、快速打开入口移至最近区下方）
- 日期：2026-12-23
- 关联：[Phase-17 方案](../../plans/phase-17-home-and-quick-open.md) ·
  [快速打开设计稿](01-quick-open.md) ·
  [ADR-0016 UI 层零纯逻辑](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11 后端优先](../../standards/11-backend-first.md) ·
  [standards/10 UI 交付](../../standards/10-ui-delivery.md) ·
  [typography](../../ui/typography.md) · [icon-system](../../ui/icon-system.md) ·
  [layout-standards](../../ui/layout-standards.md) · [阶段 8 设计稿 01](../phase-8/01-library-roots-and-reveal.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · 参考截图 `briefs/222`
- 何时读：实施/验收主页重做、最近文档+工作区、新建文档无目录兜底、主页快照，或修改
  `aimio-config` 最近记录 / `aimio-workspace::recent` 前。

## 1. 背景与目标

- 现状（`crates/aimio-app/src/workspace/home.rs`）：欢迎区（`Home` 图标 + “主页” 20px + 欢迎语）+
  “最近打开”列表（仅文档、最多 8 条、单行 13/11、悬停高亮）。无动作入口、无最近文件夹、无搜索入口；
  `Ctrl+N` 在无活动工作区/文档目录时静默无动作；最近列表与宫格“最近访问”排序共用 `config.recent`。
- 目标：主页成为“阅读起点”——应用图标 logo + 名称 + 版本号、「开始」分组四行动作（带快捷键胶囊）、
  「最近」分组（文档 + 工作区混排，8 条上限，路径紧随名称，可清空，空态）、最近区下方的快速打开入口行；
  补新建文档无目录兜底；主页快照同步新画面。
- 覆盖验收：方案 A2（视觉）、A3（最近区）、A4（动作与新建兜底）、A6（快照/边界）中的主页部分。

## 2. 功能与行为口径（已确认，不重议）

### 2.1 表面与入口

- `ActiveSurface::Home` 不变：启动默认页（`Startup::Home`）、侧栏「主页」分组行点击进入、设置页返回
  主页沿用现有链路与页面转场（Q-146/Q-189）。
- 顶栏保持窗口壳现状：侧栏开关 + 面包屑文本「主页」+ 窗口控制；不新增按钮、不改侧栏分组。
- 主页内容进入时 `enter_home()` 语义不变（只切 `active_section`，不破坏资料库内容状态）。

### 2.2 开始动作（四行，顺序固定）

| 行 | 文案 key | 图标 | 快捷键（现有 DEFS id） | 点击行为 | 键盘/显示 |
|---|---|---|---|---|---|
| 1 | `workspace-new-document`（新建文档） | `FilePlus` | `new_document`（`Ctrl+N`） | 见 §2.3 | 右侧 11px 灰显示当前生效键位（`shell::menu::shortcut_text`，未绑定不显示） |
| 2 | `menu-open-file`（打开文件） | `FolderOpen` | `open_file`（`Ctrl+O`） | `prompt_open_file(ui)` | 同上 |
| 3 | `workspace-add-folder`（添加文件夹） | `FolderPlus` | `add_folder`（`Ctrl+Shift+O`） | `dialogs.open(ui, FileAction::AddFolder, FileRequest::Folder)` | 同上 |
| 4 | `workspace-settings`（设置） | `Settings` | `settings`（`Ctrl+,`） | `snapshot::open_settings_with_transition(app, ui)`（未进设置时） | 同上 |

- 不放「克隆仓库」（Git 能力在 backlog，非本仓定位）、不放「打开资料库」（侧栏已有分组）、不改动作
  清单；其余「打开文件/添加文件夹/设置」完全复用现有入口，不新造对话流程。
- 每行整行可点（悬停高亮见 §3.3），`aria_role = Button`、label = 文案、description = 快捷键文本
  （无快捷键时省略）。系统文件对话框在途时沿用 `Dialogs::open` 的忽略语义。

### 2.3 新建文档无目录兜底（主页动作与 `Ctrl+N` 共用）

解析顺序（纯逻辑 `aimio-workspace` 公开入口）：

1. `app.active_workspace` 存在且为目录 → 在该目录 `create_document(dir)`。
   若当前打开着一篇不在任何工作区里的文档，沿用旧行为落回该文档所在目录（排在最近工作区之前）。
2. 否则取最近使用的工作区（`config.recent_workspaces` 顺序第一个仍存在的目录）→ 在该目录创建。
3. 都没有 → 打开系统选文件夹对话框（新增 `FileAction::NewDocumentIn`，`FileRequest::Folder`）；
   收割结果时：`sidebar::add_workspace(app, dir)`（已添加则只重扫/保持）→ `create_document(app, dir)`；
   用户取消 → 无任何动作。
- `Ctrl+N`（`Action::NewDocument`）与主页动作行调用同一个解析函数，修复无目录时静默无动作。
- `create_document` 既有语义（`未命名.md` / `未命名 2.md`…、创建后打开并聚焦编辑器、未保存确认照旧）
  不变；`add_workspace` 既有展开/持久化语义不变。

### 2.4 最近区（文档 + 工作区混排）

- 数据源：文档 = `config.recent`（已有，上限 50，秒级时间戳）；工作区 = 新增
  `config.recent_workspaces`（上限 20）。主页展示 = 后端合并装配后取前 **8** 条。
- 过滤：不存在的文档（`is_file()` 假）不显示；不在当前 `workspaces` 内的工作区不显示；
  已移除工作区在移除时即从 `recent_workspaces` 清理。
- 排序：`opened_at` 降序；同时间按 `location` 小写升序 → `name` 小写升序 → kind（文档先）→
  path 原文升序（确定性）。
- 展示：单行混排、不分组；图标区分（文档 `FileText` / 工作区 `Folder`）；名称 13px 前景；
  路径副文本 11px 灰**紧随名称右侧**（间隔 10，左对齐，不做右对齐）：文档 = 所在目录（父目录），
  工作区 = 该目录完整路径；名称按行宽截断，路径剩余宽不足 40 则省略（不画省略号孤点）。
- 点击：文档沿用现链路（`press_nav(Switch)` → `enter_library_content` → `open_document` →
  未保存确认照旧 → 页面转场）；工作区 → `gallery::open(app, root)`（内部进入工作区宫格、记录访问、
  启动页面转场与按 ADR-0018 分档联动侧栏），按下时同样先 `press_nav(Switch, false)` 捕获旧主页快照。
- 「清空」：组头右侧文字按钮（有内容时才显示）；点击 `config.clear_recent()`（同时清空 `recent` 与
  `recent_workspaces`）→ `save_config` → `gallery::data::invalidate_recent_cache(app)`；无二次确认、
  无 toast；下一帧列表为空并显示空态。清空会同时让宫格/列表「最近访问」排序值变空（语义一致，已知影响）。
- 不做单条移除、不做“更多/展开全部”、不把普通子目录混入。
- 空态：无最近条目时一行说明文案（§5），不显示「清空」。

### 2.5 快速打开入口行（最近区下方）

- 位于最近区列表/空态下方，与列表行同几何（视觉见 §3.5）；**只作触发器**：点击/按下打开快速打开弹层
  （行为见 [01-quick-open.md](01-quick-open.md)），不就地输入。
- 右侧显示 `quick_open` 当前生效键位文本（默认 `Ctrl+P`）的快捷键胶囊；未绑定不显示。

### 2.6 转场与快照

- 进出主页沿用现有页面转场（主页可离屏快照，`ViewKey::new("home")`）；`SnapshotView::Home` 携带
  合并后的最近条目（`Vec<RecentEntry>`），快照与实时共用同一统计/装配入口与同一视觉函数。
- 主页快照不携带滚动位置（现状）；快照里的清空按钮与静态文本按当前数据绘制，不响应交互。

## 3. 视觉规格

> 全部颜色/字号/圆角/间距取自 cpui theme 与 `ui::tokens`（禁裸值例外仅在本文明确给出的几何常量）；
> 界面字重统一 400（[typography](../../ui/typography.md)）。亮/暗主题同一口径。

### 3.1 布局（D1，对照 `briefs/222` 参考截图重排）

- 主区外层竖直滚动；内容列**外宽上限 468、左右内边距 24（净宽 420）、水平居中**（Winc 420 / Plinth
  412 的紧凑窄列）。内容组整体左对齐，无右侧悬挂列。
- 垂直：内容组居中偏上——顶部留白 = `max(48, (可用高 − 内容高) × 0.36)`，底部留白 =
  `max(60, 剩余 × 0.64)`；内容高超过可用高时顶部 48、底部 60，可滚动。
  可用高 = 主区高度（窗口高 − 顶栏 48）。实现用弹性留白（上下 spacer 按 0.36/0.64 分配），内容高度固定，
  无回填布局、不振荡。
- 组间距与节奏（对齐参考截图）：标识块高 **44** → 组间 **20** →「开始」组头高 **28** → 四行动作每行
  **32**（连续无行间隙）→ 组间 **20** →「最近」组头高 **28** → 最近行每行 **32**（连续）→ 快速打开入口行
  **32**（紧随列表/空态，无额外间隔）。参考截图量得：标题顶 209 / 版本 241 / 分组题 287 / 行距 32 / 组间 20。

### 3.2 标识区与分组标题

| 元素 | 规格 |
|---|---|
| 应用图标 logo | `assets/brand/aimio-md.png`（128×128，透明圆角）解码一次后按 **44×44** 绘制；左缘 x=内容左缘+**10**（与分组题、行图标槽左缘同列）；与文字块间隔 **12** |
| 应用名 | 文本 `Aimio-MD`（固定应用名，不走 i18n）；20px `foreground`；与 logo 垂直居中；在 logo 右侧 12（x=内容左缘+66） |
| 版本行 | `home-app-version`（`版本 0.1.0` / `Version 0.1.0`，版本取 `env!("CARGO_PKG_VERSION")`）；11px `muted_foreground`；与应用名间距 2、左缘同应用名（不再有副标题） |
| 分组标题 | 「开始」（`home-start-title`）/「最近」（`home-recent-title`）：行高 **28**、左缘 x=内容左缘+**10**、11px `muted_foreground`，垂直居中（对齐参考截图的分组题） |

### 3.3 列表行（动作行 / 最近行共用）

- 行宽 = 内容净宽 **420**、行高 **32**；高亮只在悬停/按下时出现：**铺满整行 420×32**、圆角
  `theme.radius_sm`（4）、悬停底 `row_fills(theme).0`、按下底 `row_fills(theme).1`（亮暗同口径，无选中态）。
- 行内容左缘：图标 `ICON_MD` **16** 居中于 **x=18**（矩形 x=10..26、垂直居中）；**文字左缘 x=36**；
  行右内侧 12 留白。行内容默认垂直居中。
- 色：图标默认 `muted_foreground`、悬停/按下 `foreground`；名称/动作文字 13px `foreground`；
  路径副文本与快捷键 11px `muted_foreground`。
- 动作行：图标/文字如上；右侧快捷键胶囊 = 文案 11px `muted_foreground` + 左右内边距 **7**、高 **20**、
  圆角 `theme.radius_sm`（4）、底色 `theme.secondary`，垂直居中，右缘 x=宽−**6**（625 内同列对齐）；
  文字按胶囊左缘 − 8 截断；`aria_role Button`（label = 动作文案，description = 键位）。
- 最近行：图标按 kind（文档 `FileText` / 工作区 `Folder`）；名称 13px `foreground` 单行尾部截断（最大宽 =
  420−12−36）；路径副文本 11px `muted_foreground` **紧随名称**（x=36+名称实测宽+**10**），剩余宽 ≤40 则
  不画，否则尾部截断；`aria_role Button`，label = 名称，description = 完整路径。点击命中无死角，整行可点。

### 3.4 最近组头与空态

- 组头行高 **28**：「最近」11px `muted_foreground`，左缘 x=内容左缘+**10**（与分组题同列）；
  右侧「清空」（`home-recent-clear`）11px `muted_foreground`、**右缘 x=宽−12**（热区宽 = 文字+16、
  高 28、右缘 x=宽−4）、悬停/按下 `foreground`；`aria_role Button`。无条目时不画「清空」。
- 空态：一行高 **32**，左缘 x=内容左缘+**10**，11px `muted_foreground`，文案 `home-recent-empty`；不画悬停底。

### 3.5 快速打开入口行（最近区下方）

- 与列表行同几何（宽 420、高 32、整行悬停高亮、`aria_role Button`）：图标 `Search` 16 居中 x=18；
  文案 `home-quick-open`（`快速打开…`）13px **`muted_foreground`**（悬停/按下 `foreground`），x=36；
  右侧快捷键胶囊同 §3.3（`quick_open` 当前键位，默认 `Ctrl+P`；未绑定不显示）。`aria_label` =
  `menu-quick-open`（`快速打开`），description = 键位。位于最近列表/空态之后（行距 32，无额外组间隙）。

### 3.6 亮暗 / 窄窗 / 动效

- 亮暗：全部走 theme token（`foreground` / `muted_foreground` / `secondary` / `row_fills`），无自定义色；
  深色下 `secondary` = `#2a2a2e`（`app_theme` 已定）。logo 为打包位图，亮暗同图。
- 窄窗：主区宽 < 468 时内容列随宽度收缩，保持左右 24 内边距；窗口矮时外层滚动，不出现横向溢出；
  名称截断、路径按剩余宽缩到 0（仅名称）、快捷键胶囊仍右对齐。顶栏/侧栏布局不变。
- 动效：行悬停即时（与侧栏一致，无过渡）；页面进出沿用现有页面转场；不做内容入场动画；
  `reduce_motion` 口径完全继承现有转场。

## 4. 数据与接口（后端优先，ADR-0016 / standards/11）

| 能力 | 归属 | 公开入口 | App 侧职责 |
|---|---|---|---|
| 最近工作区配置（结构/上限/去重/清空） | `aimio-config` | 见 §4.1 | 调用并 `save_config` |
| 最近文档+工作区合并装配、过滤、排序 | `aimio-workspace`（新 `recent` 模块） | 见 §4.2 | 取条目、渲染、点击编排 |
| 新建文档目录解析 | `aimio-workspace` | `new_document_dir`（§4.3） | 结果 `None` 时走选目录对话框 |
| 主页视觉/行绘制/清空按钮/动作接线/快照 | `aimio-app`（`workspace/home.rs`，超 600 行拆 `workspace/home/`） | — | 全部 UI 适配与编排 |

### 4.1 `aimio-config`

```rust
pub const RECENT_WORKSPACE_LIMIT: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentWorkspace {
    pub path: String,
    pub opened_at: u64, // Unix 秒
}

// Config 新增字段（serde(default)：缺字段按空 Vec；FORMAT_VERSION 不升，v6/v7 结构兼容）：
pub recent_workspaces: Vec<RecentWorkspace>,

impl Config {
    /// 记一次工作区访问：与 recent 同一路径归一规则（recent_key，Windows 大小写/斜杠视为同一条），
    /// 去重保留已入库原样写法、移到最前、截断到 RECENT_WORKSPACE_LIMIT。
    pub fn remember_workspace(&mut self, path: &str, opened_at: u64);
    /// 清空最近历史：同时清空 recent 与 recent_workspaces。
    pub fn clear_recent(&mut self);
}
```

- 去重实现复用 `remember_document_on` 同款（`remember_workspace_on(path, opened_at, windows)` 供双平台单测）。
- `aimio-workspace::path::normalize_config_paths` 同步规范化 `recent_workspaces`：路径文本规范化 + 按
  `path_dedupe_key` 去重（保留先出现条目），规则与 `workspaces`/`recent` 同款，写入 `changed`。
- `Config::from_legacy`/旧迁移路径无需搬新字段（默认空）。测试补：缺字段反序列化、去重（大小写/斜杠）、
  上限 20、`clear_recent` 同时清空两类、save/load 往返。

### 4.2 `aimio-workspace::recent`（新模块，lib.rs 重导出）

```rust
pub enum RecentKind { Document, Workspace }

pub struct RecentEntry {
    pub kind: RecentKind,
    pub path: PathBuf,
    pub name: String,     // 文档：文件名（含扩展名）；工作区：文件夹名（root_label）
    pub location: String, // 文档：父目录显示文本（可为空）；工作区：完整目录路径
    pub opened_at: u64,
}

/// 合并最近文档与最近工作区，过滤不存在项与不在 workspaces 内的工作区，按时间倒序取前 limit 条。
pub fn recent_entries(
    workspaces: &[PathBuf],
    recent: &[RecentDocument],
    recent_workspaces: &[RecentWorkspace],
    limit: usize,
) -> Vec<RecentEntry>;

/// 记工作区最近访问：取当前秒级时间戳（与 remember_document 同口径），写 config 并截断。
pub fn remember_workspace(config: &mut Config, path: &Path);
```

- 过滤：文档 `path.is_file()`；工作区 `path.is_dir()` 且与 `workspaces` 中某项路径相等（按工作区已规范化
  的原样比较，必要时 `same_path`）；排序 tiebreak 按 §2.4。
- 工作区条目 `name = root_label(&path)`（已有公开入口），`location = path.display().to_string()`；
  文档 `name = file_name`（失败回退 path 显示）、`location = parent().display()`。
- 单测：混合排序与同时间 tiebreak；失效文档/已移除工作区被滤掉；limit=8 截断；空输入空结果。

### 4.3 新建文档目录解析

```rust
/// 新建文档落点：活动工作区（存在且为目录）→ recent_workspaces 顺序首个存在目录 → None。
pub fn new_document_dir(
    active: Option<&Path>,
    recent_workspaces: &[RecentWorkspace],
) -> Option<PathBuf>;
```

### 4.4 App 侧接线

- **最近记录写入时机**（全部复用后端入口并落盘）：
  1. `workspace::sidebar::add_workspace`：加入后 `remember_workspace(&mut app.config, &root)`（已在该函数
     的 `save_config` 前合并）；
  2. `gallery::open`（或 `remember_access`）：当 `dir` 属于/等于某工作区根时记 `remember_workspace`
     （进入工作区宫格；含根视图点卡片、最近工作区条目、快速打开工作区结果）；沿用配置落盘节奏；
  3. `workspace::document::switch_to`：记最近文档的同一处同时 `remember_workspace` 其所属工作区根
     （已有 `workspace_root` 最长前缀匹配，178~187 行附近）；同帧写回尽量合并为一次 `save_config`；
  4. `sidebar::remove_workspace`：从 `recent_workspaces` 摘除该根及其子路径，保存；
  5. 主页「清空」：`config.clear_recent()` + `save_config` + `invalidate_recent_cache`。
- **主页数据**：`home::recent_entries(app)` 调 `aimio_workspace::recent_entries(&app.workspaces,
  &app.config.recent, &app.config.recent_workspaces, 8)`；实时渲染与 `SnapshotView::Home` 快照共用。
- **新建文档动作**：`home` 动作行与 `shell::shortcuts::handle_actions` 的 `Action::NewDocument` 共用
  `App::new_document_flow(ui)`：`new_document_dir(app.active_workspace, &recent_workspaces)` →
  `Some(dir)` 直接 `create_document(dir)`；`None` → `dialogs.open(ui, FileAction::NewDocumentIn,
  FileRequest::Folder)`。`FileAction` 新变体：`key() = "new-document-in"`、标题用
  `workspace-new-document`（去尾部 `…`）；`shell::prompts::collect_results` 处理：`add_workspace` →
  `create_document`。
- **最近行点击/清空**：见 §2.4；`home.rs` 超 600 行时拆 `workspace/home/{mod,view,rows}.rs`，不新开组。
- **i18n**：改 `crates/aimio-i18n/locales/{zh-CN,en-US}/workspace.ftl`（§5）。

## 5. i18n 文案（中英）

| key | zh-CN | en-US | 说明 |
|---|---|---|---|
| `home-app-version` | `版本 { $version }` | `Version { $version }` | 新增 |
| `home-start-title` | `开始` | `Start` | 新增（分组标题，重排时补充） |
| `home-quick-open` | `快速打开…` | `Quick open…` | 新增（最近区下方的入口行文案） |
| `home-recent-clear` | `清空` | `Clear` | 新增 |
| `home-recent-empty` | `还没有最近打开的文档或工作区` | `No recent documents or workspaces yet` | 修改现值 |
| `home-tagline` | — | — | 删除（参考截图无副标题，重排时移除） |
| `home-welcome-title` | — | — | 删除（仅旧主页使用） |
| `home-welcome-hint` | — | — | 删除 |
| `menu-quick-open` | `快速打开` | `Quick open` | 新增（动作名/快捷键页/弹层 aria，见 01） |

动作四行复用现有 `workspace-new-document` / `menu-open-file` / `workspace-add-folder` /
`workspace-settings`；快捷键文本走 `shell::menu::shortcut_text`；工作区名走 `root_label`。

## 6. 验收

- 单测：`aimio-config`（缺字段、去重、上限 20、`clear_recent`、往返）；`aimio-workspace::recent`
  （合并/排序/tiebreak/过滤/limit/空）；`new_document_dir`（活动优先/最近回退/无目录 None/目录失效跳过）；
  `normalize_config_paths` 覆盖 `recent_workspaces`。
- Harness 行为测试（对应方案 A2/A3/A4）：
  1. 主页显示 `Aimio-MD`、版本行、logo、分组标题「开始」「最近」、四行动作（文案+快捷键胶囊）、
     最近混排（文档/工作区图标、顺序、路径文本紧随名称）、快速打开入口行（在最近区下方）、空态与清空按钮显隐；
     布局测试锁定窄列 420、左对齐 x=10/x=36、行高 32、组间 20/组头 28、入口行紧接最近行。
  2. 点击最近工作区 → 宫格落在该工作区、主页快照淡出；点击最近文档 → 打开文档（现链路回归）。
  3. 点击「清空」→ 两类最近为空、列表空态、宫格最近访问排序缓存失效；重启后保持清空。
  4. 动作行：设置走页面转场；打开文件/添加文件夹请求对应系统对话框 key；新建文档有活动工作区直接
     创建并打开；无工作区时请求 `new-document-in` 选择文件夹，mock 选定后自动添加工作区并创建打开；
     取消无动作；`Ctrl+N` 在主页无工作区时走同一请求。
  5. 亮/暗主题 + 窄窗（如 900×640、700×560）离屏截图：`cargo run -p aimio-app --example shot -- --page
     home --out tmp/shots/... [--theme dark] [--path <文档样本>]` 逐项对照 §3；主页进出转场快照与实时一致。
- 手工：悬停/按下不跳动、路径截断、滚动、中英文切换、真实点击打开工作区与文档。

## 7. 风险与待决

| 项 | 类型 | 应对 |
|---|---|---|
| 清空最近连带清空宫格「最近访问」排序值 | 已知影响 | 语义一致；`clear_recent` 后 `invalidate_recent_cache`，验收 A3 断言 |
| 最近工作区写入时机遗漏 | 风险 | 收口到 §4.4 的四个入口 + 共享后端入口；Harness 覆盖各入口后最近刷新 |
| 工作区外部删除/配置膨胀 | 风险 | 装配过滤 + `normalize_config_paths` 去重清理；移除工作区时同步清理 |
| 主页内容在极矮窗口的垂直留白计算 | 风险 | 可用高不足时退化为顶部 48/底部 60 滚动；截图对照窄窗 |
| 收藏 | 待定 | 本轮不做，留 roadmap §3；后续可在「最近」上方加同款「收藏」分组（组头/行几何复用 §3.3/§3.4） |
