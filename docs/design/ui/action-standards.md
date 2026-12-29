# 动作、CLI 与快捷键统一标准（活文档）

- 状态：生效（2026-12-24，Q-204；所有者定调；2026-12-27 Q-205-A 动作注册表落地；Q-205-B T1 命令与 Q-206 T2 域命令/GUI-bridge 验收通过）
- 何时读：新增任何用户可执行动作、菜单项、工具栏按钮、快捷键、CLI 命令或 Agent 入口之前。
- 关联：[component-standards](component-standards.md) · [editing-flow-checklist](editing-flow-checklist.md) ·
  [Phase-18 设计 02（CLI 与 Agent 铺垫）](../specs/phase-18/02-core-cli-and-agent-groundwork.md) ·
  [standards/11 后端优先](../standards/11-backend-first.md)

## 1. 核心原则：一个动作，一套注册，多端暴露

**所有主要功能操作必须先在动作注册表定义一次**（稳定 action id + 名称 + 分组 + 执行入口 + 可用性门控 +
是否可撤销 + 默认快捷键 + CLI 暴露方式），界面菜单/工具栏/快捷键/CLI 只引用同一个动作，不再各自实现、
各自命名、各自硬编码快捷键。

- **动作 ID 唯一**：小写连字符，与 `shortcuts_defs.rs::Action` 及 `aimio-actions::ACTIONS` 一致（如 `save` /
  `quick-open` / `toggle-sidebar` / `block-move-up`）。注册表真源在零依赖 crate `crates/aimio-actions`；
  `aimio-app` 的 `Action` 枚举作 cpui keymap 类型句柄，由测试锁定与表一一对应。旧配置的下划线键
  （`save_as`）在读取与写盘时归一为连字符（`Config::normalize_shortcut_ids`），升级不丢用户录制。
- **后端优先**：能在无头后端完成的操作（解析/编辑/查询/保存前校验/导出/翻译等）必须有 `aimio-core` CLI
  入口；只能依赖窗口状态的操作（窗口控制、焦点面板、设置界面）列入 T3 GUI-bridge，必须提供 CLI 等价
  命令或明确登记为 GUI-only（带理由与计划，不得默默没有）。
- **快捷键单一来源**：默认键位只在 `shell/shortcuts_defs.rs` 的 `DEFS` 定义；菜单/工具提示/快捷键页从
  `shortcuts::stroke` / `shortcuts::tooltip` 读取；禁止组件硬编码键位或自定义捕获逻辑（cpui 文本编辑
  内部按键除外）。
- **可录制**：除明确保留的系统/平台键外，主要动作都可被用户重绑/清空、恢复默认；冲突校验与持久化走
  `Config.shortcuts`。

## 2. 动作注册表字段标准

| 字段 | 规则 |
|---|---|
| `id` | 稳定英文连字符 id，跨菜单/快捷键/CLI/配置持久化不复用、不改名 |
| `label` | i18n key；所有入口显示同一名称（菜单/快捷键页/按钮 tooltip 一致） |
| `group` | 与设置 › 快捷键分组一致（App / Document / View / Translation；后续可增 Group 但需登记） |
| `default` | 默认快捷键（cpui 语法如 `mod-shift-s`）；可空 = 未绑定，但必须在覆盖矩阵写明原因 |
| `action` | 执行入口：app 侧 `Action` 枚举 + `handle_actions` 分发（cpui keymap 句柄）；后端/CLI 入口由 `cli` 字段指向的命令承接，CLI 命令表 `schema::COMMAND_DOCS` 为准 |
| `cli` | 对应 `aimio-core <command>`（T0/T1/T2 无头）或 `aimio-md` GUI-bridge（T3）；无则标 `GAP` 并记 backlog |
| `gate` | 可用上下文（编辑态/阅读态/宫格/全局/设置页屏蔽）；不可用需禁用或提示，不静默失败 |

## 3. CLI 标准（`aimio-core`）

- 命令形态：`aimio-core <verb> [--options]`；统一 envelope `{"schema":"aimio.core/v1","ok":...,"command":...,
  "data|error":...,"warnings":[]}`；错误码/退出码按 Phase-18 设计 02（0 成功 / 2 参数输入 / 3 不支持 /
  4 IO 权限 / 1 内部）。`--input <path|->` stdin；`--output <path>` 默认 stdout；`--format json|jsonl|text`；
  默认只读、无网络；写盘必须显式 `--output`/`--in-place` 且原子写。
- 命令分层：
  - **T0 已有（v1，Phase-18）**：`capabilities` / `schema` / `parse` / `document` / `outline` / `links` /
    `footnotes` / `layout` / `scene` / `validate` / `version` / `help`。
  - **T1 主功能无头命令（下一批，Q-205）**：`edit`（应用核心编辑 ops：插入/删除/格式/块转换/源码编辑/
    table/callout 等，输出新文档或 diff）、`batch`（JSONL 请求列表，Agent/CI 批量）、`query`（caret/命中统一入口，
    若 `scene --query` 已覆盖可免）、`export`（Markdown → 纯文本/HTML/译文派生文件；不写原文）。
  - **T2 域命令（随后）**：`workspace`（扫描/路径/侧栏行/文件动作计划/保存前检查）、`translate`（切块/缓存/
    翻译会话导出）、`convert`/`assemble`（按需）、`settings`（读取/校验配置，不直接改敏感值）。
  - **T3 GUI 专属（必须显式登记）**：窗口控制/焦点/可见面板状态/设置界面打开；如需自动化，经
    `aimio-platform` IPC 提供 GUI-bridge 命令（单实例转发通道），不强行塞进无头 CLI。
- **能力自描述**：新增/变更命令必须同步 `schema::COMMAND_DOCS`、`capabilities`、`schema <command>` 与
  `crates/aimio-cli/README.md`；不更新视为未完成。
- **安全边界**：CLI 不读凭据明文、不打印密钥；网络只在明确命令与显式参数下允许；写盘校验路径并原子写；
  输出稳定排序、可复现。

## 4. 快捷键标准

- 默认键位统一 `mod-`（跨平台 Ctrl/Cmd）优先；Windows 上避免 `Ctrl+Alt+数字`（AltGr 冲突）——块转换
  默认留空由用户录制（现有决定）。
- 冲突检测：同一有效键位不得绑定两个动作（`shortcuts::conflicting_action` 口径）；页面内按键（如对话框）优先于全局，
  全局动作在输入法组合/弹窗打开/拖拽中按现有门控隔离，不新增旁路硬编码。
- 每个主要动作必须满足下列之一：① 有默认快捷键；② 明确无默认（理由写入矩阵，可由用户录制）；③ 明确 GUI-only。
- 菜单项/按钮提示显示键位：`shortcuts::hint` / `tooltip`；快捷键页可录制/恢复默认/清空；配置持久化在
  `Config.shortcuts`（按动作 id 存 stroke 文本），升级不丢。

## 5. 现状覆盖矩阵（2026-12-27 基线：Q-205-A 动作注册表 + Q-206 T2 CLI 与 GUI-bridge）

真源：`crates/aimio-actions/src/lib.rs` 的 `ACTIONS`。本表逐动作填写默认键位、上下文 gate 与 CLI 分类；
新增动作必须同步本表（守卫见 §6）。CLI 分类列写命令入口：`scene` 为 T0 已有入口，`edit` / `export` 为
T1（Q-205-B 落地），`translate` 为 T2（Q-206 落地），`GUI-only` 为 T3 登记（理由见 §5.2）。

### 5.1 动作 × 默认键位 × CLI × 上下文

| 动作 id | 分组 | 默认键位 | gate | CLI 分类 | 说明（空默认理由 / 现状） |
|---|---|---|---|---|---|
| `save` | Document | `mod-s` | Global | GUI-only | 写回原文仅经界面保存；CLI 只经 `edit --output` 产出新文档 |
| `save-as` | Document | `mod-shift-s` | Global | GUI-only | 系统保存对话框 |
| `open-file` | Document | `mod-o` | Global | GUI-only | 系统文件对话框与文档会话 |
| `add-folder` | Document | `mod-shift-o` | Global | GUI-only | 系统目录对话框与侧栏状态 |
| `find` | Document | `mod-f` | Editor | `scene` | T0 已有 `scene --query` 查询命中；面板导航为 GUI |
| `replace` | Document | `mod-h` | Editor | `edit` | T1 目标命令；当前界面可用 |
| `bold` | Document | `mod-b` | Editor | `edit` | 富编辑/源码选区格式 |
| `italic` | Document | `mod-i` | Editor | `edit` | 同上 |
| `strikethrough` | Document | `mod-shift-d` | Editor | `edit` | 同上 |
| `highlight` | Document | `mod-shift-h` | Editor | `edit` | 同上 |
| `inline-code` | Document | `` mod-` `` | Editor | `edit` | 同上 |
| `link` | Document | `mod-k` | Editor | `edit` | 同上 |
| `block-paragraph` | Document | （空） | RichEditor | `edit` | 空默认：Windows 上 `mod-alt-0..6` 等于 Ctrl+Alt，与 AltGr 输入冲突；用户录制 |
| `block-heading-1` | Document | （空） | RichEditor | `edit` | 同 `block-paragraph` |
| `block-heading-2` | Document | （空） | RichEditor | `edit` | 同上 |
| `block-heading-3` | Document | （空） | RichEditor | `edit` | 同上 |
| `block-heading-4` | Document | （空） | RichEditor | `edit` | 同上 |
| `block-heading-5` | Document | （空） | RichEditor | `edit` | 同上 |
| `block-heading-6` | Document | （空） | RichEditor | `edit` | 同上 |
| `block-move-up` | Document | `alt-up` | RichEditor | `edit` | 编辑页输入层消费；非编辑键录制走全局动作 |
| `block-move-down` | Document | `alt-down` | RichEditor | `edit` | 同上 |
| `block-copy-markdown` | Document | （空） | RichEditor | `edit` | 空默认：块菜单为主入口，避免误触；Q-205-A 补可录制 |
| `block-delete` | Document | （空） | RichEditor | `edit` | 空默认：删除破坏性，避免误触；Q-205-A 补可录制 |
| `export-translation` | Document | （空） | Document | `export` | 空默认：导出涉及覆盖确认/文件对话框；Q-205-A 补可录制 |
| `export-to` | Document | （空） | Document | `export` | 空默认：导出到… 必须经系统保存对话框；Q-205-A 补可录制 |
| `new-document` | App | `mod-n` | Global | GUI-only | 草稿/工作区兜底与编辑会话 |
| `toggle-sidebar` | App | `mod-]` | Global | GUI-only | 侧栏可见状态是窗口瞬态 |
| `settings` | App | `mod-,` | Global | GUI-only | 打开设置界面是窗口视图状态 |
| `quick-open` | App | `mod-p` | Global | GUI-only | 快速打开弹层是窗口导航状态 |
| `nav-home` | App | （空） | Global | GUI-only | 空默认：左上按钮常显为主入口，不抢键位；可录制 |
| `nav-back` | App | （空） | Global | GUI-only | 空默认：同上；可录制 |
| `nav-forward` | App | （空） | Global | GUI-only | 空默认：同上；可录制 |
| `layout-source` | View | `mod-1` | Document | GUI-only | 页面布局是窗口瞬态 |
| `layout-split` | View | `mod-2` | Document | GUI-only | 同 `layout-source` |
| `layout-preview` | View | `mod-3` | Document | GUI-only | 同 `layout-source` |
| `translate` | Translation | `mod-t` | Document | `translate` | T2 目标域命令（切块/缓存/导出派生文件） |
| `translation-replace` | Translation | `mod-shift-1` | Document | `translate` | 同上 |
| `translation-side-by-side` | Translation | `mod-shift-2` | Document | `translate` | 同上 |
| `translate-selection` | Translation | `mod-shift-t` | Editor | `translate` | 同上；选区直调 provider 归翻译域 |

### 5.2 T3 GUI-only 登记表

以下动作只能依赖窗口状态，登记为 GUI-only（`CliSurface::GuiOnly`，理由与注册表一致）。Q-206 起，前六条白名单动作
可经 `aimio.exe --bridge <action-id>` 通过 `aimio-platform` IPC 触发（单向转发，无应答）；其余保持纯界面
（系统对话框、写盘确认或文档会话），不强行塞进无头 CLI：

| 动作 id | 登记理由 | GUI-bridge |
|---|---|---|
| `save` | 写回原文仅经界面保存动作；CLI 只经 `edit --output` 产出新文档 | 否（写盘确认） |
| `save-as` | 另存为经系统保存对话框 | 否（系统保存对话框） |
| `open-file` | 打开文件经系统文件对话框与文档会话 | 否（系统文件对话框） |
| `add-folder` | 添加工作区经系统目录对话框与侧栏状态 | 否（系统目录对话框） |
| `new-document` | 新建文档经草稿 / 工作区兜底与编辑会话 | 否（文档会话） |
| `toggle-sidebar` | 侧栏可见状态是窗口瞬态 | 是（`toggle-sidebar`） |
| `settings` | 打开设置界面是窗口视图状态 | 是（`settings`） |
| `quick-open` | 快速打开弹层是窗口导航状态 | 是（`quick-open`） |
| `nav-home` | 主页切换是窗口页面导航状态 | 否（页面导航） |
| `nav-back` | 后退是窗口页面历史瞬态 | 否（页面导航） |
| `nav-forward` | 前进是窗口页面历史瞬态 | 否（页面导航） |
| `layout-source` | 页面布局是窗口瞬态 | 是（`layout-source`） |
| `layout-split` | 页面布局是窗口瞬态 | 是（`layout-split`） |
| `layout-preview` | 页面布局是窗口瞬态 | 是（`layout-preview`） |

### 5.3 命令阶段与去向

- **T0 已有（Phase-18 v1）**：`capabilities` / `schema` / `parse` / `document` / `outline` / `links` / `footnotes` /
  `layout` / `scene` / `validate` / `version` / `help`（`find` 的查询能力由 `scene --query` 覆盖）。
- **T1 主功能（Q-205-B，2026-12-27 所有者验收通过）**：`edit`（格式/链接/块转换与块操作/替换/源码编辑/表格/callout 等 ops，输出新文档；显式 `--output` 或 `--in-place` 原子写）、
  `export`（Markdown → 规范化 markdown / 纯文本 / 语义化 HTML 片段；禁止覆盖原文件；译文派生文件归 Q-206 `translate`）、
  `batch`（JSONL 请求列表，每行响应含 `id`）。
- **T2 域命令（Q-206，2026-12-27 所有者验收通过）**：`workspace`（只读扫描/侧栏行/路径/链接/文件动作计划）、
  `translate`（切块/缓存计划/视图渲染/译文派生导出；无网络、不调用 provider）、`settings`（配置只读校验与脱敏显示；不改配置）。
- **T3 GUI 专属**：见 §5.2 登记表；白名单六动作经 `aimio-platform` IPC GUI-bridge（`aimio.exe --bridge <action-id>`）触发，其余保持纯 GUI-only。
- **结论**：Q-205-A 完成动作注册表真源与四个可录制项补齐；Q-205-B / Q-206 完成 T1/T2 命令并自动检查
  「注册表 Core 命令均已实现、动作矩阵与注册表一致、GUI-bridge 白名单 ⊆ GuiOnly、app 分派覆盖白名单」（守卫见 §6）。

## 6. 执行器与评审清单

- 新动作 PR 必须同时改：`crates/aimio-actions/src/lib.rs` 的 `ACTIONS`、`shortcuts_defs.rs` 的 `Action` 枚举、
  动作执行入口、菜单/按钮（同一 label/提示）、CLI `schema::COMMAND_DOCS`（若 T0~T2）或动作矩阵标记 T3/缺口、
  `Config.shortcuts` 可录制验证。
- 守卫/测试：`aimio-actions` 单测（id 唯一/连字符/默认无冲突/CLI 分类非空/文档矩阵 §5.1、§5.2 与注册表一致/bridge 白名单 ⊆ GuiOnly）；
  `shortcuts_defs::tests::action_enum_matches_the_registry_one_to_one`；
  `structure_guard::action_ids_used_in_menus_and_shortcuts_exist_in_registry`；`aimio-config` 旧下划线键归一测试；
  设置 › 快捷键页测试（`action_registry::settings_shortcuts_page_lists_export_and_block_actions`）；`shortcuts` 录制/冲突/恢复默认单测；
  `aimio-cli` envelope/schema/错误码测试与 `domains.rs` 守卫（注册表每个 `Core(cmd)` 都在 `schema::COMMAND_DOCS`/`capabilities` 命令表）；
  `aimio-app` `single_instance` 测试（bridge 分派覆盖 `GUI_BRIDGE_ACTIONS`）；`aimio-platform` bridge 消息分类与管道测试。
- 评审检查：是否已有动作被重复实现/硬编码快捷键/只做界面没 CLI 计划；是否遗漏快捷键页分组与提示；
  菜单动态文案（如编辑/预览锁、取消翻译）保留例外，不计入同源静态标签；GUI-only 是否登记 §5.2 且可桥接动作在
  `GUI_BRIDGE_ACTIONS` 并有 app 分派；T2 域命令是否保持只读/无网络/脱敏边界。

## 7. 待办（Q-205 / Q-206）

- [x] **Q-205-A**（2026-12-27 所有者验收通过，按所有者要求暂不构建安装版；[方案](../plans/phase-25-action-registry.md)）：统一动作注册表
      （`aimio-actions` 零依赖 crate：id/label/group/default/cli/gate）与 app 菜单/快捷键页/键位查询同源；唯一 id 统一连字符
      （旧配置下划线键读取归一、写回新键）；补齐导出译文/导出到/删除块/复制 Markdown 可录制项（默认空）；
      `cli` 字段填 T1 目标或 T3 `GuiOnly(reason)` + T3 登记表（§5.2）。
- [x] **Q-205-B**（2026-12-27 所有者验收通过；[方案](../plans/phase-25-action-registry.md)）：`aimio-core` 实现
      `edit` / `export` / `batch` CLI 命令（复用 `aimio-markdown` 公开编辑与导出入口；`export` 含 markdown/text/html，
      译文派生文件归 Q-206 `translate`；不写原文件除显式 `--output`/`--in-place` 且原子写）；`action-standards` 覆盖矩阵
      的 `edit`/`export` 目标已落地，`scene`（find）为 T0，`translate` 目标待 Q-206；`capabilities`/`schema`/`help` 同步。
- [x] **Q-206**（2026-12-27 所有者验收通过；[方案](../plans/phase-25-action-registry.md) §8）：`workspace` / `translate` /
      `settings` T2 域命令（只读、无网络、脱敏）、T3 GUI-bridge 白名单与 `aimio-platform` IPC 转发、动作矩阵/注册表/CLI 命令表自动守卫；
      `translate --action export` 收口译文派生文件。
