# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**Phase-17 主页重设计与快速打开：所有者验收通过并重建安装版** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- **Phase-17 已完成并所有者验收通过（2026-12-23）**，含按所有者反馈对照 `briefs/222` 的主页重排版；
  看板 §1.1 已移「已完成 / 已验收」，`pages.md` 主页与快速打开弹层当前等级 L2，阶段报告状态已更新。
- 验收后已重建安装版：`dist/aimio-md-0.1.0-setup.exe`（未升版本号）。
- 当前无未决工作项。后续候选在 roadmap §3 backlog：收藏（可复用最近区行几何）、全文搜索/命令面板另立项、
  50k 索引优化按需、Phase-8 剩余。

## Phase-17 交付摘要

- **主页**（`crates/aimio-app/src/workspace/home.rs`）：外宽上限 468、左右 24（净宽 420）、水平居中、
  居中偏上（上下 Grow 0.36/0.64，最小留白 48/60，超出滚动）；标识区 = 应用图标 logo 44
  （`assets/brand/aimio-md.png`，`OnceLock<Option<Bitmap>>` 解码一次）+ `Aimio-MD` 20 + 版本 11 灰
  （无副标题），左缘 x=列左+10、logo 与文字间隔 12；分组题「开始」「最近」11 灰、高 28、左缘 x=列左+10；
  四行动作（新建文档 `FilePlus`/打开文件 `FolderOpen`/添加文件夹 `FolderPlus`/设置 `Settings`），
  行高 32、整行悬停圆角 4（`row_fills`）、图标 16 居中 x=18、文字左缘 x=36 13px、快捷键胶囊（高 20、
  内边距 7、`secondary` 底、右缘列右−6）；「最近」文档+工作区混排（≤8、行高 32、`FileText`/`Folder`、
  路径 11 灰紧随名称间隔 10：文档=父目录/工作区=完整路径、剩余宽≤40 省略、组头「清空」11 灰右缘列右−12
  有内容才显、空态 11 灰左缘 x=列左+10）；快速打开入口行在**最近区下方**（Search 图标 +「快速打开…」13 灰
  + `Ctrl+P` 胶囊，`aria_label`=「快速打开」）；点击文档沿用原链路、点击工作区 `gallery::open`
  （`press_nav(Switch)` 先捕获旧主页快照）；清空 `config.clear_recent()` + `save_config` +
  `invalidate_recent_cache`。
- **新建文档兜底**（`files/file_ops.rs::new_document_flow`，主页动作与 `Ctrl+N` 共用）：活动工作区 →
  当前文档所在目录（保留旧行为）→ `recent_workspaces` 首个存在目录 → `FileAction::NewDocumentIn`
  选文件夹（`prompts::collect_results`：`add_workspace` → `create_document`）。
- **最近工作区数据**：`aimio-config`（`recent.rs` 拆出：`RECENT_WORKSPACE_LIMIT=20`、`RecentWorkspace`、
  `Config.recent_workspaces`、`remember_workspace`/`clear_recent`；旧配置缺字段默认空，FORMAT_VERSION 不升）；
  `aimio-workspace::recent`（`RecentKind/RecentEntry`、`recent_entries`、`remember_workspace`、
  `new_document_dir`）；写入时机：`sidebar::add_workspace`、`gallery::open`（所属工作区根）、
  `document::switch_to`（所属工作区根）、`sidebar::remove_workspace` 清理。
- **快速打开**：`Action::QuickOpen = "quick-open"`，DEF `quick_open`/`menu-quick-open`/App/`mod-p`；
  `shell/quick_open.rs` 根层渲染（`title_bar::root` 末尾），遮罩 `theme.scrim`、卡片宽
  min(640,窗宽−48) 顶 max(48,窗高×0.10) 最大高 min(480,窗高−96)、120ms 淡入（`reduce_motion` 直显）、
  输入行 48（`text_input` unframed autofocus）、结果行 44、↑↓ 边界停住并滚入可见、Enter 打开、Esc/遮罩/
  行点击关闭、IME 组合期跳过弹层按键、设置页/模态挂起时不响应、打开期间阻断其它全局快捷键；
  `aimio-workspace::quick_open` 零 IO 收集/分词 AND/大小写不敏感/文件名连续优先/限 50/命中区间；
  `quick_open_tests.rs` 拆出单测守体积。

## i18n / 测试 / 证据

- i18n（zh-CN/en-US `workspace.ftl`）：`home-app-version`、`home-start-title`、`home-quick-open`、
  `home-recent-clear`、`menu-quick-open`、`quick-open-placeholder/recent/empty/no-workspaces/footer/limit`；
  `home-recent-title`=最近、`home-recent-empty`=还没有最近打开的文档或工作区；已删 `home-welcome-*`、
  `home-tagline`。
- 后端单测：`aimio-config`（去重/上限/清空/往返/缺字段/归一）、`aimio-workspace::recent`、
  `quick_open`（含 50k 性能守卫）。Harness 行为测试：`tests/phase17_home_quick_open.rs` 11 条；
  布局锁定：`layout.rs::home_layout_matches_reference_column_and_row_grid`（420 列宽、x=10/36、logo 偏移 66、
  行高 32、组间距 20/组头 28、入口行紧接最近行、清空右缘内缩 4）。
- 门禁（验收前最终一轮）：fmt / clippy `-D warnings` / 全仓测试 / check-size / check-secrets 全绿；
  50k 匹配 release best 7.79ms / avg 8.10ms（8ms 边缘，常规规模远低，已记报告风险）。
- 截图自查（本地 `tmp/shots/`，不入库）：`phase17-home-{light,dark,narrow,hover,empty}.png`、
  `phase17-quick-open-{light,dark,narrow}.png`。
- 已知保留：IME 仅 Harness `compose` 模拟 + 实机验收走查；行无 Tab 焦点环（沿用 canvas 行口径）。

## 下一步

- 无紧急项；等所有者指派新任务或从 roadmap §3 backlog 领项。验收后的收尾文档已同步并提交，工作树干净。

## 本轮收尾修改文件

- 文档：`docs/design/roadmap/00-roadmap.md`、`docs/design/ui/pages.md`、
  `docs/design/specs/phase-17/{report.md,00-home.md,01-quick-open.md}`、
  `docs/design/plans/phase-17-home-and-quick-open.md`、`CHANGELOG.md`、本文件。
- 安装包：`dist/aimio-md-0.1.0-setup.exe`（重新构建，本地不入库）。
