# Phase 16 设计稿：宫格 / 列表视图与排序

- 状态：已完成并验收（2026-12-22 所有者实机验收通过；见 [阶段报告](report.md)）
- 日期：2026-12-22
- 关联：[Phase-16 方案](../../plans/phase-16-gallery-list-view.md) ·
  [ADR-0016 UI 层零纯逻辑](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11 后端优先](../../standards/11-backend-first.md) ·
  [standards/10 UI 交付](../../standards/10-ui-delivery.md) ·
  [gallery-cards](../../ui/gallery-cards.md) · [typography](../../ui/typography.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · 参考截图 `briefs/333`
- 何时读：实施/验收 Phase-16（列表视图、显示菜单、排序与作用域、缩略图释放）或修改相关后端入口前。

## 1. 背景与目标

- 现状：宫格只有卡片网格；顶栏只有「+」「⋯」；扫描 `Entry` 无时间字段，排序写死「目录在前 + 名称
  不区分大小写」；缩略图常驻 `gallery_thumbs` 并配预取线程，拉宽拉窄窗口时卡片布局不够跟手。
- 目标：顶栏显示按钮切换 宫格/列表；列表视图不加载缩略图、低内存；排序（字段/方向/文件夹优先）
  与作用域（全局 / 仅此文件夹）持久化。对应方案验收 A2~A6。
- 不覆盖：表格/瀑布流视图、手动排序（拖拽）、类型排序、列显隐、侧栏树排序、宫格缩放跟手优化。

## 2. 后端归属判定（standards/11 §1.3）

| 能力 | 能否脱离 UI 运行/单测 | 归属 | 公开入口 | App 侧职责 |
|---|---|---|---|---|
| 扫描条目修改/创建时间采集 | 能 | `aimio-workspace::scan` | `Entry::{modified, created}` | 无（读字段） |
| 排序规则与排序函数、列表行模型、时间显示格式 | 能 | `aimio-gallery`（新 `sort` / `list` 模块） | `SortField`/`SortOrder`/`SortSpec`/`entries_from_sorted`/`ListRow`/`list_rows`/`format_time` | 取排序、调入口、渲染 |
| 视图模式 / 全局排序 / 每目录覆盖配置与查找 | 能 | `aimio-config`（新 `gallery` 模块） | `GalleryView`/`GallerySort`/`GallerySettings`/`Config::sort_for`/`set_sort_global`/`set_sort_folder`/`clear_folder_sort` | 菜单动作写配置并落盘 |
| 菜单分组标题/勾选/子菜单、列表渲染、点击动作、转场、缩略图清理 | 否（UI） | `aimio-app`（`ui/menu_system`、`gallery/list`、`gallery/rebuild`、`gallery/thumb`） | — | 全部 UI 适配与编排 |

## 3. 数据与接口定义

### 3.1 扫描条目时间（`aimio-workspace::scan`）

```rust
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    pub children: Vec<Entry>,
    /// 修改时间（Unix 秒）；metadata 失败为 None。
    pub modified: Option<u64>,
    /// 创建时间（Unix 秒）；平台不提供时回退 modified。
    pub created: Option<u64>,
}
```

- `read_dir` 已在循环内取 `symlink_metadata`，直接读取 `modified()/created()` 转 Unix 秒（不新增系统调用）。
- 目录与文件都填；既有测试的 `Entry` 字面量构造补 `modified: None, created: None`。

### 3.2 排序与列表行（`aimio-gallery`）

```rust
pub enum SortField { Title, Created, Modified, Accessed }
pub enum SortOrder { Asc, Desc }
pub struct SortSpec { pub field: SortField, pub order: SortOrder, pub folders_first: bool }
impl Default for SortSpec { /* Title + Asc + folders_first: true，与旧行为一致 */ }

/// 应用内最近打开时间查询（由 App 从 config.recent 构造；未命中 = None）。
pub type RecentLookup<'a> = &'a dyn Fn(&Path) -> Option<u64>;

pub struct GalleryEntry { /* 现有字段 + */ pub modified: Option<u64>, pub created: Option<u64>, pub accessed: Option<u64> }
pub struct ListRow { pub path: PathBuf, pub dir: bool, pub name: String, pub modified: Option<u64>, pub created: Option<u64>, pub accessed: Option<u64> }

pub fn entries_from_sorted(entries: &[Entry], sort: SortSpec, recent: RecentLookup<'_>) -> Vec<GalleryEntry>;
pub fn list_rows(entries: &[GalleryEntry]) -> Vec<ListRow>;
pub fn format_time(time: Option<LocalTime>, current_year: u16, locale: Locale) -> String;
pub struct LocalTime { pub year: u16, pub month: u16, pub day: u16, pub hour: u16, pub minute: u16 }
```

- `entries_from(entries)` 保留为默认排序（`SortSpec::default()` + 无 recent），旧调用方零改动；`entries_under`
  改走 `entries_under_sorted(visible, dir, sort, recent)`；**宫格与列表都经这一入口取排序后的条目**
  （宫格卡片顺序/前纸、列表行顺序同源，逻辑同一套）。
- 排序比较（`entries_from_sorted` 内部唯一实现）：
  1. `folders_first`：目录组恒在前（不随方向翻转）。
  2. 字段：`Title` 比较 `name.to_lowercase()`；时间字段比较 `Option<u64>`，`None` 组内恒在末尾
     （不随方向翻转）；`Asc`/`Desc` 只翻转 `Some` 值比较。
  3. tiebreak：`name.to_lowercase()` 升序 → 原名升序（保证确定性）。
- 文件夹卡前纸：对每个目录的 `children` 按同一 `SortSpec`（同 recent 查询）排序后取第一份 `.md`；
  层数不变。
- 列表行 `list_rows` 直接映射已排序的 `GalleryEntry`（不再排序），`name` 用 `display_name`。
- `format_time`：当年 `M月D日 HH:MM`（en: `Mon D HH:MM`），跨年带年份；`None` → `—`；纯函数接
  `LocalTime` 分解值与当前年份（单测覆盖格式与空值）；Unix 秒 → 本地时间由 app 平台层
  `gallery/list_snapshot.rs` 完成（Windows `FileTimeToLocalFileTime` + `FileTimeToSystemTime`，
  非 Windows 为 UTC 桩）。

### 3.3 配置（`aimio-config`，`FORMAT_VERSION` 不升）

```rust
pub enum GalleryView { Grid, List }               // 默认 Grid
pub enum GallerySortField { Title, Created, Modified, Accessed }
pub enum GallerySortOrder { Asc, Desc }
pub struct GallerySort { pub field: GallerySortField, pub order: GallerySortOrder, pub folders_first: bool }
pub struct GallerySettings { pub view: GalleryView, pub sort: GallerySort, pub folder_sorts: BTreeMap<String, GallerySort> }
```

- `Config` 新增 `pub gallery: GallerySettings`（`#[serde(default)]`；枚举用 `lenient_enum!` 坏值回退默认）。
- 目录 key：`folder_key(path)` = 去 `\\?\` 前缀 + 反斜杠统一 + ASCII 小写（零依赖纯函数）。
- 方法：`sort_for(dir) -> (GallerySort, bool /* 是否仅此文件夹覆盖 */)`；
  `set_sort_global(sort)`；`set_sort_folder(dir, sort)`；`clear_folder_sort(dir)`。
- 语义：有覆盖用覆盖；无覆盖用全局。菜单在「仅此文件夹」时改字段/方向/文件夹优先 → 写覆盖；
  子菜单「跟随全局」→ 清覆盖；子菜单选字段 → 以当前生效的方向/文件夹优先补全覆盖。

### 3.4 菜单动作（`aimio-app`）

```rust
enum GalleryMenuChoice {
    View(GalleryView),
    Field(SortField),
    Order(SortOrder),
    ToggleFoldersFirst,
    FollowGlobal,
    FolderField(SortField),
}
```

- 菜单勾选：当前视图；当前生效字段；当前生效方向；当前生效文件夹优先；子菜单「跟随全局」勾选 =
  当前目录无覆盖。
- 选 `View(List)`：写 `config.gallery.view` 落盘；本帧起 `prefetch::active_gallery_dir` 返回 `None`
  → 现有 `poll` 走目录解绑 `clear_all()` + `cancel()`；`gallery_scroll_reset = true`。
- 选 `View(Grid)`：写配置；`poll` 重新建任务按需生成缩略图；`gallery_scroll_reset = true`。
- 任何排序变更：写配置落盘 + 失效卡片/行缓存（键含排序）。

## 4. UI 规格（`aimio-app`）

### 4.1 顶栏按钮与菜单

- `gallery_actions` 顺序：「+」→ **视图按钮** → 「⋯」（再分隔线）。按钮 = `toolbar_button`，图标随当前
  视图：宫格 `IconName::Modules` / 列表 `IconName::List`；tooltip `workspace-gallery-display`（显示）。
- 顶栏显示按钮在宫格与列表两种视图下都在（同一个 `gallery_actions` 入口）；菜单与排序作用域对两种
  视图同时生效——排序改变后宫格卡片顺序与列表行顺序一起变。
- 菜单（`MenuBuilder` 扩展后，参照截图）：
  ```
  视图                       ← 分组标题（小字 muted，不可聚焦）
    宫格 ✓ / 列表 ✓
  ────
  排序                       ← 分组标题
    标题 / 创建时间 / 最近修改时间 / 最近访问时间（当前项 ✓）
  ────
    升序 / 降序（当前项 ✓）
    文件夹优先 ✓
  ────
    仅此文件夹 >              ← 子菜单行（右侧 ChevronRight）
        跟随全局 ✓ / 标题 / 创建时间 / 最近修改时间 / 最近访问时间
  ```
- 菜单系统扩展（`ui/menu_system.rs` + 面板绘制拆至 `ui/menu_panel.rs`）：`Item::checked(bool)` 行尾 ✓ 槽；`MenuBuilder::header(label)`
  分组标题；`MenuBuilder::submenu(label, |b| …)` 二级浮层（悬浮或点击展开，锚定父行右侧，选择后
  关闭整个菜单）；面板宽度计算计入 ✓ 槽位；外部点击/Esc 关闭二级与主菜单。

### 4.2 列表视图（`gallery/list.rs`；快照与本地时间在 `gallery/list_snapshot.rs`）

- **共用原则**：列表与宫格共用目录栈/面包屑、排序后的条目、点击动作、卡片/行菜单、转场骨架与缩略图
  清理；列表只替换内容区渲染形态，并**只跳过两处**：弹簧布局动效（不调用 `gallery_layout.update`，
  不因 `frame.moving` 补帧）与缩略图（不触碰 `ThumbStore`/`ThumbLayer`）。点击过程动效（转场）保留。
- 布局（主区 = 顶栏下方）：固定表头高 `40`，行高 `48`；高亮/分隔线左右缩进 `ROW_PAD = 24`，内容
  左缘再缩进 8（`CONTENT_LEFT = ROW_PAD + 8`）与右侧「⋯」图标留白对称，表头标题与行标题图标对齐。
  列：标题（弹性，图标 18 + 间隙 8 + 显示名，字号 `font_size + 1`）、修改时间、创建时间、最近访问
  （各宽 `160`，字号 `font_size`）、行尾「⋯」槽 `40`。表头文字 `font_size_sm + 1` muted；行标题墨色；
  时间列 muted。表头下分隔线与行间分隔线为 1px 发丝线（`border.alpha(0.6)`），左右缩进 `ROW_PAD`
  与内容对齐（两头不到头）；行悬停高亮左右缩进 `ROW_PAD`、上边留 1px、下边与分隔线之间留 1px。
- 响应式列：主区可用宽 ≥ 900 四列全显；700~900 隐藏「最近访问」；< 700 再隐藏「创建时间」。
- 表头点击排序：点任意列头 → 该字段生效（同字段点击切换升/降；新字段设升序）；作用域规则同菜单；
  当前排序列表头右侧显示箭头（`ChevronUp`/`ChevronDown`）。
- 行：悬停高亮高 = 行高 − 2、上下各留 1（`typography.md` §4）；图标 `Folder` / `FileText`；行尾「⋯」
  `icon_button`（常显 muted，悬停变深）。右键整行与「⋯」**与宫格共用同一份实现**（`card_menu_target`
  + `menu_items` + `show_card_menu`，菜单项与行为不另写一套）。
- 点击动作（与宫格完全一致，抽共享函数 `activate_item(app, dir, path)` 供宫格与列表共用）：
  - 文件夹：`gallery_stack.push(path)` + `gallery_scroll_reset = true` + `sync_tree(app)` +
    `transition::start(app)` → 逐级下钻；面包屑与侧栏树同步照旧。
  - 文档：`enter_library_content()` + `MainView::Document` + `open_document(path)` + 转场（`unsaved`
    挂起时不播）。
- 滚动：固定行高 + 视口窗口化——`ui.scroll()` 内 `column.h(total_h)`，只声明可见范围（首/末行 ± 2）
  的行，行 `absolute` 定位 `index * 48`；滚动偏移沿用 `gallery_scroll`；表头在滚动区外固定。
- 转场：列表沿用现有骨架（目标 `Live`，点击文件夹/文档与面包屑返回的进入/退出动效照旧保留）；
  行按下即登记转场意图（`transition::press`，与宫格卡片同口径），点击时 `activate_item` 起表；
  `snapshot_state` 支持列表（取前 `ceil(main_h/48)+1` 行，离屏渲染同一 `render_list`，不含缩略图）；
  列表模式 Exit 锚点回退主区中心。
- 空态：沿用现有空态（未选格式引导 / 无文档）。

### 4.3 缩略图释放

- `prefetch::active_gallery_dir(app)`：不在宫格页或 `config.gallery.view == List` 时返回 `None`；
  现有 `poll` 的目录解绑分支自动 `clear_all()` + `cancel()`，无需新状态。
- 列表渲染路径不创建 `ThumbLayer`、不访问 `gallery_thumbs`；回宫格后 `poll` 重建任务按需生成。
- `gallery/rebuild.rs`：宫格卡片缓存键增加 `SortSpec`（排序影响顺序与前纸）；列表行缓存
  `gallery_rows: Option<(PathBuf, u64, Locale, SortSpec, Vec<ListRow>)>`，键变即重建。

### 4.4 文案（`aimio-i18n`，中英同步）

`workspace-gallery-display`（显示）、`…-view-grid`（宫格）、`…-view-list`（列表）、
`…-sort-title`（标题）、`…-sort-created`（创建时间）、`…-sort-modified`（最近修改时间）、
`…-sort-accessed`（最近访问时间）、`…-col-modified`（修改时间）、`…-col-created`（创建时间）、
`…-col-accessed`（最近访问）、`…-sort-asc`（升序）、`…-sort-desc`（降序）、
`…-folders-first`（文件夹优先）、`…-this-folder`（仅此文件夹）、`…-follow-global`（跟随全局）、
`…-section-sort`（排序）、`…-section-view`（视图）。

## 5. 验收

| 方案验收 | 验证方式 |
|---|---|
| A1 门禁 | fmt / clippy / test / check-size / check-secrets |
| A2 顶栏与菜单 | Harness：按钮图标随视图；菜单勾选与配置一致；子菜单选「跟随全局」清覆盖；外部点击/Esc 关闭 |
| A3 列表视图 | Harness 离屏截图 + 布局断言：四列、行高 48、表头 40、窄窗隐藏列、时间格式与「—」 |
| A4 点击动作 | Harness：列表点文件夹进入下一级、面包屑返回；点文档打开；⋯/右键菜单项与卡片一致 |
| A5 排序与作用域 | 核心单测（字段/方向/空值/文件夹优先/tiebreak/前纸）+ 配置单测（每目录覆盖、坏值回退）+ Harness 重启往返 |
| A6 内存与流畅 | 单测断言切列表后 `cached_docs() == 0`、预取取消、弹簧布局不运行；点击/返回转场动效仍在；千项目录列表帧耗自测；切回宫格重建 |
| A7 文档同步 | roadmap、CHANGELOG、pages.md、阶段报告、CONTEXT |
| A8 所有者验收 | 实机走查 |

## 6. 风险

- 菜单子菜单是全局菜单系统的新能力，可能影响既有下拉/右键菜单：扩展时保持现有 API 默认行为，
  补菜单系统测试（展开、选择、外部点击/Esc 关闭、宽度计算）。
- `Entry` 加字段牵动多处测试构造：编译器逐个补齐；扫描时间读取复用已有 metadata。
- 千项目录列表窗口化需避免每帧全量重建行：行缓存按 `(目录, scan_epoch, 语言, 排序)` 键控。
- 列表转场快照与宫格快照共用骨架：仅新增列表分支，不改宫格既有路径。
- 自检：离屏后缀 `+list` 切到列表视图；`cargo xtask selfcheck --shots` 增加 `gallery+list` 自检图。

## 7. 待决问题

- 无（表格/瀑布流/拖拽/类型排序/列显隐已分流 backlog；宫格缩放跟手记 backlog）。
