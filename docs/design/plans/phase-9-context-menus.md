# Phase 9：行与卡片的右键菜单 + 文件操作（Q-051 / Q-052）

- 状态：**已实施**（2026-12-07；Q-051 + Q-052 同轮；门禁绿，待所有者真机验收）
- 日期：2026-12-07
- 关联：[roadmap Q-051 / Q-052](../roadmap/00-roadmap.md) · [visual-baseline](../ui/visual-baseline.md) · 参考截图 `briefs/111/`
- 何时读：加行级动作、改菜单项集合、调菜单定位、做重命名 / 删除 / 新建 / 移动 / 副本时

## 1. 背景

Aimio 只有一个菜单：顶栏「更多」（`more_menu.rs`，挂在触发按钮下）。侧栏行没有行级动作；
宫格卡片的「…」直接执行「在资源管理器中显示」（`gallery_card.rs::reveal`），不是菜单。

所有者参照 quiet-md 截图提出：**右键与「…」是同一份菜单；侧栏与宫格对同一目标是同一份菜单；
工作区根 / 文件夹 / 文档的菜单项有区别**；第一版就包含文件操作。

quiet-md 机制（`render_row_menu` / `folder_row_menu` / `card_more`）：一个
`RowMenu { id, pos, corner, from }` 状态；右键 = 指针 + `TopLeft`，「…」= 按钮 bounds + 上下翻转；
（Aimio 实测行内子按钮的点击会被行 / 卡的打开动作吃掉，改为行尾 / 卡片角区域判定，见 §7）
渲染按目标类型分派三套菜单；浮层 `deferred(anchored().snap_to_window_with_margin(8))`。
**只借机制，不借菜单项**——quiet 的置顶 / 批量管理 / 下载 / 多窗口在 Aimio 没有对应能力，
照搬就是一排点了没反应的按钮（standards/10 §2）。

## 2. 目标与非目标

**目标**

- 三类目标（`Workspace` / `Folder` / `Document`）、四个入口（侧栏右键 / 侧栏「…」/
  宫格卡右键 / 宫格卡「…」）共用一份菜单定义。
- 同一目标在侧栏与宫格**逐项相同**（顺序、图标、可用性、分组）。
- 右键与「…」都在指针处展开（TopLeft）；浮层贴窗口边 8px（snap_to_window_with_margin）。
- 关闭：点外、`Esc`、点任一项、再点同一「…」；打开另一个是替换。
- 视觉复用「更多」面板：宽 208、项高 30、圆角 7、发丝线、手指光标、危险项红字。
- 文件操作：重命名、新建文档 / 文件夹、移动到工作区内目录、文档副本、删除到系统回收站。

**非目标**

- 置顶 / 批量管理 / 新窗口打开 / 下载子菜单：Aimio 没有这些能力。
- 应用内回收站与撤销栈：删除进系统回收站，恢复走系统。
- 菜单方向键导航、子菜单、长菜单滚动（最多 10 项）。
- 行内改名（第一版用对话框，行内编辑记 backlog）；文件夹副本（无进度界面）。

## 3. 产品形态

```text
侧栏行 / 宫格卡  ── 悬停淡入「…」，右键或「…」打开同一份菜单 ──▶
┌────────────────────────────┐
│ 打开 / 翻译这篇 / 导出 / 另存为 │  文档：动作组
│ ─────────────────────────  │
│ 重命名 / 创建副本 / 移动到…    │  文件操作组
│ ─────────────────────────  │
│ 在资源管理器中显示 / 复制路径   │  文件系统组
│ 删除                        │  红字，确认后进回收站
└────────────────────────────┘
```

文件夹 / 工作区根没有「打开 / 翻译 / 导出 / 另存为」组，改为「在宫格中打开 / 刷新 /
新建文档 / 新建文件夹」。**文件夹行 / 工作区根行与文件夹卡另有一个「+」**（气泡「新建」），
点开只有「新建文档 / 新建文件夹」两项。菜单出现时对应的「…」/「+」保持高亮。

## 4. 菜单项表

### 4.1 安全项（Q-051）

| 目标 | 项 | 条件 |
|---|---|---|
| 工作区根 | 在宫格中打开 / 刷新 / 新建文档 / 新建文件夹 / 从侧栏移除 | 移除仅改配置、不动磁盘；工作区数 ≥ 1 |
| 文件夹 | 在宫格中打开 / 刷新 / 新建文档 / 新建文件夹 | 新建要求目录可写 |
| 文档 | 打开 | 不是当前文档 |
| 文档 | 翻译这篇 | 仅当前文档；无 provider 时画灰（能力入口） |
| 文档 | 导出译文… / 另存为… | 仅当前文档；导出还要求已译 |
| 全部 | 在资源管理器中显示 / 复制路径 | 恒可用 |
| 文件夹 / 工作区根 | 行尾「+」（宫格文件夹卡右下） | 只有「新建文档 / 新建文件夹」（RowMenu.new_only） |

**「点了没反应」是缺陷**：不满足条件的项不生成，而不是画灰——唯一例外是「翻译这篇」。

### 4.2 文件操作项（Q-052）

| 目标 | 项 | 规则 |
|---|---|---|
| 文档 | 重命名 / 创建副本 / 移动到… / 删除 | §5.1 / §5.5 / §5.4 / §5.2 |
| 文件夹 | 重命名 / 移动到… / 删除 | 同上；移动排除自身与子孙 |
| 文件夹 | 创建副本 | 不做（非目标） |

危险项（删除）在最后一组，红字，与其它项之间一条发丝线。

## 5. 文件操作规则（Q-052）

### 5.1 重命名

`Dialog` + `Input`，预填文件名并全选主名；`Enter` 确认、`Esc` 取消。
校验（纯函数）：非空、无 `<>:"/\|?*` 与控制字符、不以 `.`/空格结尾、≤ 100 字符、
目标不存在（Windows 大小写不敏感，仅大小写变化用临时名两步）、文档保留 `.md`。
执行 `fs::rename` → 成功走 §5.6；失败把系统原因落到 `notice`（权限 / 占用 / 重名）。

### 5.2 删除（系统回收站）

确认框「将「xxx」移入回收站？」；文件夹文案说明「及其中的所有文件」。
执行 `trash::delete`（新增依赖，§10）——**不用 `fs::remove_file`**，删除必须可恢复。
成功后走 §5.6 并删该文档的译文缓存；当前文档被删则回空态。失败（占用 / 回收站不可用）
给原因，文件保持原样。

### 5.3 新建

文档：`未命名.md`、`未命名 2.md`…（取第一个不存在的名字），写空内容，重扫后
**打开并聚焦编辑器**。文件夹：`新建文件夹`、`新建文件夹 2`…。
目录不可写时项不生成；写失败仍给原因。

### 5.4 移动到

应用内弹窗列出**工作区内**目录树（复用侧栏树数据），文件夹排除自身与子孙。
执行 `fs::rename`；同名不覆盖（提示「目标已有同名文件」）；跨盘（`EXDEV`）提示
「暂不支持跨盘移动」；成功走 §5.6。

### 5.5 创建副本

文档：`主名 副本.md`、`主名 副本 2.md`…；复制磁盘字节（不含译文缓存）；不改变当前文档、
不自动打开。

### 5.6 状态迁移（改名 / 移动 / 删除共用）

路径前缀一变，下面这些都跟着走，漏一处就是「侧栏还是旧路径」：

| 状态 | 改名 / 移动 | 删除 |
|---|---|---|
| `document_path` | 前缀替换 | 命中则清空（回空态） |
| `workspaces` + `config.workspaces` | 前缀替换并落盘 | 命中则移除 |
| `config.recent` | 前缀替换并落盘 | 移除该文档 |
| `expanded` / `collapsing` | 前缀替换 | 移除该子树 |
| `gallery.stack` | 前缀替换；命中被删目录则回退父目录 | 同左 |
| `hovered_dir` / `pending_gallery_document` | 前缀替换 | 命中则清空 |
| 译文缓存 `<hash>.json` | 旧哈希文件 rename 到新哈希；失败静默（重译一次） | 删除文件 |

实现：纯函数 `map_path(path, from, to) -> Option<PathBuf>`（自身 / 子孙 → 新路径，无关 → None）
配单测；`App::rewrite_path_prefix` / `App::drop_path_prefix` 只调用它。

## 6. 数据与接口

```rust
pub(crate) enum MenuTarget { Workspace(PathBuf), Folder(PathBuf), Document(PathBuf) }

pub(crate) struct RowMenu {
    pub(crate) target: MenuTarget,
    pub(crate) origin: Point<Pixels>,      // 菜单锚点（指针位置）
    pub(crate) corner: Anchor,             // 固定 TopLeft：从指针右下展开
    pub(crate) from: Option<SharedString>, // Some(「…」id)：按钮保持高亮
}

pub(crate) enum MenuAction {
    OpenInGallery(PathBuf), Rescan, Reveal(PathBuf), CopyPath(PathBuf),
    NewDocument(PathBuf), NewFolder(PathBuf), RemoveWorkspace(PathBuf),
    OpenDocument(PathBuf), TranslateCurrent, ExportTranslationTo, SaveAs,
    Rename(PathBuf), Duplicate(PathBuf), MoveTo(PathBuf), Delete(PathBuf),
}

pub(crate) struct MenuEntry { action: MenuAction, label: Text, icon: IconName,
    enabled: bool, danger: bool, divider_after: bool }

pub(crate) struct MenuState { current_document: Option<PathBuf>, units_ready: bool,
    has_provider: bool, dir_count: usize, workspace_count: usize }

pub(crate) fn menu_items(target: &MenuTarget, state: &MenuState) -> Vec<MenuEntry>;
```

- `App` 新增 `menu_ui: MenuUi`（打开中的菜单、最近悬停行、刚打开菜单的时刻、菜单焦点）。
  对话框不存状态：动作触发时用 `window.open_dialog` / `open_alert_dialog` 直接进入窗口的
  dialog 层（重命名输入、删除确认、移动目录列表；见 `prompts.rs`）。
- `App::render` 末尾追加 `deferred(anchored().anchor(corner).position(origin)
  .snap_to_window_with_margin(px(8.)))` 一层（同「更多」优先级 2），根节点
  `.on_mouse_down_out`：点外关闭。
- 四个入口都走 `open_menu_at(target, 指针位置, from, ..)`；动作统一走
  `menu_action(action, window, cx)`，执行前先 `close_menu`（把焦点还给编辑器）。
- **「…」不挂按钮**：侧栏行尾 44px、宫格卡右上 / 右下角 24px 是判定区域，命中就在指针处
  展开菜单。原因见 §10（子元素按钮的点击会被行 / 卡的打开动作吃掉）。

## 7. 交互细节

- 右键：`on_mouse_down(Right)` → `stop_propagation`，不改选中、不打开文档；
  锚点 `ev.position`、`corner = TopLeft`。
- 「…」区域（侧栏行尾 44px / 宫格卡右上或右下角）：左键按下命中即开菜单并
  `stop_propagation`；紧跟着的那次 click 由 `menu_just_opened()`（300ms 内）抑制，
  不会顺带打开文档 / 目录。
- 「…」平时隐藏，鼠标进入该行（hovered_row）或按钮本身（按钮自带 .hover）时显示；
  按钮始终渲染（opacity 0），所以鼠标直接落在行尾也能点。
- 只存在一个 `menu`，打开即替换；点外 / `Esc` / 点任一项关闭，焦点还给编辑器。
- 删除用 `AlertDialog`，改名 / 移动用 `Dialog`；`Esc` 取消、`Enter` 确认。
- 所有磁盘失败走 `notice`（顶栏一行），不静默、不重试。

## 8. 落地文件

| 文件 | 改动 |
|---|---|
| `menu.rs`（新） | 类型 / `menu_items` / `map_path` / `MenuUi` / 打开与关闭 |
| `menu_view.rs`（新） | 菜单浮层渲染（从 `menu.rs` 拆出，守 600 行） |
| `menu_actions.rs`（新） | 导航类动作 + `reveal`（从 `menu.rs` 拆出） |
| `file_ops.rs`（新） | 名称生成、重名校验、改名 / 删除 / 新建 / 移动 / 副本执行、路径迁移 |
| `prompts.rs`（新） | 重命名输入、删除确认、移动目录列表（`window.open_dialog`） |
| `sidebar_row.rs`（新） | 行渲染、行尾「…」与行尾点击判定，从 `sidebar.rs` 拆出 |
| `sidebar.rs` / `gallery_card.rs` | 右键入口；行尾 / 卡片角判定；`reveal` 迁出 |
| `document.rs` | `clear_document`：删除当前文档后回空态 |
| `gallery.rs` | `GalleryState::invalidate`（路径变化后重建行） |
| `app.rs` | `menu_ui` 字段 + `render` 挂层 |
| `aimio-i18n` | 32 条双语文案（菜单项 + 对话框 + 失败原因） |
| `Cargo.toml` / standards/02 附录 A | 新增 `trash 5`（已登记） |

## 9. 验收（真机）

1. 侧栏文档行右键 / 「…」→ 菜单项与 §4 一致；两入口逐项相同；靠窗口底部的行点「…」时菜单贴边（snap 8px）。
2. 宫格文档卡右键 / 「…」→ 与侧栏同一文档逐项相同；文件夹卡 / 行给文件夹组；工作区根给根组。
3. 点外 / `Esc` / 再点同一「…」关闭；打开另一行是替换；菜单打开时滚轮不穿透。
4. 复制路径可粘贴；资源管理器定位并选中；「从侧栏移除」后 `config.json` 同步。
5. 改名当前文档：标题 / 面包屑 / recent 跟着变，译文缓存迁移后仍命中；
   改名目录：其下展开行与宫格栈路径同步。
6. 删除文档进回收站、可还原；当前文档删除后回空态、缓存文件消失；删除文件夹整目录进回收站，
   `expanded` / 宫格栈不残留。
7. 新建文档名称递增、写空内容、重扫后打开；新建文件夹同理。
8. 移动：状态迁移正确；同名冲突与跨盘各有提示；只读 / 占用 / 重名失败给原因且原文件不动。
9. 创建副本名称递增、字节一致、不自动打开。
10. 门禁：fmt / clippy `-D warnings` / `test --workspace --locked` / `check-size` /
    `check-secrets`；单测覆盖 `menu_items`（三类 × 当前文档与否）、`map_path`、
    名称生成、重名校验。

## 10. 风险、依赖与取舍

- **`trash` 依赖**（Windows 走 `IFileOperation`）：需过 standards/02 附录 A；备选
  `windows-sys` + `SHFileOperationW`。若不允许新增依赖，删除项降级为「在资源管理器中显示」。
- **gpui 行内子按钮收不到点击**（父元素的打开动作先命中）：所以「…」用行尾 / 卡片角区域判定，
  不做按钮自身的 on_click；点击后 300ms 抑制行 / 卡的打开动作（menu_just_opened）。
- **路径前缀迁移是主要风险**：一个状态漏迁移就出现旧路径；单测锁 `map_path`，验收第 5–8 条逐条看。
- 回收站不可用（网络盘等）只报错，不做永久删除兜底；跨盘移动不做「复制 + 删除」。
- 不做：行内改名、文件夹副本、撤销栈、应用内回收站、菜单键盘导航与子菜单。
- 未验证：macOS / Linux（`trash` 与 `reveal` 的 `cfg` 分支需各自环境）。

## 11. 决策

| 决策 | 理由 | 难逆转 |
|---|---|---|
| 右键与「…」只差锚点不差内容；一个 `RowMenu` + 一个 `menu_items(target, state)` 纯函数；同类型在侧栏与宫格完全一致 | 四处入口天然同步，不漂移；纯函数可单测 | 是 |
| 删除走系统回收站，不提供永久删除 | 没有版本历史，`fs::remove_file` 不可恢复 | 是 |
| 改名 / 移动 / 删除统一走路径前缀迁移 | 同一件事，各写一套必然漏 | 是 |
| 改名用对话框、移动用应用内目录列表 | 行内输入要改树行结构；gpui-pre 只选文件 | 否 |
| Q-051 与 Q-052 同轮实施（推翻「先安全项、后文件操作」的分批建议） | 所有者 2026-12-07 在设计评审时要求完整菜单；风险靠独立 `file_ops.rs`、只走回收站、单测锁迁移来控制 | 否 |
