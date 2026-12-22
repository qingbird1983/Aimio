# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**Phase-17 主页重设计与快速打开：方案/设计定稿（待实施）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- Q-186~Q-189 已验收（本轮不改）。**Phase-17 已立项**（roadmap §1.1 进行中）：
  方案与两份设计稿经两轮 grilling 所有者确认「按推荐」定稿，**实现尚未开始**（Q-190 起未建代码）。
- 本轮改动在 `main` 提交（仅文档：方案/设计稿/看板/pages/CONTEXT），未推送。

## 本轮产出（Phase-17 设计定稿）

- [方案](../docs/design/plans/phase-17-home-and-quick-open.md)：目标 / 范围 / 方案要点 / 里程碑
  Q-190~Q-193 / 验收 A1~A7 / 风险。
- [主页设计稿](../docs/design/specs/phase-17/00-home.md)：功能口径、视觉规格、后端接口、i18n、验收。
- [快速打开设计稿](../docs/design/specs/phase-17/01-quick-open.md)：交互口径、视觉规格、匹配规则、
  App 接线、i18n、验收。
- 看板：§1.1 Phase-17 进行中行；§3 主页收藏备注（预留位置、另行立项）；§4 决策日志两条；
  §5 风险簿一条。`docs/design/ui/pages.md`：主页行覆盖更新 + 新增「快速打开弹层」行（当前等级 —）。

## 已确认口径（红线，不重议）

- **范围**：本轮 = 主页本体 + 快速打开；**收藏不进本轮**（backlog 预留位置）；不做全文搜索、
  命令面板、拼音/首字母、克隆仓库、多窗口/标签页、单条最近移除、最近「更多/展开全部」。
- **主页视觉**：壳顶栏/侧栏分组不变；主区单列外宽上限 720、左右 24、水平居中、垂直居中偏上
  （顶留白 `max(48,(可用高−内容高)×0.36)`，底 ≥60，超出滚动）；标识区 `Aimio-MD` 20 +
  `版本 {version}` 11 灰 + 副标题 11 灰（`home-tagline`）；快速打开入口框高 40、圆角 8、
  `theme.secondary` 底、左 `Search`+「快速打开…」13 灰、右快捷键 11 灰（只触发弹层）；
  四行动作（新建文档 `FilePlus`/打开文件 `FolderOpen`/添加文件夹 `FolderPlus`/设置 `Settings`），
  行高 30、高亮左右 14/上下 1/圆角 4、悬停 `row_fills.0`/按下 `.1`、图标槽 18 内字形 16、
  文字左缘 x=44（672 净宽列内）、右侧快捷键 11 灰右缘 x=650；组间距 品牌→快速打开 20、
  →动作 16、→最近 28、组头→列表 6。
- **最近区**：文档+工作区混排、最多 8 条、按 `opened_at` 降序（tiebreak：location 小写→name 小写
  →文档先→path）；副文本文档=父目录、工作区=完整路径；组头「最近」13 左缘 x=22 + 右「清空」
  11 灰（有内容才显；即时、无确认、无 toast；`clear_recent` 同时清 `recent` 与
  `recent_workspaces` 并 `invalidate_recent_cache`）；空态 11 灰；点击文档走现有链路、点击工作区
  `gallery::open`（含转场，按下先 `press_nav(Switch,false)`）；快照与实时共用视觉函数。
- **新建文档无目录兜底**（主页动作与 `Ctrl+N` 共用）：活动工作区 → `recent_workspaces` 首个存在目录
  → `None` 时弹选文件夹（新 `FileAction::NewDocumentIn`，key `"new-document-in"`），收割时
  `add_workspace` → `create_document`；取消无动作。
- **数据/后端（ADR-0016）**：
  - `aimio-config`：`RecentWorkspace { path, opened_at }`、`Config.recent_workspaces`
    （`#[serde(default)]`，FORMAT_VERSION 不升）、`RECENT_WORKSPACE_LIMIT = 20`、
    `remember_workspace`（`recent_key` 去重同 remember_document）、`clear_recent`。
  - `aimio-workspace::recent`：`RecentKind/RecentEntry`、`recent_entries(workspaces, recent,
    recent_workspaces, limit)`、`remember_workspace(config, path)`；`new_document_dir(active, recent)`
    （归 workspace 公开入口）；`normalize_config_paths` 同步规范化 `recent_workspaces`。
  - 写入时机：`add_workspace`、`gallery::open`（工作区根）、`switch_to`（所属工作区根）、
    `remove_workspace` 清理；均 `save_config`（同帧可合并）。
  - `aimio-workspace::quick_open`：`QuickOpenKind/QuickOpenEntry{kind,path,name,location}`、
    `collect_entries(workspaces, scanned)`（零 IO、去重、工作区在前）、
    `search(entries, query, limit) -> QuickOpenResults{hits,truncated}`、
    `recent_hits(recent)`；`QuickOpenHit{entry, name_ranges}`（仅 name 标字节区间）。
- **快速打开**：
  - 动作 `Action::QuickOpen = "quick-open"`；`DEFS`：`id "quick_open"`、`label "menu-quick-open"`、
    `group App`、`default "mod-p"`。允许上下文：非 `MainView::Settings`、`app.unsaved.is_none()`、
    无挂起 prompt、无在途 `Dialogs`；弹层开时 `handle_actions` 只处理 toggle 后 return（阻断其它
    全局动作）；再按 `Ctrl+P` 关闭；关闭清 query/selected/scroll + `ui.clear_focus()`。
  - 范围 = 已添加工作区文档（扫描树 `.md`/`.markdown`）+ 工作区根；空查询 = `recent_entries(...,
    8)` → `recent_hits` + 组头「最近」高 30；非空 = `search(..., 50)` + 截断提示。
  - 匹配：trim + 空白分词 AND；大小写不敏感按字符映射回原字节范围；每 token 在 name/location
    分别取优：连续 tier 0(name)/2(location)、分散 tier 1/3，score 位置（分散 +1000）；排序键
    `worst_tier → tier_sum → score_sum → name 字符数 → location 字符数 → 小写字典序 → path`；
    `name_ranges` 合并相邻/重叠；中文按字符；单测覆盖。
  - 弹层视觉：根层 `title_bar::root` 末尾 `shell::quick_open::render`；遮罩 `theme.scrim` 全屏
    Fill（点击/右键关闭）；卡片宽 `min(640, w−48)`、水平居中、顶 `max(48, h×0.10)`、最大高
    `min(480, h−96)`、圆角 12、`theme.surface`+1px `border`+`shadow(16,4,theme.shadow)`；输入行 48
    （`text_input(...).unframed().placeholder(...)` + `focus_ring(false)`，官方 IME）；结果行高 44
    （高亮左右 6/上下 1/圆角 4、`row_fills` 悬停 `.0` 选中 `.1`、图标槽 18 内 16、文字块 x=40；
    名称 13 命中 `accent` 不加粗 + 路径 11 灰）；空态 88；脚注 28（左键位提示、截断时右提示）；
    淡入 120ms（`reduce_motion` 直显）、关闭立即。
  - 操作：↑↓ 边界停住、选中滚入可见（`ui.scroll()` + `quick_open_scroll` + `ui.set_scroll_offset`/
    `scroll_offset`，组头 30 计入偏移）；Enter 打开（IME 组合期不触发，实现前核对 cpui 官方 API）；
    Esc/遮罩关闭；行点击直接打开；打开前先关弹层：文档 `open_document`（未保存三选照旧）、工作区
    `gallery::open`（转场 + 侧栏分档联动）。
  - 缓存：`quick_open_entries` 按 `(scan_generation, workspaces.len())` 重建；`quick_open_hits` 按
    query/代次重算，不每帧匹配；命中上限 50。
- **通用红线**：ADR-0016 UI 零纯逻辑；原文仅「保存」写回；Winc(GPL) 只读不抄；文档中文、代码/
  commit 英文；不推送/不升版本；单文件 ≤600 行（`home.rs` 超限拆 `workspace/home/` 子模块，
  `quick_open.rs` 超限拆 `shell/quick_open/`）。

## 下一步（按优先级，Phase-17 实施）

1. **Q-190 后端**：`aimio-config` 最近工作区字段/方法 + `normalize_config_paths` 覆盖；
   `aimio-workspace::recent`、`new_document_dir`、`quick_open`（收集/匹配/排序/ranges/recent_hits）
   与单测。
2. **Q-191 主页**：视觉重做（标识/快速打开入口/四行动作/最近混排/清空/空态/快照同步）、
   `FileAction::NewDocumentIn` 与新建兜底、最近写入时机接线（add_workspace / gallery::open /
   switch_to / remove_workspace）、i18n 新 key（删旧 `home-welcome-*`）；Harness 测试 + `shot --page home`。
3. **Q-192 快速打开**：`shell/quick_open.rs` 弹层 + `Action::QuickOpen`/DEFS + handle_actions 拦截 +
   主页入口接线 + 离屏样本 `boot::offscreen("quick-open")`；Harness 行为测试。
4. **Q-193 收尾**：50k 匹配耗时实测（目标 < 8ms/次）、IME 组合手测、i18n 中英核对、`pages.md` 当前等级、
   CHANGELOG、阶段报告 `docs/design/specs/phase-17/report.md`、门禁全绿、所有者验收后重建安装版。

## 关键证据 / 注意

- 实现注意：弹层渲染放 `title_bar::root` 末尾（根层直接子，Q-189 纪律）；借用纪律先取数据/结果再声明 UI；
  图标可用 `FilePlus/FolderOpen/FolderPlus/Settings/Search/FileText/Folder`；快捷键文本用
  `shell::menu::shortcut_text(&config, id)`；`shortcuts::hint` 返回 `Shortcut`。
- 风险（roadmap §5）：50k × 多词匹配预算；IME 组合期 Enter；遮罩/浮层穿透；`text_input().unframed()`
  与图标/autofocus 组合按 cpui 官方 API 核对；清空最近会同时清宫格「最近访问」排序值（已知影响）。
- 本轮修改文件（文档）：`docs/design/plans/phase-17-home-and-quick-open.md`（新）、
  `docs/design/specs/phase-17/00-home.md`（新）、`docs/design/specs/phase-17/01-quick-open.md`（新）、
  `docs/design/roadmap/00-roadmap.md`、`docs/design/ui/pages.md`、`.agents/CONTEXT.md`。
