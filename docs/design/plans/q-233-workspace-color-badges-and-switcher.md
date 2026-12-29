# Q-233 工作区彩色标识（圆点 / 首字母圆角标）与工作区切换下拉面板

- 状态：已验收（2026-12-29 所有者实机验收通过；安装版已随 Q-234 批次重建，0.1.2 未升）
- 日期：2026-12-29
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1.1 / §3 · [Q-231](q-231-library-chevron-and-workspace-detail-sidebar.md) ·
  [Q-232](q-232-topbar-nav-buttons-and-history.md) · [component-standards](../ui/component-standards.md) ·
  [icon-system](../ui/icon-system.md) · [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) · [standards/11](../standards/11-backend-first.md)
- 当时背景：Q-231/232 后侧栏为「资料库分区头 + 工作区名列表 / 工作区详情文件树 + 左上导航按钮」。

## 1. 目标（所有者 2026-12-29 要求）

1. **资料库展开后的工作区行**：前面的文件夹图标换成**圆形彩色小圆点**；颜色在**添加工作区时随机生成**，低饱和彩色（不刺眼）。
2. **工作区详情侧栏首行（文件树上面的工作区名）**：前面的文件夹图标换成**取工作区名首字母生成的圆角方形彩色标**（徽标），颜色与该工作区在资料库列表的小圆点**同色**。
3. **工作区名加下拉切换面板**：点击详情首行的工作区名展开下拉浮层，列出资料库已添加的**全部工作区**；面板内每项名前同样带该工作区的彩色小圆点；点某项切到该工作区详情页（左栏文件树 + 右栏工作区宫格）。
4. 颜色**持久化**：配置保存每个工作区的颜色（`#RRGGBB`），跨重启稳定；已有工作区首次升级自动补色并保存；移除工作区时清掉色；重新添加生成新色。

## 2. 行为规格

### 2.1 颜色生成与归属

| 项 | 规则 |
|---|---|
| 色域 | 随机色相 H ∈ [0,360)，低饱和 S ∈ [0.38, 0.52]、亮度 L ∈ [0.42, 0.52]；HSL → RGB 存 `#rrggbb`（低饱和中暗彩色；白字可读） |
| 生成时机 | 添加工作区时生成一次；启动时对缺少颜色的已有工作区补齐；缺失时渲染回退按路径确定性生成（不写盘） |
| 持久化 | `Config.workspace_colors: BTreeMap<String, String>`（键=工作区路径，`#[serde(default)]` 旧配置兼容，不升 FORMAT_VERSION）；启动 `normalize_and_save` 补色有变化时写回；添加入口 `sidebar::add_workspace` 补色后既有 `save_config` 落盘 |
| 匹配 | 按 `same_path` 匹配键（大小写/`\\?\` 容错）；移除工作区时 `forget_workspace_color` 清对应键 |
| 纯逻辑归属 | 颜色生成 / 查询 / 补齐 / 首字母提取放 `aimio-workspace`（依赖 `aimio-config`，零 UI）；app 只做 hex → cpui `Color` 与绘制 |

### 2.2 侧栏行绘制

| 行 | 图标槽内容 |
|---|---|
| 资料库展开的工作区行 `RowKind::Workspace` | 8×8 圆形小圆点（居中于 18px 图标槽），颜色=工作区色（选中/悬停不改色） |
| 工作区详情首行 `RowKind::WorkspaceDetailRoot` | 18×18 圆角方形（radius 4）彩色徽标，底=工作区色，内为工作区名首字母（大写；取首个字母数字字符，空→`?`，字号 11，白色）；行尾右侧加 `ChevronDown` 小图标（12px，muted/悬停前景色）提示可展开 |
| 其余行（文件/目录等） | 现有图标不变 |

- `PaintRow` 扩展 `badge: Option<RowBadge>`（`Dot(Color)` / `Initial { text, color }`）与 `trailing: Option<IconName>`；`PaintContext` 加 `workspace_colors: &[(PathBuf, Color)]`。颜色由 `tree.rs` 预构建（`app.workspaces` 顺序，`workspace_color_hex(&config, ws)` → `Color`）。

### 2.3 工作区切换下拉面板

- **触发**：点击详情首行（整行，含行尾下拉箭头）或行聚焦 Enter/Space 打开/关闭下拉；复用现有 `ui::menu_system::dropdown`（唯一菜单、锚定行下方 `Align::Start`、圆角 8/border/shadow 面板、悬停高亮游走、外部点击/Esc 关闭、键盘上下游走与 Enter/Space 选中——与右键菜单同一套机制）。
- **内容**：`app.workspaces` 顺序的全部工作区；每项 = 菜单项图标槽彩色小圆点（8×8，颜色同侧栏）+ 工作区名（`root_label`）。面板宽度由菜单系统按内容自动（最小 192；未强制行宽 − 16）。
- **选择**：点某工作区 → 若与当前详情工作区不同，走 `RowClick::Workspace(root)` → `open_workspace_detail`（与点击资料库工作区行一致：左栏切该工作区详情树 + 右栏进该工作区宫格）；同路径仅关闭面板。空列表时不出菜单项（详情页必有当前工作区，实际非空）。
- **菜单系统扩展**：`ui::menu_system::Item` 增可选 `badge: Option<MenuBadge>`（`MenuBadge::Dot(Color)`）与 `Item::dot(color)` builder；`menu_row.rs` 图标槽优先画圆点（painter 圆）；`panel_width`/`any_icon` 计算含 badge；其余菜单（右键/更多/设置）无 badge 不受影响。
- **菜单类型区分（实现补充）**：下拉与右键菜单共用 trigger 的 `Id` 作 key，`OpenMenu` 增 `dropdown: bool`，`dropdown`/`context`/`context_would_open` 按类型匹配，避免详情首行同时挂右键菜单时两者互串/同帧双渲染。

## 3. 实现文件

- `crates/aimio-config/src/lib.rs` + `default.rs`（新，自 lib.rs 拆出守 600 行）：`Config.workspace_colors`（Default 空 / serde default，不升 FORMAT_VERSION）。
- `crates/aimio-workspace/src/workspace_color.rs`（新）：HSL 随机低饱和色生成、`workspace_color_key`、`workspace_color_hex`（same_path 查找 + 回退）、`assign_workspace_color`、`ensure_workspace_colors`、`forget_workspace_color`、`workspace_initial` + 3 条单测；`lib.rs` 导出 `pub mod workspace_color`。
- `crates/aimio-app/src/workspace/sidebar/mod.rs`：`add_workspace` 分配新色（`assign_workspace_color`）、`remove_workspace` 清色（`forget_workspace_color`）。
- `crates/aimio-app/src/boot.rs`：`normalize_and_save` 启动补色（`ensure_workspace_colors`）并按变化写回；+1 单测（缺失补色且第二次启动稳定）。
- `crates/aimio-app/src/files/file_ops.rs`：工作区路径移动时同步迁移颜色键、删除前缀时清颜色。
- `crates/aimio-app/src/workspace/sidebar/paint.rs`：`RowBadge` / `PaintRow` / `PaintContext` / 图标槽绘制与行尾 trailing；`Workspace` 圆点、`WorkspaceDetailRoot` 字母标 + 下拉箭头。
- `crates/aimio-app/src/workspace/sidebar/tree.rs`：构建工作区颜色表与切换项；详情首行挂 `menu_system::dropdown` 并处理选择；`tree_tests.rs` 按新口径更新。
- `crates/aimio-app/src/ui/tokens.rs`：`workspace_color` 解析（配置色 → cpui Color）与 `badge_ink`（白）。
- `crates/aimio-app/src/ui/menu_system.rs` / `menu_system_controls.rs` / `menu_system_render.rs` / `menu_row.rs`：`Item.badge`（Dot）与绘制、`any_icon` 统计、`OpenMenu.dropdown` 类型区分。
- 测试：`workspace_color` 单测（格式/低饱和范围/首字母/ensure 稳定与随机/forget/same_path）；`boot` 补色单测；新 Harness 集成 `tests/workspace_switcher.rs`（列表圆点像素彩色且各不同、详情首行首字母圆角标与列表同色且有白字、点详情首行打开面板列出全部工作区且每项圆点同色、选当前项仅关面板、选另一项切到其详情页且徽标换色、Esc/外部点击关闭）；`sidebar_tree.rs` 图标对齐改按图标墨迹中心（圆点/徽标居中于 18 槽）并在详情首行点击后 Esc 关闭面板（`gallery/roots_tests.rs` 同样补 Esc）；其余旧测试按新口径核对。

## 4. 未决细节（默认口径先按此实现，下一轮可调）

1. 首字母取 **单字符**（首个字母/数字/汉字，拉丁字母大写；空→`?`）；若想取前两个字母（如 `AI`）再议。
2. 颜色饱和度/亮度范围按上表；深浅主题用同一色值 + 白色徽标字（不复刻 VS Code 主题变量）。
3. 面板仅列已添加工作区（不含参考截图里的新建/打开/重命名等项目菜单命令）。
4. 面板不做滚动（工作区多时由 overlay 钳制窗口内；后续可加滚动）。
5. 详情首行整行点击即打开下拉；行尾 `ChevronDown` 只是提示（不单独成为按钮）。
6. 颜色生成使用 `std::collections::hash_map::RandomState` 随机种子，不新增依赖。
7. 首字母徽标尺寸按 18px 图标槽（18×18，radius 4），菜单圆点 8×8；面板宽度沿用菜单系统按内容计算（最小 192）。

## 5. 自验记录（2026-12-29）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy -p aimio-workspace -p aimio-app -p aimio-config --all-targets -- -D warnings`；`aimio-workspace workspace_color` 3 passed；`aimio-app --lib` 404 passed（含 `normalize_and_save_fills_workspace_colors_once`）；相关集成 `sidebar_tree` 2 / `workspace_switcher` 1 / `sidebar_standard` 3 / `layout` 55 / `gallery_list_view` 6 / `editor_menu` 3 / `window_chrome` 1 / `title_bar_actions` 3 / `structure_guard` 16 / `display_filter` 3 全过；全工作区 118 target **1396 passed / 1 failed / 1 ignored**（failed 为既有环境项 `aimio-workspace` path 别名用例；系统 temp 下复跑 `aimio-workspace --lib` **89 passed**）；`scripts/check-size` 通过（3 项既有提醒）；`scripts/check-secrets` 通过（400 文件）。
- **not run**：安装版重建（待验收后按惯例）、push/发布、所有者实机 UI 走查（不自动启动 GUI）。
