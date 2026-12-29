# Q-234 工作区详情首行胶囊底色 / 切换面板对齐与过滤 / 首行工具区（刷新·折叠·更多菜单）

- 状态：实现完成（待所有者实机验收；细节下一轮调）
- 日期：2026-12-29
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1.1 / §4 · [Q-233](q-233-workspace-color-badges-and-switcher.md) ·
  [Q-231](q-231-library-chevron-and-workspace-detail-sidebar.md) · [component-standards](../ui/component-standards.md) ·
  [icon-system](../ui/icon-system.md) · [motion-standards](../ui/motion-standards.md) ·
  [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) · [standards/11](../standards/11-backend-first.md)
- 当时背景：Q-233 已加工作区标识色与切换下拉（面板列出全部工作区）；所有者 2026-12-29 实机走查后提出调整，并两次补充右侧按钮与更多菜单口径。

## 1. 目标（所有者 2026-12-29 反馈）

1. **详情首行工作区名胶囊**：小三角（`ChevronDown`）连同悬停/选中底色向左缩短到工作区名文字之后，胶囊宽度按工作区名实际文字长度计算（徽标 + 间隔 + 名字 + 小三角），不再铺满整行。
2. **下拉面板对齐**：工作区切换面板向右移动，左缘与工作区名胶囊（底色）左对齐。
3. **面板过滤当前项**：下拉面板不列出当前已选（详情页所在）工作区。
4. **首行右侧工具区**（靠右对齐，从左到右）：
   - **刷新**按钮：点击对当前工作区目录重新扫描并刷新一次；点击带**旋转动效**（不知道刷新状态会反馈不清）。
   - **折叠所有目录**按钮：把下面文件树里展开的所有目录一次性全部折叠，回到平铺的根目录。
   - **三点菜单**按钮：点击弹出面板，安排常见菜单项：**新建文件** / **新建文件夹** / **复制当前目录路径** / **从资源管理器打开**。

## 2. 行为规格

### 2.1 详情首行胶囊（`paint.rs::render_row` + `PaintRow.pill`）

| 项 | 规则 |
|---|---|
| 胶囊内容 | 左内边距 8 + 徽标槽 18 + 间隔 4 + 工作区名 + （截断提示） +（小三角前间隔 4 + `ICON_SM` 12）+ 右内边距 8 |
| 宽度 | 按主题字号 `Font::ui(theme.font_size)` 实测工作区名宽度，加上上列固定件；上限 = 侧栏宽 − 左缘 14 − 右内边距 8 − 按钮组 76（24×3 + 2×2）− 间距 8，超长时文字截断 |
| 底色 | 悬停（`nav_fill(0.5)`）/ 选中（`nav_fill(1.0)` 共享块段）只铺胶囊宽，左缘 `NAV_PAD_X`=14；不再整行铺满 |
| 小三角 | 紧跟名字（截断提示）后 4px，仍在胶囊内；不再推到行尾 |
| 右侧工具区 | 三个 `icon_button`（24 盒、图标 13 小档）绝对靠右：右缘 = 侧栏宽 − `NAV_PAD_X` − `NAV_PAD_INNER`，间距 2；与胶囊最小间距 8 |

### 2.2 切换面板（`menu_system::dropdown_anchored`）

- 下拉锚定矩形 = `Rect::new(行左 + 14, 行顶, 胶囊宽, 行高)`（`Align::Start` 锚定行下方）→ 面板左缘 = 胶囊左缘。
- `menu_system` 新增 `dropdown_anchored(ui, menus, trigger, anchor, align, body)`（原 `dropdown` 委托相同实现，anchor 取 `trigger.rect()`）；`MenuSystem::open_dropdown` 接收显式 anchor。
- 面板项过滤：跳过与当前详情工作区 `same_path` 的项；其余（顺序、圆点颜色、点击切换）不变。
- 过滤后没有任何其它工作区（仅 1 个工作区）时不展开空面板。

### 2.3 首行工具区（`RowView` 点击标志 / `more_response` → `tree.rs`）

| 按钮 | 图标 | tooltip / aria | 行为 |
|---|---|---|---|
| 刷新 | 自绘 `paint_refresh`（24 网格同 cpui Refresh 形状，绕中心旋转；静止即官方形状） | `workspace-refresh`（刷新，已有） | `sidebar::rescan(app)`（重新扫描工作区并回填；当前工作区目录树/宫格刷新一次）+ 触发一圈旋转动效（`motion::spin`，0.6s 从 0 到 1，角度 = progress × 2π）；点击后 `app.refresh_spin_pending` 置位，下一帧 render 时 `motion::snap(key, 0.0)` 归零重播 |
| 折叠所有目录 | `IconName::CollapseAll` | `workspace-collapse-all`（新增 zh/en） | 清掉 `app.expanded` 中当前工作区根及其下全部路径：详情树根行强制铺开不变，所有子目录收叠，回到平铺根目录 |
| 三点菜单 | `IconName::More` | `menu-more`（更多，已有） | `menu_system::dropdown`（锚定按钮，`Align::End`）弹出 4 项：新建文件（`IconName::FilePlus`、`workspace-new-file`）、新建文件夹（`IconName::FolderPlus`、`workspace-new-folder`）、分隔线、复制当前目录路径（`IconName::Copy`、`workspace-copy-dir-path`）、从资源管理器打开（`IconName::ExternalLink`、`workspace-open-in-explorer`）。新建/新建文件夹/复制/打开分别复用 `MenuAction::NewDocument(root)` / `NewFolder(root)` / `CopyPath(root)` / `Reveal(root)`（落在当前工作区根目录） |

- 按钮走统一图标按钮口径（`ui::buttons`：24×24 小盒、悬停/按压前景 6%/10%、`Role::Button` + tooltip、Tab 聚焦 + Enter/Space）；点击按钮不触发行激活/打开工作区切换下拉（`on_toolbar` 同 `on_plus` 口径，热区 = 按钮组 76 宽）。
- 折叠只影响当前工作区（`path_starts_with(path, root)`），其他工作区展开状态保留。
- 动效只经 `ui::motion`：新增 `motion::spin(ui, key) -> f32`（`animate_with` 0.6s 到 1）；归零重播沿用 `motion::snap`；`reduce_motion`/`theme.motion == 0` 直接到终态（不转）。
- 刷新按钮的旋转绘制放 `ui/buttons.rs::refresh_button`（仿 `lock_button` 自绘先例）。

## 3. 实现文件

- `crates/aimio-app/src/workspace/sidebar/paint.rs`：`PaintRow.pill`、`DETAIL_TOOLBAR_WIDTH`/`DETAIL_TOOLBAR_GAP`、`PaintContext.refresh_spin`、`render_row` 胶囊宽/选中段宽/悬停盒宽/文字固定宽/小三角紧跟/三按钮组与 `RowView`（`pill_width`、`refresh_clicked`、`collapse_all_clicked`、`more_response`）。
- `crates/aimio-app/src/workspace/sidebar/tree.rs`：`RowClick::{RefreshWorkspace, CollapseAll}` 与处理；`on_toolbar` 命中区；`dropdown_anchored` 锚点（胶囊矩形）与过滤当前工作区/仅一项不展开；三点菜单四项 → `MenuAction`；`refresh_spin_pending` 取用传给 `PaintContext`。
- `crates/aimio-app/src/ui/menu_system.rs` + `menu_system_controls.rs`：`dropdown_anchored` / `dropdown_with_anchor`、`open_dropdown(trigger, anchor, align)`。
- `crates/aimio-app/src/ui/motion/mod.rs`：`SPIN_SECONDS` + `spin()`；`motion-standards.md` 表补一行。
- `crates/aimio-app/src/ui/buttons.rs`：`refresh_button` + `paint_refresh`。
- `crates/aimio-app/src/app.rs` + `app_init.rs`：`refresh_spin_pending: bool` 瞬态字段。
- `crates/aimio-i18n/locales/{zh-CN,en-US}/workspace.ftl`：`workspace-new-file`、`workspace-copy-dir-path`、`workspace-open-in-explorer`、`workspace-collapse-all`（刷新复用已有 `workspace-refresh`）。
- 测试：`tree_tests.rs` 补 `pill` 断言；`reveal_tests.rs` 详情首行选中底色采样改到胶囊内（名字后不再铺整行）；`workspace_switcher.rs` 4 条 Harness 用例（颜色/徽标同色 + 面板过滤当前项/左缘 14/切换/关闭；长短名字胶囊宽度不同；工具区折叠/三点菜单 4 项/新建文件夹/新建文件草稿保存/刷新重扫；刷新按钮点击一周旋转动效 `motion(true)` 像素对比）；全量 + 门禁。

## 4. 未决细节（默认口径先按此实现，下一轮可调）

1. 刷新按钮复用现有 `sidebar::rescan`（扫描全部已添加工作区并重建；当前工作区随之刷新）；如需只扫描当前工作区，后续给 `rescan` 加根子集与合并回填。
2. 旋转动效为点击后转一圈（0.6s，从 0 到 360°）；不随扫描时长循环（减少动效下不转）。
3. 新建文件/文件夹/复制/打开落在当前工作区**根目录**（不跟宫格当前子目录）。
4. 折叠所有目录只收当前工作区，其他工作区展开状态不动。
5. 仅一个工作区时点击详情首行不弹空面板；移除其他工作区后原打开的面板下一帧自动关闭。
6. 三点菜单锚定更多按钮（`Align::End`），面板宽按菜单系统内容最小 192。
7. 刷新按钮旋转动效在 `theme.motion = 0`（减少动效）下不转，由 `motion::spin`/`snap` 统一时长；实际实现为点击后转一圈并在结束回到静止刷新图标。

## 5. 自验记录（2026-12-29）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy -p aimio-app -p aimio-i18n --all-targets -- -D warnings`；`aimio-app --lib` 404 passed（含 `reveal_tests` 按胶囊口径更新）；`workspace_switcher` 4 passed；相关集成 `layout` 55 / `sidebar_standard` 3 / `sidebar_tree` 2 / `gallery_list_view` 6 / `editor_menu` 3 / `window_chrome` 1 / `title_bar_actions` 3 / `structure_guard` 16 / `display_filter` 3 / `input_and_dialogs` 3 / `phase17_home_quick_open` 11 全过；全工作区 118 个 lib/集成/文档测试 target **1399 passed / 1 failed / 1 ignored**（唯一 failed 为既有环境假设项 `aimio-workspace` path 别名用例；系统 temp 下 `aimio-workspace --lib` **89 passed**）；`scripts/check-size` 通过（3 项既有提醒）；`scripts/check-secrets` 通过。
- **not run**：安装版重建（待验收后按惯例）、push/发布、所有者实机 UI 走查（不自动启动 GUI）。
