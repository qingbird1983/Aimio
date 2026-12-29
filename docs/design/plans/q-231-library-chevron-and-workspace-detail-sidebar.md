# Q-231 资料库箭头热区收窄 + 工作区详情页左栏文件树

- 状态：已验收（2026-12-29 所有者实机验收通过；安装版已随 Q-234 批次重建，0.1.2 未升）
- 日期：2026-12-29
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1.1/§3 · [Phase-8 设计稿 00](../specs/phase-8/00-sidebar-sections.md) · [Phase-8 设计稿 01](../specs/phase-8/01-library-roots-and-reveal.md) · [ADR-0010](../adr/ADR-0010-sidebar-sections-and-custom-tree.md) · [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) · [ADR-0018](../adr/ADR-0018-gated-sidebar-sync-and-library-roots.md) · [component-standards](../ui/component-standards.md) · [standards/11](../standards/11-backend-first.md)
- 何时读：改侧栏「资料库」分区头的展开/收叠命中、工作区详情页左栏模式、工作区文件树行模型之前

## 1. 目标（所有者 2026-12-29 两条要求）

1. **资料库展开/收叠只认小三角；展开后只列工作区名**：侧栏「资料库」分区头的展开/收叠触发区域收窄到首列小三角（chevron 热区）；平时点击行本体只进入资料库根视图，不展开/收叠。小三角展开资料库后，下方显示已添加的工作区——**只显示工作区名，不显示文件树/无折叠**；点击工作区名即进入该工作区详情页（与点击宫格卡片跳转详情同一逻辑）。
2. **工作区详情页左栏 = 该工作区文件树**：点击工作区（资料库列表的工作区名 / 资料库根视图的工作区卡片·列表行）进入该工作区详情页时，左栏隐藏「主页 / 资料库」按钮，直接显示当前工作区文件树：
   - 第一行当前工作区名，**没有展开折叠功能**（无 chevron、悬停不换三角、点击不切换）；
   - 下方直接铺开该工作区根目录的全部文件夹与文件（根层不依赖展开状态）；
   - 有下层的文件夹点击可展开/收叠（沿用现有树行语义）。

本轮先按此设计改造出来，细节下一轮再调。

## 2. 交互规格

### 2.1 资料库分区头（需求 1）

| 操作 | 行为 |
|---|---|
| 点行本体（图标槽以外区域，含名称/空白/分组头图标区） | 进入资料库根视图（已在该视图则无操作）；**不改变** `library_expanded`、不切分组 |
| 点首列小三角热区 | 只切换 `library_expanded`（展开/收叠树），不换右栏、不改选中/分组；收起动画沿用 `motion::fold` |
| 行尾 `+` | 保持现状：添加文件夹对话框 |
| 键盘 Enter / Space 激活行 | 同「行本体」：进入资料库根视图（不切换展开；键盘展开能力留后续） |

- 热区：首列图标槽（`NAV_ICON_LEFT` 起 `nav_icon_slot` 宽 × 行高，约 18px 宽；视觉三角仍按现行「行悬停时图标槽换旋转三角」口径，不新增常驻三角）。热区外点击不再触发收叠。
- 与旧口径差异（取代 [设计稿 00](../specs/phase-8/00-sidebar-sections.md) §2.3.2 中「已在资料库分组时再点分组头 = 切换展开/折叠」）：行本体永远不进收叠；收叠只走小三角。

### 2.1b 资料库展开后的工作区列表（需求 1 续）

- 小三角展开后，下方只列出已添加的工作区名（`RowKind::Workspace { root, label }`）：无 chevron、悬停不换三角、点击不展开/折叠、不生成根目录/文件树子行；扫描与目录数据不在该列表按需加载。
- 空库/格式全不选提示、行尾 `+` 添加文件夹、右键工作区菜单保持现状；资料库根视图仍由点「资料库」行进（与展开状态互不影响）。
- 点工作区名 → 与资料库根视图点工作区卡片/列表行同一逻辑：右栏进入该工作区宫格（`gallery::open(工作区根)`），左栏进入工作区详情侧栏模式（`workspace_detail = Some(工作区根)`）。
- 文件树唯一去处 = 工作区详情页左栏；普通资料库列表不再有文件树与工作区手风琴。

### 2.2 工作区详情页左栏模式（需求 2）

**进入条件**：① 资料库根视图（`ActiveSurface::LibraryRoots`）点击工作区卡片/列表行；② 资料库列表展开后点击工作区名——两者同一逻辑（`gallery::open(工作区根)` 并置 `App.workspace_detail = Some(工作区根)`）。

**模式内左栏**：

- 隐藏「主页」「资料库」分区头（不生成行；行尾 `+` 随之不可达）；底部「设置」入口与顶部 48 对齐空行保留。
- 第 1 行：当前工作区名（`RowKind::WorkspaceDetailRoot`），图标 `FolderOpen`，不折叠（`merge_turn: None`）、无行尾动作；点击/键盘激活无操作；右键沿用工作区菜单（`MenuTarget::Workspace`），选中底色口径同普通树行（进入时选中根）。
- 第 2 行起：该工作区根目录条目直接铺开（`build_workspace_detail_rows` 不检查根是否在 `expanded`）；根层无展开动画，子目录展开/收叠沿用 `expanded` 与 `motion::fold`。**层级与竖线**：根目录条目与工作区名同列（不缩进、根层无引导竖线）；子目录起每级 +16，展开目录的子行在父目录图标列出现发丝竖线。
- 行交互沿用现有树语义：文件夹行点击展开/收叠并进入该目录宫格（右栏当前已是该目录宫格时只切换展开/收叠）；文件行打开文档；右键菜单不变。
- 空/态：无条目时只有工作区名行；格式全不选显示既有 `LibraryFormatEmpty` 提示行（点击进设置·显示）；扫描截断在工作区名行后提示同现有口径。
- 按需加载：`ensure_visible` / `ensure_expanded_loaded` 只在详情侧栏且侧栏可见时生效；根层始终按需加载（不写入 `expanded`），子目录展开状态仍记在 `expanded`。资料库普通列表不加载目录/文件树数据。

**保持 / 退出**：

| 场景 | 行为 |
|---|---|
| 工作区内下钻目录 / 打开文档 / 译文 / 查看器 | 保持详情侧栏模式（关联 `workspace_detail` 当前工作区） |
| 面包屑点「资料库」回根视图 | `enter_library_roots()` → 清 `workspace_detail`，恢复普通分区侧栏（资料库分组展开状态保持用户原值；选中清空） |
| 切到主页（`enter_home`） | 清 `workspace_detail` |
| 设置页进出 | 保留 `workspace_detail`（设置覆盖层不动侧栏语义） |
| 打开/进入其他工作区（文档或宫格） | 清 `workspace_detail`（不把旧工作区的树带进别的工作区页面） |
| 移除该工作区 | 清 `workspace_detail` |

- 详情模式下的右栏→侧栏同步：沿用 Phase-21 口径（右栏导航不自动联动侧栏），但侧栏树内点击/打开文档仍按现有链更新选中与展开；`sync_to` 的 `library_expanded` 门控改为「分组展开 **或** 详情模式生效」。
- 「定位到侧栏」（reveal）：目标属于当前详情工作区时直接展开祖先链 + 选中 + 滚动，不改 `library_expanded`；不在详情模式或目标在别的工作区时，进入目标工作区的详情侧栏再展开链 + 选中 + 滚动（右栏不跳转；原「展开资料库树」路径已无文件树可定位）。
- 转场/快照/顶栏：不新增 surface/view key；工作区详情右栏即既有工作区宫格/列表/文档，转场与面包屑不变。

## 3. 状态与后端归属（ADR-0016 / standards/11）

- `aimio-workspace::sidebar`（纯逻辑）：`build_rows(workspaces, library_expanded, library_share, formats_empty)` 减少为「分区头 + 工作区名列表」（无文件树，`RowKind::Workspace { root, label }`）；新增 `RowKind::WorkspaceDetailRoot { root, label, truncated }` 与 `build_workspace_detail_rows(root, scanned, expanded, shown, formats_empty)` 负责详情页文件树；无 UI 依赖，可单测。
- `aimio-app`（UI 适配）：`App.workspace_detail: Option<PathBuf>`（UI 瞬态，不持久化、不升配置版本）；`section.rs` 进出助手；`gallery::open` 由根视图卡片/列表行进入时置位、离开工作区时清除；`tree_actions::open_workspace_detail` 供资料库列表工作区名点击（同一点击逻辑）；`document`/`viewer` 打开文档工作区不符时清除；`sidebar/tree.rs` 按模式选行构建与分派点击（小三角热区命中）；`paint.rs` 绘制新行类型；`dir_cache.rs` 仅详情模式按需加载根层/子目录。
- 参考先例（只学思路，不复制代码）：Winc / plinth 的单工作区侧栏 = 当前工作区文件树（项目头行 + 树），与详情模式「隐藏全局分区、专注当前工作区树」同构；cpui 侧栏行保持现有自研行 + 虚拟列表实现，未新增补丁/依赖。

## 4. 未决细节（下一轮再调，本轮按默认口径实现）

1. 详情页首行工作区名是否需要点击动作（本轮详情页首行无操作，仅显示 + 当前选中底色）；普通资料库列表的工作区名点击 = 进详情页。
2. 其它进入工作区的入口是否也切到详情侧栏（主页「最近工作区」、快速打开、启动恢复文档、详情页内打开其他工作区文档后的返回）。
3. 详情模式内右栏导航是否联动侧栏展开/选中（本轮沿用 Phase-21 不联动）；面包屑是否补「资料库」返回段（文档页当前只能经目录→工作区宫格→面包屑返回根视图）。
4. 详情模式树是否只显示启用格式（本轮沿用显示格式过滤与 `FormatEmpty` 提示）；根行是否显示文档计数/截断提示细节。
5. 小三角热区的像素宽度与是否要做悬停高亮/折叠动画微调；键盘展开快捷键。
6. 切换工作区、退出详情后的侧栏展开状态记忆策略（本轮保留用户手动 `expanded` / `library_expanded`，仅为详情根按需加载不写 `expanded`）。

## 5. 交付形态与自验

- 交付：行模型单测（资料库只列工作区名无文件树；详情行构建：无分区头/根铺开/子目录折叠/格式空提示）+ Harness 行为测试（资料库行本体 vs 小三角热区；资料库列表无文件树、点工作区名进详情；点工作区卡片进入详情侧栏、根行不可折叠、子目录展开/收叠、面包屑退出）；同步更新既有测试与文档（设计稿 00 修订注记、roadmap、CHANGELOG、CONTEXT）。
- 自验：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；相关测试与全量测试；`scripts/check-size` / `scripts/check-secrets`。
- 边界：不新增依赖；不改 cpui 快照；不升版本号；不改安装包（验收通过后按惯例重建）。

## 6. 自验（2026-12-29）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；
  `aimio-workspace --lib` 86 passed（含新增模型单测）；`aimio-app --lib` 400 passed（含 roots/reveal/gate/list 用例）；
  相关集成套件 `layout` 55 / `sidebar_tree` 2 / `sidebar_standard` 3 / `gallery_list_view` 6 /
  `gallery_card_click` 1 / `title_bar_actions` 2 / `display_filter` 3 全过；全工作区 105 个 lib/集成 test target
  **1386 passed / 0 failed / 1 ignored**（其中 `aimio-workspace` 1 项路径别名测试假设系统 temp 在 `C:`，改在普通
  temp 下复跑 86 passed 全过，计入 1386）；doctests 通过；`scripts/check-size` 通过（3 项既有提醒）；
  `scripts/check-secrets` 通过（398 文件）。
- **环境绕行（failed → passed）**：本机当前环境拒绝 target 目录下 exe 写系统 temp / 仓库 `tmp/`（`PermissionDenied`）。
  全量用例把 test exe 复制到仓库根下 `target-scratch` 并以之为 `TEMP`/`TMP` 运行（含 `aimio-core.exe`
  子进程用例 `domains` 8 / `cli` 6 / `edit_export_batch` 13 全过）；`target-scratch` 已清理。
- **not run**：安装版重建（验收通过后按惯例）；git push / 发布；所有者实机 UI 走查。
