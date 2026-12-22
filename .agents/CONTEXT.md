# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**Phase-17 主页重设计与快速打开：实现完成（待所有者实机验收）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- Q-186~Q-189 已验收；**Phase-17 实现完成**（方案/设计稿此前已定稿），看板 §1.1 进行中行已更新
  「2026-12-23 实现完成，待所有者实机验收」；**等所有者实机验收**，验收通过后：
  重建安装版（`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss`）、
  看板移已完成、pages 当前等级按目测结论更新、报告状态改验收通过、CONTEXT 收尾。
- 本轮改动在 `main` 提交（实现 + 测试 + 文档），未推送。

## 本轮实现（Phase-17 交付）

- **主页**（`crates/aimio-app/src/workspace/home.rs`，2026-12-23 按所有者反馈对照 `briefs/222` 重排版）：
  窄列外宽上限 468、左右 24（净宽 420）、水平居中、居中偏上（上下 Grow 0.36/0.64 留白，最小 48/60，
  超出可滚动）；标识区 logo 44（`assets/brand/aimio-md.png` 解码一次）+ `Aimio-MD` 20 + 版本 11 灰
  （无副标题），左缘 x=列左+10、logo 与文字间隔 12；分组题「开始」「最近」11 灰、高 28、左缘 x=列左+10；
  四行动作（新建文档 `FilePlus`/打开文件 `FolderOpen`/添加文件夹 `FolderPlus`/设置 `Settings`），
  行高 32、整行悬停圆角 4（`row_fills`）、图标 16 居中 x=18、文字左缘 x=36 13px、快捷键胶囊
  （高 20、内边距 7、`secondary` 底、右缘列右−6）；「最近」文档+工作区混排（≤8、行高 32、`FileText`/
  `Folder`、路径 11 灰紧随名称间隔 10：文档=父目录/工作区=完整路径、剩余宽≤40 省略、组头「清空」
  11 灰右缘列右−12 有内容才显、空态 11 灰左缘 x=列左+10）；快速打开入口行在**最近区下方**（Search 图标
  +「快速打开…」13 灰 + `Ctrl+P` 胶囊，`aria_label`=「快速打开」）；点击文档沿用原链路、点击工作区
  `gallery::open`（`press_nav(Switch)` 先捕获旧主页快照）；清空 `config.clear_recent()` +
  `save_config` + `invalidate_recent_cache`。
- **新建文档兜底**（`files/file_ops.rs::new_document_flow`，主页动作与 `Ctrl+N` 共用）：活动工作区 →
  当前文档所在目录（保留旧行为）→ `recent_workspaces` 首个存在目录 → `FileAction::NewDocumentIn`
  选文件夹（key `"new-document-in"`，`prompts::collect_results`：`add_workspace` → `create_document`）。
- **最近工作区**：`aimio-config`（`RECENT_WORKSPACE_LIMIT=20`、`RecentWorkspace`、
  `Config.recent_workspaces`、`remember_workspace`/`remember_workspace_on`、`clear_recent`；
  缺字段默认空，FORMAT_VERSION 不升）；`normalize_config_paths` 覆盖该字段；`aimio-workspace::recent`
  （`RecentKind/RecentEntry`、`recent_entries(workspaces, recent, recent_workspaces, limit)`、
  `remember_workspace(config, path)`、`new_document_dir(active, recent_workspaces)`）；写入时机：
  `sidebar::add_workspace`、`gallery::open`（所属工作区根）、`document::switch_to`（所属工作区根，
  随 `remember_document` 落盘）、`sidebar::remove_workspace` 清理。
- **快速打开**：`Action::QuickOpen = "quick-open"`；DEF  `id "quick_open"`、label
  `menu-quick-open`、group App、default `mod-p`；`shell/quick_open.rs`（根层渲染在
  `title_bar::root` 末尾）：
  - `allowed()` 条件：非设置页、`unsaved`/`prompt`/`dialogs`/`lightbox`/`export_overwrite`/
    `clear_cache_confirm` 均无挂起；弹层打开时 `handle_actions` 只处理 `QuickOpen`（toggle 关闭）后
    return（阻断其它全局动作）。
  - 状态平铺 App：`quick_open_open/query/selected/scroll/just_opened/opened_at/dirty/entries/
    entries_gen/entries_workspaces/hits/truncated/group/cache_query`；条目表按
    `(scan_generation, workspaces.len())` 重建；查询变化/首次打开重算（空查询走 `recent_entries(...,
    8)` → `recent_hits`，非空 `search(..., 50)`）；输入变化帧末重置选中/滚动并请求重绘（下一帧追上）。
  - 按键：渲染开头在声明控件前 `take_key(Escape/Up/Down/Enter)`（`ui.input().preedit` 非空=IME
    组合期全部跳过）；↑↓ 边界停住；Enter 提交（先关弹层再 `open_document` 或 `gallery::open`）；
    Esc/遮罩点击/再次 Ctrl+P/行点击关闭；`ui.scroll()` + `quick_open_scroll` + `set_scroll_offset`
    保证选中行可见（组头 30 计入偏移）。
  - 视觉：遮罩 `theme.scrim` 全屏 `Place::Fill`；卡片宽 `min(640, w-48)` 水平居中、顶
    `max(48, h*0.10)` 且不超底、最大高 `min(480, h-96)`、圆角 12、`surface`+1px `border`+
    `shadow(16,4,shadow)`；输入行 48（`text_input(...).unframed().autofocus().placeholder(...)`）；
    结果行 44（高亮左右 6/上下 1/圆角 4、`row_fills` 悬停/选中、图标槽 18 字形 16 左 20、文字块 x=40、
    名称 13 命中 `accent` 分段不加粗 + 路径 11 灰）；组头 30；空态 88（空库/无最近/无匹配三态）；
    脚注 28（键位提示 + 截断右提示）；淡入 120ms ease-out（`reduce_motion` 直显），关闭立即。
  - `aimio-workspace::quick_open`：`QuickOpenKind/Entry/Hit/Results`、`collect_entries`（零 IO、
    工作区在前、扫描树文件、去重）、`recent_hits`、`search`（ASCII 零分配快路径 + Lowered 回退；
    分词 AND、tier 0/1 名称、2/3 路径、score 位置/分散+1000、排序键 worst_tier→tier_sum→score_sum→
    name 长度→location 长度→小写字典序→path；`name_ranges` 仅名称、合并相邻；`truncated`）。
  - 离屏样本：`boot::offscreen("quick-open")`（`shot --page quick-open [--path …] [--workspace …]`）；
    `tests/common::PAGES` 已登记 `quick-open`；`home` 样本 `--workspace` 经 `add_workspace` 自动记最近
    工作区。
- **i18n**（zh-CN/en-US `workspace.ftl`）：新增 `home-app-version`、`home-start-title`、
  `home-quick-open`、`home-recent-clear`、`menu-quick-open`、`quick-open-placeholder/recent/empty/
  no-workspaces/footer/limit`；`home-recent-title` 改「最近」、`home-recent-empty` 改「还没有最近打开的
  文档或工作区」；删除 `home-welcome-title/hint` 与 `home-tagline`（重排移除副标题）。

## 测试与证据

- 后端单测：`aimio-config`（去重/上限/清空/往返/缺字段）、`aimio-workspace::recent`（混排/过滤/
  tiebreak/limit/落点）、`quick_open`（分词/大小写/优先级/截断/区间/中文/收集/最近映射）、
  `quick_open::tests::search_50k` 性能守卫；`normalize_config_paths` 覆盖 recent_workspaces。
- Harness 行为测试：新增 `crates/aimio-app/tests/phase17_home_quick_open.rs` 共 11 条（主页渲染/混排/
  清空、最近工作区进宫格、最近文档打开、动作行对话框与设置转场、新建文档兜底与 `Ctrl+N`/活动工作区
  直接创建、快速打开过滤/Enter/行点击/Esc/遮罩/再次 Ctrl+P、工作区命中与进宫格、↑↓ 边界、
  空库/无匹配/截断提示、设置页屏蔽与打开期间阻断 Ctrl+N、IME 组合期 Enter 不提交、打开文档记工作区）；
  `tests/common::PAGES` 增加 `quick-open`（smoke_pages 亮暗首帧通过）；`layout.rs` 主页标记断言改用
  `Aimio-MD`，并新增 `home_layout_matches_reference_column_and_row_grid` 锁定重排几何（420 列宽、
  左对齐 x=10/x=36、logo 偏移 66、行高 32、组间距 20/组头 28、入口行紧接最近行、清空右缘内缩 4）。
- 性能实测（release）：50k 条目查询 `file-4999` 5 次 best **7.79ms** / avg **8.10ms**（目标 <8ms 边缘，
  已记报告/风险）；dev 测试 profile best 8.95 / avg 9.13ms。
- 截图自查（本地 `tmp/shots/`，不入库）：`phase17-home-{light,dark,narrow}.png`、
  `phase17-quick-open-{light,dark,narrow}.png`（亮暗 1400×900、窄窗 900×620 / 760×560）。
- 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked` 全绿；`check-size`、`check-secrets` 见收尾输出。
- 未跑/保留：未真机微软拼音组合输入手测（仅 Harness `compose` 模拟）；未单独 Harness 断言「未保存
  三选确认在快速打开后弹出」与弹层遮罩滚轮隔离；未重建安装版（等验收）；`cargo xtask selfcheck --perf`
  未跑（本阶段用 50k 单测替代性能实测）。

## 下一步（按优先级）

1. 所有者实机验收主页与快速打开（重点：视觉/间距/亮暗/窄窗滚动、最近清空、新建文档兜底、`Ctrl+P`
   真实输入法与中文输入、遮罩点击/滚轮、打开未保存文档的三选确认）。
2. 验收反馈修正 → 门禁复跑 → 重建安装版（不升版本号）→ 看板 Phase-17 移已验收、pages 当前等级
   按目测结论更新、本报告状态更新、CHANGELOG 标验收通过、CONTEXT 收尾。
3. 验收后 backlog 候选不变（Phase-8 剩余、收藏、全文搜索/命令面板另立项、50k 索引优化按需等）。

## 本轮修改文件

- 代码：`crates/aimio-config/src/{lib.rs,recent.rs}`、`crates/aimio-config/tests/config.rs`、
  `crates/aimio-workspace/src/{lib.rs,path.rs,recent.rs,quick_open.rs,quick_open_tests.rs}`、
  `crates/aimio-app/src/{app.rs,app_init.rs,boot.rs,lib.rs}`、`src/files/file_ops.rs`、
  `src/gallery/{mod.rs,snapshot.rs}`、`src/shell/{mod.rs,dialogs.rs,prompts.rs,shortcuts.rs,
  shortcuts_defs.rs,title_bar.rs,quick_open.rs}`、`src/ui/tokens.rs`、`src/workspace/{document.rs,
  home.rs}`、`src/workspace/sidebar/mod.rs`、`crates/aimio-i18n/locales/{zh-CN,en-US}/workspace.ftl`、
  `tests/common/mod.rs`、`tests/layout.rs`、`tests/phase17_home_quick_open.rs`。
- 文档：`docs/design/specs/phase-17/report.md`（新）、`docs/design/plans/phase-17-home-and-quick-open.md`、
  `docs/design/specs/phase-17/{00-home.md,01-quick-open.md}`、`docs/design/ui/pages.md`、
  `docs/design/roadmap/00-roadmap.md`、`CHANGELOG.md`、`docs/glossary.md`、本文件、
  `crates/aimio-workspace/README.md`、`crates/aimio-config/README.md`。
