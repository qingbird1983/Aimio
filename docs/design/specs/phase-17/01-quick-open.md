# Phase 17 设计稿 01：快速打开弹层

- 状态：已实现（2026-12-23，待所有者实机验收）· 设计定稿（2026-12-23 两轮 grilling 所有者确认“按推荐”）
- 日期：2026-12-23
- 关联：[Phase-17 方案](../../plans/phase-17-home-and-quick-open.md) ·
  [主页设计稿 00](00-home.md) ·
  [ADR-0016 UI 层零纯逻辑](../../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11 后端优先](../../standards/11-backend-first.md) ·
  [standards/10 UI 交付](../../standards/10-ui-delivery.md) ·
  [typography](../../ui/typography.md) · [icon-system](../../ui/icon-system.md) ·
  [layout-standards](../../ui/layout-standards.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · 参考截图 `briefs/222`
- 何时读：实施/验收快速打开弹层、`quick_open` 动作与快捷键、`aimio-workspace::quick_open`
  匹配排序，或修改根层浮层/遮罩/输入法处理前。

## 1. 背景与目标

- 现状：无快速打开/全局搜索/命令面板；已添加工作区的扫描树（`app.scanned`，每工作区上限
  `SCAN_MAX_ENTRIES = 50_000` 条）常驻内存，可零 IO 遍历；快捷键表无 `Ctrl+P` 绑定；根层已有
  菜单浮层（`ui.overlay(Place::Fill)` + 透明遮罩）与对话框遮罩 token `theme.scrim`。
- 目标：新增**快速打开**——主页入口与 `Ctrl+P` 呼出居中偏上弹层，搜索已添加工作区的文档与工作区；
  空查询显示与主页同源的最近；分词 AND + 文件名/连续优先匹配；键盘/鼠标完整操作；IME 安全。
- 覆盖验收：方案 A5（快速打开交互）、A6（边界/性能）中的快速打开部分。

## 2. 交互口径（已确认，不重议）

### 2.1 入口与快捷键

- 新动作 `Action::QuickOpen = "quick-open"`；`DEFS` 定义
  `Def { id: "quick_open", label: "menu-quick-open", group: Group::App, default: "mod-p", action: Action::QuickOpen }`
  （设置 › 快捷键 App 分组显示「快速打开 / Ctrl+P」，可录制、冲突检测与重置沿用现有机制）。
- 入口只有两处：主页最近区下方的快速打开入口行点击（[00-home §2.5](00-home.md)）；全局快捷键 `Ctrl+P`（或用户录制键位）。
  顶栏、侧栏、菜单不另加入口。
- 允许打开的上下文：`main_view != MainView::Settings`、`app.unsaved.is_none()`、无挂起 prompt
  （重命名/删除/移动/覆盖确认等）、`Dialogs` 无在途系统对话框；否则 `Ctrl+P` 忽略。弹层打开期间再按
  `Ctrl+P` 关闭（toggle）；弹层打开期间**其它全局快捷键不执行**（`handle_actions` 遇 `quick_open_open`
  直接返回，只允许关闭 toggle），按键由弹层处理。
- 开放条件不成立时主页入口无需处理（主页天然满足）。

### 2.2 弹层状态与按键

- 状态平铺在 `App`（无新状态机）：`quick_open_open: bool`、`quick_open_query: String`、
  `quick_open_selected: usize`、`quick_open_scroll: f32`；缓存字段（索引与最近一次查询结果）见 §5。
- 打开：清空 query、selected=0、scroll=0；输入框自动取焦并保持焦点（点击结果行后焦点回输入框）。
- 关闭：Esc / 点击遮罩 / 再次 `Ctrl+P` / 打开结果后自动关闭；关闭时清空 query/selected/scroll 并
  `ui.clear_focus()`；下次打开从空白开始。
- 键盘（弹层内消费并阻断底层）：`Esc` 关闭；`↑`/`↓` 移动选中（到边界停住不循环）；`Enter` 打开当前
  选中；滚轮滚动结果列表；**输入法组合输入期间 `Enter` 不触发打开**（实现按 cpui 官方 IME 组合态/
  提交判定处理，见 §8）；Tab 不拦截。
- 鼠标：悬停行显示悬停底（不改变键盘选中项）；左键点击行直接打开；点击遮罩关闭；点击卡片空白不关闭。
- 选中项始终滚入可见（见 §5）；列表滚动条走官方 `ui.scroll()`（条宽/悬停/layout-standards 默认）。

### 2.3 结果来源与打开行为

- 非空查询：`quick_open::search(entries, query, 50)`；`entries` 来自已添加工作区（每个工作区一条
  Workspace 根 + 扫描树内全部 `.md`/`.markdown` 文件）。**不含**：正文全文、设置项、命令面板、拼音/
  首字母缩写、未添加进资料库的磁盘目录。
- 空查询：调 `aimio_workspace::recent_entries(..., 8)`（与主页最近同源：文档 + 工作区混排、过滤
  不存在项，见 [00-home §2.4/§4.2](00-home.md)），经 `quick_open::recent_hits` 转为同构命中（不标色）；
  只显示一个「最近」分组；**不列全部文件**。最近可能含单独打开的外部文档（与主页一致，打开正常）。
- 空态：无匹配（非空查询）→ `quick-open-empty`；无工作区且无最近（空查询）→ `quick-open-no-workspaces`
  （仍显示最近外部文档？无工作区但最近有外部文档时照常显示最近分组）；扫描截断的工作区只搜已扫到的。
- 截断：命中总数 > 50 时只显示前 50 条，脚注右侧显示 `quick-open-limit`。
- 打开选中项（先关闭弹层，按 `entry.kind`）：
  - `Document` → `app.open_document(path)`：未保存改动照旧挂起三选确认（`open_document` 现有逻辑，
    弹层已关）；读取失败走现有失败页；打开后切回资料库内容层与现有页面转场；侧栏联动按 ADR-0018 分档。
  - `Workspace` → `crate::gallery::open(app, path)`：进入该工作区宫格（现有转场、访问记录、按
    ADR-0018 分档联动侧栏），并记入最近工作区（00-home §4.4）。
- 渲染位置：`shell/title_bar.rs::root` 末尾（`left_actions` 之后）调用 `shell::quick_open::render(app, ui)`，
  置于根层直接子处（Q-189 根层纪律），盖过侧栏/设置页/转场位图/窗口控件。

## 3. 视觉规格

> 颜色/字号/圆角取自 theme 与 `ui::tokens`；界面字重一律 400；亮/暗同口径。

### 3.1 遮罩与卡片（D2，2026-12-23 已确认）

- 遮罩：全屏 `Place::Fill`，颜色 `theme.scrim`（与 cpui 对话框同 token，已含亮暗差异），入场透明度
  随进度 0→1；点击/右键遮罩关闭，事件不穿透底层。
- 卡片：宽 `min(640, window_w − 48)`，水平居中；顶端 `max(48, window_h × 0.10)`（居中偏上）；
  最大高 `min(480, window_h − 96)`；圆角 `theme.radius_lg`（12）、底色 `theme.surface`、
  1px `theme.border`、阴影与菜单面板同规格（`shadow(16, 4, theme.shadow)`）。
- 三段结构：输入行 48 + 1px 分隔线（`theme.border`）+ 结果区（最大高 = 卡片最大高 − 48 − 1 − 28 − 1）
  + 1px 分隔线 + 脚注行 28。结果区实际高度按内容收缩：空态固定 **88**；有结果时 = 分组头高（仅空查询
  最近有，见 §3.4）+ 行数 × 44，上限截到结果区最大高（超出滚动）。
- 动效：打开淡入 120ms（透明度曲线，用现有 `ui::motion` 原语，不自造；`reduce_motion` / `motion == 0`
  直接终态），不做位移；关闭立即（无退场）。卡片不随输入改变宽度，只随结果数改变高度（下一帧布局，
  不做高度动画）。

### 3.2 输入行

- 高 48；左内边距 14；`Search` 图标 16 `muted_foreground`；间隔 8；右侧内边距 12。
- 输入框复用 cpui `ui.text_input(&mut app.quick_open_query)`：`.placeholder(quick-open-placeholder)`、
  `.unframed()`（去边框/底色；若 `.unframed()` 与 `.icon()` 组合不可用则用外部 `icons::icon` 画左侧
  图标，不新造输入框）、`focus_ring(false)`、字号 13、内容 `foreground`、占位 `muted_foreground`、填满
  剩余宽度；保留官方 caret/选区/IME/剪贴板。打开首帧自动聚焦。

### 3.3 结果行

- 行高 **44**；宽 = 卡片宽（左右各 6 外边距给高亮）；高亮左右缩进 6、上下 1（高 42）、圆角
  `theme.radius_sm`（4）；悬停底 `row_fills(theme).0`、键盘选中底 `row_fills(theme).1`（亮暗同口径）。
- 行内容：左内边距 14；图标槽 18（`nav_icon_slot`）位于行内 x=14 → 绝对 x=20；字形 16（`ICON_MD`）在槽内
  居中，默认 `muted_foreground`、悬停/选中 `foreground`；图标（文档 `FileText` / 工作区 `Folder`）；
  间隔 8 → 文字块左缘 x=40（相对行）。
- 文字两行：第一行名称 13px `foreground`（命中字符用 `theme.accent` 着色、**不加粗**）；第二行副文本
  11px `muted_foreground`（文档 = 父目录；工作区 = 完整路径）；两行行高约 18 + 15，垂直居中；
  名称/副文本均单行尾部截断，最大宽 = 行宽 − 40 − 14；名称与副文本之间无额外 gap（自然 2~3px）。
- 行 `aria_role Button`，label = 名称，description = 副文本；整行可点。`on_click` 立即打开。

### 3.4 分组头与空态

- 「最近」分组头（仅空查询且最近非空）：高 30（上 6 下 0，文字居中）；左缘 x=20（与行图标槽左缘对齐），
  11px `muted_foreground`，文案 `quick-open-recent`；不参与选中/不计入行偏移（滚动偏移含组头高
  `GROUP_HEADER = 30`，仅空查询）。
- 空态区高 88：水平/垂直居中 11px `muted_foreground` 文案（§2.3）；无行高亮。

### 3.5 脚注行

- 高 28；左内边距 14；11px `muted_foreground`，文案 `quick-open-footer`
  （`↑↓ 选择 · Enter 打开 · Esc 关闭` / `↑↓ Select · Enter Open · Esc Close`）；右侧内边距 14：
  仅当截断时显示 `quick-open-limit`（11px `muted_foreground`，右对齐）。顶部 1px `theme.border`。

## 4. 后端接口与匹配规则（`aimio-workspace::quick_open`，lib.rs 重导出）

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickOpenKind { Document, Workspace }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickOpenEntry {
    pub kind: QuickOpenKind,
    pub path: PathBuf,
    pub name: String,     // 文档：文件名（含扩展名）；工作区：root_label
    pub location: String, // 文档：父目录显示文本；工作区：完整目录路径
}

/// 从已添加工作区与扫描树收集条目（零 IO）：每个工作区一条 Workspace；扫描树内每个
/// .md/.markdown 文件一条 Document；按路径去重；顺序 = workspaces 配置顺序，工作区在前，
/// 各工作区文件按扫描树顺序。工作区缺失扫描结果时仍列工作区条目。
pub fn collect_entries(
    workspaces: &[PathBuf],
    scanned: &[(PathBuf, ScanOutcome)],
) -> Vec<QuickOpenEntry>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickOpenHit {
    pub entry: QuickOpenEntry,
    /// name 原文字节区间（字符边界、升序、不重叠、合并相邻）；location 命中不标色。
    pub name_ranges: Vec<std::ops::Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickOpenResults {
    pub hits: Vec<QuickOpenHit>,
    pub truncated: bool, // 命中总数 > limit
}

/// 非空查询匹配并排序，返回前 limit 条；空/纯空白查询返回空结果。
pub fn search(entries: &[QuickOpenEntry], query: &str, limit: usize) -> QuickOpenResults;

/// 最近分组：把 [00-home §4.2](00-home.md) 的 `RecentEntry` 转为同构命中（name_ranges 空）。
pub fn recent_hits(recent: &[crate::recent::RecentEntry]) -> Vec<QuickOpenHit>;
```

### 4.1 匹配与排序（D3，2026-12-23 已确认）

1. 查询规范化：`trim()` 后按 Unicode 空白分词（`split_whitespace`）；每词小写化；全空 → 空查询路径。
2. 字符映射：对 `name`/`location` 逐字符小写化并保留原文字节区间（避免 `ß` 等大小写长度变化错位）；
   匹配用字符序列比较，ranges 映射回原文。
3. 每个 token 分别在 `name` 与 `location` 中找最佳匹配：
   - 连续子串命中：tier = 0（name）/ 2（location），score = 首个命中的字符下标；
   - 不连续（按顺序的子序列）命中：tier = 1（name）/ 3（location），score = 1000 + 首个命中的字符下标；
   - 取两者更优（tier 低优先，再 score 低）；都不命中 → 该条目淘汰。
   - 所有 token 都必须命中（AND）。
4. 排序键（升序）：`worst_tier`（各 token tier 最大值）→ `tier_sum` → `score_sum` → `name` 字符数 →
   `location` 字符数 → `name`+`location` 小写字典序 → `path` 原文；保证确定性。
5. `name_ranges`：对每个 token，若在 `name` 中有命中，取其首选方式（连续优先）的命中字符区间：
   连续命中一个区间，分散命中逐字符区间，最后去重合并相邻/重叠；路径命中不标色。
6. `limit` 截断：排序后取前 `limit` 条；`truncated = 命中总数 > limit`。上限由调用方传 50。

单测：空/空白查询；分词 AND；大小写不敏感；连续优先于分散；文件名优先于路径；多词 tier/score 累加；
截断与 `truncated`；ranges 字符边界/合并/中文命中；工作区条目匹配；空条目；同分 tiebreak 确定性；
`recent_hits` 转换；`collect_entries` 去重/空扫描/顺序。

## 5. App 侧接线

- **动作与处理**（`shell/shortcuts_defs.rs` / `shell/shortcuts.rs`）：
  - `Action::QuickOpen` + `DEFS` 项见 §2.1；`handle_actions` 开头：`if app.quick_open_open { if
    ui.action(Action::QuickOpen) { close_quick_open(app, ui); } return; }`（弹层开时阻断其它全局动作）；
    `ui.action(Action::QuickOpen)` 且满足 §2.1 条件时 `open_quick_open(app, ui)`。
  - `open_quick_open`：open=true，query/selected/scroll 归零，请求重绘；渲染帧输入框 autofocus。
  - `close_quick_open`：清状态 + `ui.clear_focus()`。
- **模块**：新增 `crates/aimio-app/src/shell/quick_open.rs`（渲染 + 按键/鼠标；超 600 行可拆
  `shell/quick_open/{mod,view,input}.rs`），不新开目录组；`shell/mod.rs` 登记。
- **状态与缓存**（平铺 `App`，不新增状态机）：
  - `quick_open_open: bool`、`quick_open_query: String`、`quick_open_selected: usize`、
    `quick_open_scroll: f32`；
  - 缓存：`quick_open_entries: Vec<QuickOpenEntry>` + `quick_open_entries_gen: (u64 /*scan_generation*/,
    usize /*workspaces.len()*/)`，打开或代次变化时重建；`quick_open_hits: Vec<QuickOpenHit>` +
    `quick_open_cache_query: String` + `quick_open_cache_gen: u64` + `quick_open_truncated: bool`；
    query 变化/索引代次变化/刚打开时重算（不每帧匹配）。
  - 数据读取：`workspaces = &app.workspaces`、`scanned = &app.scanned`、`config.recent` /
    `config.recent_workspaces`；不在渲染闭包里借 `App`（先取数据/结果再声明 UI，遵守借用纪律）。
- **每帧渲染流程**（`shell/quick_open.rs::render`）：
  1. `!app.quick_open_open` → return。
  2. 空查询（`trim().is_empty()`）：最近 = `recent_entries(&app.workspaces, &app.config.recent,
     &app.config.recent_workspaces, 8)` → `recent_hits`；`truncated=false`；`group_header = true`。
     非空：按缓存条件重算 `search(&app.quick_open_entries, query, 50)`（重算时 selected=0、scroll=0）。
  3. 声明遮罩 `ui.overlay(Place::Fill)`（`theme.scrim`、透明度=入场进度、canvas 接按下/右键 → 关闭）；
     声明卡片（计算宽/高/坐标，`ui.overlay(Place::At(x, y))` 或 Fill 居中容器，样式见 §3.1）。
  4. 输入行：`ui.text_input(&mut app.quick_open_query).unframed().placeholder(...)` 等（§3.2）；
     query 变更于同一帧重算命中并回写缓存（下一帧列表更新；或输入后置脏标记立即重算，二选一保持
     无闪烁）。
  5. 结果区：`ui.scroll()` 容器（最大高 = §3.1 结果区高，滚动条官方默认）；按数据声明分组头/行
     （最多 50 行，全声明，不做窗口化）；行点击 → 打开。空态居中文本。
  6. 脚注行。
  7. 按键处理（在遮罩声明后统一处理并 `ui.take_key`）：`Escape` → 关闭；`ArrowDown`/`ArrowUp` →
     selected = (selected ± 1).clamp(0, len−1)（len=0 时不移动）；`Enter`（非 IME 组合）→ 打开选中项；
     选中移动后调整滚动偏移（`ui.set_scroll_offset(&area, target)`）；每帧 `ui.scroll_offset(&area)`
     回写 `app.quick_open_scroll`。
      - 选中可见：行顶 `row_top = header_h + selected × 44`（header_h = 分组头高 30 或 0），
        行底 `row_bottom = row_top + 44`；viewport = 结果区高；`row_top < scroll` → `target = row_top`；
        `row_bottom > scroll + viewport` → `target = row_bottom − viewport`；clamp 到
        `[0, content_h − viewport]`。
  8. 打开选中项：克隆 `entry` → `close_quick_open` → 按 §2.3 调 `open_document` 或 `gallery::open`。
- **领取系统事件**：弹层打开期间底层页面不接收点击（遮罩 canvas 接住并标记 outside 后关闭）；滚轮落在
  结果区由 scroll 消费，落在卡片内其它区/遮罩不滚动底层。
- **离屏样本**：`boot::offscreen` 支持 `page = "quick-open"`（进入主页并打开弹层、预置最近与样本工作区/
  文档），供 `cargo run -p aimio-app --example shot -- --page quick-open [--path …] [--theme dark]` 目测；
  或在 Harness 测试截图同口径。

## 6. i18n 文案（中英）

| key | zh-CN | en-US | 说明 |
|---|---|---|---|
| `menu-quick-open` | `快速打开` | `Quick open` | 动作名 / 快捷键页 / 弹层 aria（同时用于 00-home 入口 aria） |
| `quick-open-placeholder` | `搜索文档与工作区…` | `Search documents and workspaces…` | 输入框占位 |
| `quick-open-recent` | `最近` | `Recent` | 空查询分组头 |
| `quick-open-empty` | `没有匹配的文档或工作区` | `No matching documents or workspaces` | 无匹配空态 |
| `quick-open-no-workspaces` | `还没有可搜索的文档。先在侧栏「资料库」行尾 + 添加文件夹` | `No documents to search yet. Add a folder with + on the Library row.` | 空库空态 |
| `quick-open-footer` | `↑↓ 选择 · Enter 打开 · Esc 关闭` | `↑↓ Select · Enter Open · Esc Close` | 脚注键位提示 |
| `quick-open-limit` | `仅显示前 50 条，继续输入缩小范围` | `Showing the first 50 matches; keep typing to narrow down` | 截断提示 |

文案放 `crates/aimio-i18n/locales/{zh-CN,en-US}/workspace.ftl`（与主页同文件）。

## 7. 验收

- 单测：`aimio-workspace::quick_open`（§4.1 列表）；`collect_entries`；`recent_hits`。
- Harness 行为测试（方案 A5/A6）：
  1. 入口：主页点击最近区下方的快速打开入口行打开弹层；主页/文档/宫格按 `Ctrl+P` 打开；设置页、未保存确认挂起时不打开；
     弹层打开期间 `Ctrl+S`/`Ctrl+N` 等不执行、再按 `Ctrl+P` 关闭。
  2. 空查询：显示「最近」分组头 + 最近文档/工作区（≤8、顺序与主页一致、过滤失效）；无最近/无工作区为空态。
  3. 匹配：输入过滤实时更新、命中名称文本带 accent 分段（或断言命中集合/顺序）、大小写不敏感、分词 AND、
     文件名优先；> 50 条显示截断提示；无匹配空态。
  4. 键盘与鼠标：↑↓ 边界停住并滚入可见、Enter 打开文档/工作区、Esc 关闭、点击遮罩关闭、点击行打开、
     鼠标悬停不移动键盘选中。
  5. 打开边界：选中文档有未保存改动 → 弹层先关、随后出现三选确认；工作区打开进入宫格并走转场与侧栏
     分档联动；弹层关闭后 query 清空、焦点清理、底层页面恢复完整快捷键。
  6. 视觉：`shot --page quick-open` 亮/暗 + 窄窗（如 700×560）对照 §3；111 行内对照行高/图标/脚注；
     `reduce_motion` 直显；IME 组合输入 Enter 不误触发（手测微软拼音 + 行为测试如可模拟）。
- 手工：真实 `Ctrl+P`、中文输入查询、滚轮（结果区滚动/底层不动）、点击遮罩、切换亮暗。

## 8. 风险与待决

| 项 | 类型 | 应对 |
|---|---|---|
| 每工作区 50,000 条 × 多词匹配超出 8ms/次预算 | 风险 | `search` 纯函数 + 50k 样本实测记阶段报告；超预算先缓存条目表/小写化预计算，再考虑后台线程 + `ui.waker()`（记 backlog，不预建） |
| 输入法组合输入期间 Enter 被当作打开 | 风险 | 复用 cpui `TextInput`；实现前查官方组合态/提交判定（`ui.input()` 组合字段或控件的提交回调），组合期跳过 Enter；手测微软拼音并补测试 |
| `text_input().unframed()` 与图标/自动聚焦组合行为 | 风险 | 以 cpui 官方 API 为准（`.unframed()`、`.autofocus()`、`.placeholder()`）；图标不可组合时用外部 `icons::icon`；不新造输入框 |
| 遮罩/浮层层级与底层点击、滚轮穿透 | 风险 | 弹层挂 `title_bar::root` 末端 + `ui.overlay(Place::Fill)` 遮罩 canvas 消费指针；Harness 验证点击遮罩不触发底层、打开后底层快捷键失效 |
| 最近含外部文档（未添加工作区） | 预期行为 | 与主页最近同源；非空查询只搜已添加工作区；设计已说明，不视为缺陷 |
| 全文搜索 / 命令面板 / 收藏 | 待定 | 本轮不做；需要时另立项（收藏已在 roadmap §3） |
