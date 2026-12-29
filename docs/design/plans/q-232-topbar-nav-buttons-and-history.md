# Q-232 左上导航按钮组（主页 / 后退 / 前进）与页面历史

- 状态：已验收（2026-12-29 所有者实机验收通过；安装版已随 Q-234 批次重建，0.1.2 未升）
- 日期：2026-12-29
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1.1 / §3 · [Phase-8 设计稿 00](../specs/phase-8/00-sidebar-sections.md) ·
  [action-standards](../ui/action-standards.md) · [component-standards](../ui/component-standards.md) ·
  [icon-system](../ui/icon-system.md) · [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [standards/11](../standards/11-backend-first.md) · 前序 [Q-231](q-231-library-chevron-and-workspace-detail-sidebar.md)
- 当时机背景：Q-231 把主页/资料库分组留在侧栏；所有者 2026-12-29 要求把「主页」移到侧栏顶部，并在其后加「后退 / 前进」。

## 1. 目标（所有者 2026-12-29 要求）

1. 窗口左上固定按钮组排布：**侧栏开关 / 主页 / 后退 / 前进**（32×32 图标按钮，间距 4，左缘 12，垂直居中于 48 顶栏/侧栏头部）。
2. 「主页」从侧栏分区列表移出，改由左上按钮触发；侧栏不再有「主页」行（列表只剩「资料库」分区头）。
3. 「后退 / 前进」为应用内页面导航历史：无历史时禁用（不可点、忽略键盘），有历史时可回退/前进。
4. 按钮组除设置页外任何页面常显（侧栏展开或隐藏都显示）；**设置页只保留侧栏开关**（折叠设置导航），主页/后退/前进不显示，设置页不进入历史。
5. 遵循键盘/无障碍与动作规范：新动作进 `aimio-actions` 注册表（默认未绑定、可录制）并接入全局动作分发。

## 2. 行为规格

### 2.1 左上按钮组

| 项 | 行为 |
|---|---|
| 位置 | `shell/title_bar.rs::left_actions`：绝对定位左 12 / 顶 `(48-32)/2`，gap 4；root 层最后调用，覆盖侧栏头部与主区顶栏 |
| 侧栏收起 | 主区顶栏仍为按钮组让位：`bar` 左侧内边距 52 → 160（按钮组右缘 152，留 8） |
| 设置页 | 只渲染侧栏开关（保留既有设置导航折叠入口），主页/后退/前进不渲染 |
| 主页按钮 | `IconName::Home`，已在主页（`ActiveSurface::Home`）时禁用；点击 `enter_home()` 并走既有 Switch 页面转场（pressed 登记快照，clicked `transition::start`） |
| 后退 / 前进 | `IconName::ArrowLeft` / `ArrowRight`；`History.can_back/can_forward` 决定 enabled；点击移动历史并走页面转场 |
| 提示文案 | i18n `nav-home`（回到主页）/ `nav-back`（后退）/ `nav-forward`（前进）；按钮 tooltip 走动作注册表 label + 已录制快捷键（`shortcuts::tooltip`）；aria label 同名 |
| 盒/悬停/间距 | `toolbar_button`（32×32）与 `icon_button`（24×24）统一走自绘盒（`ui/buttons.rs::icon_button_in`），与 `sidebar_toggle_button` 同盒；悬停/按压底按 icon-system §2 = `foreground` 透明度 6% / 10%（官方 ghost 悬停 `muted` 在侧栏/顶栏不可见）；禁用不上悬停底；同类按钮间距 4（gap 4，四个中心距 36），图标尺寸 18 / 13 |
| 动作注册 | `aimio-actions` 新增 `nav-home` / `nav-back` / `nav-forward`（Group::App，默认空，GuiOnly，Global）；`shortcuts_defs.rs` 同步枚举；全局动作分发同样处理（设置页屏蔽；只读查看器也可用）；快捷键页可录制 |

### 2.2 主页迁移

- 侧栏行模型 `aimio-workspace::sidebar`：移除 `RowKind::SectionHome` 与 `Home` 行；`build_rows` 普通模式首行即「资料库」分区头（展开后跟工作区名列表）；详情模式不变（`WorkspaceDetailRoot` + 文件树）。
- `sidebar/{tree,paint}` 移除主页行点击/选中/绘制；`section.rs` 不再需要 `icon()` 映射（`SectionId::Home` 仍保留作 `active_section`/面包屑标题）。
- CLI `workspace rows` 同步：不再产出 `section-home`；`RowKey::Section(Home)` 仅作类型兼容保留。
- 主页入口测试改为点左上 `Role::Button, "回到主页"`。

### 2.3 页面历史

- 页面快照 `NavPage`（UI 瞬态，不持久化；设置页只保留侧栏开关、不参与导航动作与历史）：
  - `Home`：主页简单页
  - `LibraryRoots`：资料库根视图（工作区卡片）
  - `Gallery { dir, detail }`：宫格/列表所在目录（`gallery_stack.last()`）+ 是否工作区详情侧栏（`workspace_detail`）
  - `Document { path, detail }`：打开的文档（含查看器）+ 详情侧栏
  - `Empty`：资料库内容层但无文档
- **记录方式**：不在每个导航入口埋点；每帧末尾 `sync_nav_history()` 按当前状态观察（`History::observe`）。状态未变不产生新条目；出现新页面则截断当前游标之后的前进分支并追加。设置页不观察、不记入历史；打开/关闭设置返回原页后历史保持连续。
- **游标语义**：`entries: Vec<NavPage>` + `index`；`can_back = index > 0 && pending.is_none()`，`can_forward = index + 1 < entries.len() && pending.is_none()`。
- **未保存确认**：后退/前进恢复目标文档时复用 `open_document` 的未保存确认。移动前先记 `pending = Some(target)`；当前页未切换（`dirty` 挂起）时观察不追加/不截断，确认「保存/不保存」切换成功后 observe 命中目标并推进游标；「取消」则丢弃 pending、游标不动。
- **恢复**：
  - Home → `enter_home()`
  - LibraryRoots → `enter_library_roots()` + `main_view = Gallery`
  - Gallery → `gallery::open(dir)`，再按 `detail` 进入/退出工作区详情侧栏（覆盖 `gallery::open` 自身按入口推断的 detail）
  - Document → 先按 `detail` 设/清详情侧栏，再 `open_document(path)`（内部 `enter_library_content`）
  - Empty → 退出详情、`enter_library_content` + `main_view = Document`
- 历史恢复会走各入口原有副作用（如 `gallery::open` 的 recent 工作区更新、`enter_library_roots` 重置宫格滚动），属预期。
- 导航历史属于窗口页面状态（与 `active_section` / `gallery_stack` / `workspace_detail` 同层），按 ADR-0016 与 standards/11 归 `aimio-app` 的 UI 瞬态（`workspace/history.rs`），不新建后端 crate、不入配置。

## 3. 实现文件

- `crates/aimio-app/src/workspace/history.rs`（新增：`NavPage` / `History` / `current_nav_page` / `sync_nav_history` / `nav_back` / `nav_forward` / 恢复与单测）
- `crates/aimio-app/src/app.rs`、`app_init.rs`：`App.history` 字段；`ui_inner` 末尾 `sync_nav_history()`
- `crates/aimio-app/src/shell/title_bar.rs`：`left_actions` 四按钮组；`bar` 侧栏收起 pad 160
- `crates/aimio-app/src/shell/shortcuts.rs`、`shortcuts_defs.rs`：`nav-home/back/forward` 动作分发与枚举
- `crates/aimio-actions/src/lib.rs` + `docs/design/ui/action-standards.md` §5.1/§5.2：三个动作注册与矩阵登记
- `crates/aimio-workspace/src/sidebar.rs`：移除主页行与单测更新
- `crates/aimio-app/src/workspace/sidebar/{tree,paint}.rs`、`tree_tests.rs`、`workspace/section.rs`：移除主页行绘制/点击/图标映射
- `crates/aimio-cli/src/commands/workspace.rs`、`tests/domains.rs`：`workspace rows` 不再输出 `section-home`
- `crates/aimio-i18n/locales/{zh-CN,en-US}/workspace.ftl`：`nav-home` / `nav-back` / `nav-forward`
- 测试：`history.rs` 3 条（按钮常显与主页迁移、主页→根视图→详情→子目录→文档的历史回退/前进、设置页隐藏按钮且不入历史）；`layout.rs` / `input_and_dialogs.rs` / `title_bar_actions.rs` / `phase17_home_quick_open.rs` / `sidebar_tree.rs` / `gallery/memory.rs` / `gallery/roots_tests.rs` 按新入口更新；`sidebar_tree` 详情页对齐测试在点击后移开指针（避免行程落在目录行触发悬停三角）。

## 4. 未决细节（下一轮调，默认口径已按实现）

1. 后退/前进是否应有默认快捷键（当前默认空、可在设置 › 快捷键录制）；主页按钮在主页时禁用（是否改为可点无操作/重载主页）。
2. 历史恢复是否对宫格/文档转场方向做 Back/Forward 区分（当前统一 Switch 转场）。
3. 历史是否合并连续地同一文档内换布局/翻译视图（当前仅记录页面快照，文档内视图切换不产生历史）。
4. 页面历史深度是否封顶（当前不封顶；仅内存瞬态）。
5. 设置页左上按钮组：已按所有者 2026-12-29 反馈定稿——保留侧栏开关（折叠设置导航），主页/后退/前进不显示。
