# Q-237 侧栏滚动容器化（分组头 / 详情根行固定）与树区头部留白 8px

- 状态：已验收（2026-12-29 所有者实机验收通过；安装版已重建，0.1.2 未升）
- 日期：2026-12-29
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1.1 / §3.1 · [layout-standards](../ui/layout-standards.md) §1/§2 ·
  [Q-231](q-231-library-chevron-and-workspace-detail-sidebar.md) · [Q-234](q-234-workspace-detail-header-pill-toolbar.md) ·
  [Q-204-J](phase-24-q204-glide-sidebar-row.md) · [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) ·
  cpui 官方文档 layout §6（滚动）
- 当时背景：Q-236 验收时所有者点名「资料库列表与详情文件树超长后滚动应发生在当前主题容器内（头部与固定区不动）」；
  下一轮开工所有者再点名「资料库向下移 8px，离主页图标太近」。两条都落在侧栏骨架分区，同轮打包。

## 1. 目标

1. **滚动容器化**：资料库工作区列表与详情页文件树超长滚动时，「资料库」分组头 / 详情页当前工作区根行
   （胶囊首行）固定在侧栏头部之下不动，滚动只发生在下方行列表容器内——不再「整个侧栏内容跟着滚」。
2. **树区头部留白 8px**：树区首行（根视图=资料库分组头，详情视图=工作区根行）整体下移 8px，
   与上方主页图标（顶栏左上按钮组）拉开留白；两种视图口径一致。

## 2. 现状与根因（取证）

- **结构证据**：`sidebar::render`（`workspace/sidebar/mod.rs`）= column（header 44 固定 / `tree::render` fill /
  footer 固定），外层不是滚动容器；但 `model::build_rows` / `build_workspace_detail_rows`
  （`aimio-workspace::sidebar`）把**分组头 / 详情根行作为列表第 0 行**塞进 `tree::render` 的
  `ui.list(...)` 虚拟列表——列表滚动时第 0 行随之滚出视口，观感即「整个侧栏内容跟着滚」。
- **cpui 官方机制**（layout §6）：`ui.list` 自带滚动且「滚动区或列表嵌套时，内层先滚动」——
  框架行为正确，问题在本仓把固定行放进了列表。
- **plinth 先例**（只读思路）：文件树 = 顶部固定区（sticky 目录行）+ 滚动树；滚动只在树容器内。
- **遗留核对项**：[layout-standards](../ui/layout-standards.md) §2「侧栏文件树滚动条安全距离 8」标注**未达标**
  （滚动条会压树行，旧 Q-108 登记）——拆分后滚动条 overlay 落在纯列表容器上，本次一并核对达标并回填状态。

## 3. 方案

### 3.1 行模型拆分（`aimio-workspace::sidebar`，纯逻辑 / ADR-0016）

- 不改现有 `build_rows` / `build_workspace_detail_rows` 签名（`aimio-cli::commands::workspace` 与
  `structure_guard` 依赖原整段行序）；新增拆分组合子：

```rust
/// 侧栏分区拆分（Q-237）：固定行不随列表滚动。
pub struct SidebarSections {
    /// 固定区行：根视图 = 「资料库」分组头；详情视图 = 当前工作区根行。None = 无固定行。
    pub fixed: Option<Row>,
    /// 滚动区行：工作区列表 / 文件树条目 / 空态行。
    pub scroll: Vec<Row>,
}

/// 首行若为固定类行（`SectionLibrary` / `WorkspaceDetailRoot`）则拆出，其余全进滚动区。
pub fn split_sections(rows: Vec<Row>) -> SidebarSections;
```

- 空态行（`LibraryEmpty` / `LibraryFormatEmpty`）跟随滚动区（列表短不滚，视觉不变）。
- 折叠动画（`library_share`）只影响滚动区行 scale，固定头不动，现有动画语义不变。

### 3.2 渲染拆分（`tree.rs`）

- `render` 改为：`split_sections` → **固定区**渲染一次固定行 → `ui.list(scroll.len())` 只含滚动行。
- 单行「渲染 + 交互」（点击/小三角热区/行尾 +/详情工具区/右键菜单/胶囊切换面板）从列表闭包抽出公共函数，
  固定行与滚动行共用，禁止两份复制。
- 适配点（全部以滚动段行序为坐标系）：
  - `ROW_HEIGHTS_KEY` 行高缓存长度 = scroll 段长度；
  - Q-204-J 选中高亮块 prefix 前缀和只对滚动段（固定行本就不在追踪范围——追踪只认 Workspace/Entry 行）；
  - `reveal_index` 定位与 `scroll_to_row` 用滚动段索引；
  - `SectionLibrary` 行按下登记转场（`press_nav`）逻辑保留在固定行上。
- 固定行「当前分组底色」维持 Q-204-J 口径：即时绘制，不进共享滑块。

### 3.3 树区头部留白 8px（`sidebar::render`）

- `render_header`（44，与顶栏对齐）之后、树区之前插入 `h(8)` 非交互 spacer（`SIDEBAR_TOP_GAP = 8.0`）：
  根视图资料库行与详情视图根行一并下移 8px；spacer 属固定区，滚动时留白保持。
- 不动 `render_footer` 与主区顶栏。

### 3.4 滚动条安全距离核对（layout-standards §2）

- 拆分后滚动条 overlay 落在滚动列表容器右缘；按标准公式核对树行内容与滚动条不重叠（目标值 8 档），
  达标后回填 [layout-standards](../ui/layout-standards.md) §2 表格状态并注销旧 Q-108 登记。

## 4. 实现文件

- `crates/aimio-workspace/src/sidebar.rs`：`SidebarSections` + `split_sections` + 单测（根视图 / 详情视图 /
  折叠态 / 空态拆分）；`lib.rs` 重导出。
- `crates/aimio-app/src/workspace/sidebar/tree.rs`：`split_sections` 接线、固定区渲染、单行渲染抽函数、
  行高缓存 / 前缀和 / reveal 定位改滚动段坐标系。
- `crates/aimio-app/src/workspace/sidebar/mod.rs`：`SIDEBAR_TOP_GAP = 8.0` spacer。
- `crates/aimio-app/src/workspace/sidebar/{tree_tests,pill_tests,reveal_tests,gate_tests}.rs` 与
  `tests/` 集成测试：按需适配（固定行仍挂 `Role::TreeItem`，多数断言动态取 rect 不受 8px 影响）。
- 新增 Harness 行为测试：长文件树滚动后详情根行 rect 不变；分组头 / 根行顶 y = 44 + 8。

## 5. 自验

1. `cargo fmt` / `cargo clippy --workspace --all-targets -- -D warnings` / 全量 `cargo test --workspace`。
2. Harness：长文件树（样本生成）滚动到深处断言根行固定 + 资料库头固定；8px 间距断言。
3. `shot` 自查：根视图 / 详情视图侧栏截图（`tmp/shots/q237-*.png`），目测留白与滚动条不压行。
4. 行为验收（所有者）：超长工作区列表与超长文件树实机滚动，头部固定、滚动只在列表内；留白观感确认。

## 6. 风险

- `ui.list(0)` 空滚动段（折叠到底 / 空态）：实现时验证虚拟列表零行行为，不安全则条件渲染。
- Q-204-J 滑块中帧断言依赖行序语义变化，跑全量评估适配面。
- 固定行脱离列表包装后无障碍树（`Role::TreeItem` 顺序）变化：保持固定行先于滚动行声明，顺序不变。
