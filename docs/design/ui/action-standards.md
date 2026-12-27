# 动作、CLI 与快捷键统一标准（活文档）

- 状态：生效（2026-12-24，Q-204；所有者定调）
- 何时读：新增任何用户可执行动作、菜单项、工具栏按钮、快捷键、CLI 命令或 Agent 入口之前。
- 关联：[component-standards](component-standards.md) · [editing-flow-checklist](editing-flow-checklist.md) ·
  [Phase-18 设计 02（CLI 与 Agent 铺垫）](../specs/phase-18/02-core-cli-and-agent-groundwork.md) ·
  [standards/11 后端优先](../standards/11-backend-first.md)

## 1. 核心原则：一个动作，一套注册，多端暴露

**所有主要功能操作必须先在动作注册表定义一次**（稳定 action id + 名称 + 分组 + 执行入口 + 可用性门控 +
是否可撤销 + 默认快捷键 + CLI 暴露方式），界面菜单/工具栏/快捷键/CLI 只引用同一个动作，不再各自实现、
各自命名、各自硬编码快捷键。

- **动作 ID 唯一**：小写连字符，与现有 `shortcuts_defs.rs::Action` 命名一致（如 `save` / `quick-open` /
  `toggle-sidebar` / `block-move-up`）。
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
| `action` | 执行入口：后端命令名（CLI 同源）或现有 `App` 方法；CLI 命令表 `schema::COMMAND_DOCS` 为准 |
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

## 5. 现状覆盖矩阵（2026-12-24 基线；缺口进 Q-205）

### 5.1 主要动作 × 快捷键 × CLI

| 动作域 | 动作 id / 示例 | 快捷键（现状） | CLI 现状（aimio-core） | 缺口 / 去向 |
|---|---|---|---|---|
| 文档打开/新建/保存 | `open-file` `new-document` `save` `save-as` | 有（mod-o/n/s/shift-s） | `document`（解析/往返检查），无读写文件主流程 | Q-205：`document`/`edit` 输出到 `--output`；GUI 打开/保存为 T3 bridge |
| 编辑格式/链接（富编辑） | `bold` `italic` `strikethrough` `highlight` `inline-code` `link` | 有 | 无 `edit` 命令 | Q-205：`edit --ops` 覆盖 `apply_format`/`apply_link`/块转换/源码编辑（后端已具备事务） |
| 块操作（上移/下移/删除/复制 Markdown） | `block-move-up` `block-move-down`（删除/复制仅菜单） | 上移/下移有 Alt+↑/↓；删除/复制无默认（菜单） | `document` 可输出块，无 move/delete 应用命令 | Q-205：`edit --ops` 覆盖 `block_ops`；快捷键补删除/复制（可空默认需登记） |
| 块转换/标题 | `block-paragraph` `block-heading-1..6` 等 | 默认空（可录制） | 无 | Q-205：`edit` ops + 快捷键页录制；矩阵登记默认空原因 |
| 侧栏/布局/设置/快速打开 | `toggle-sidebar` `layout-source/split/preview` `settings` `quick-open` | 有 | GUI-only（窗口/视图状态） | 登记 T3 GUI-only；不强行 CLI |
| 查找/替换 | `find` `replace` | 有（编辑态） | `scene --query` 可查命中；无替换命令 | Q-205：`query`/`edit --ops replace`；GUI-only 面板导航登记 |
| 翻译 | `translate` `translation-replace` `translation-side-by-side` `translate-selection` | 有 | 无 | Q-205/Q-206：`translate` 域命令（切块/缓存/导出派生文件） |
| 导出译文/导出文档 | 仅菜单（导出译文/导出到…） | **无默认/未进 DEFS** | 无 | Q-205：进动作注册表 + `export` 命令；快捷键页可录制 |
| 目录/大纲、Git/工作区扫描、设置项 | 部分仅界面交互 | 无 | 无 / 部分 `--workspace` 概念 | Q-206：`workspace` 域命令 + 动作注册表 |
| 撤销/重做/选区/剪贴板 | 富编辑依赖 cpui/自研输入模型快捷键 | 硬编码在编辑器输入层（未进 DEFS） | `edit` 可做事务 | 登记编辑器内部键位例外；若需可录制再立项 |
| 窗口控制/主题/宫格视图/拖拽 | GUI-only | 无/菜单 | GUI-only | 列 T3 GUI-bridge 登记表 |

**结论**：目前 v1 CLI 只覆盖核心后端读取/排版/场景/校验（T0）；编辑应用（T1）、翻译/导出/工作区（T2）与
GUI 状态（T3）均缺命令入口。**Q-205 先做 `edit` + `export` + 动作注册表统一（菜单/快捷键/CLI 同 id），
再补 T2/T3 命令。** 在完成前，新增主要功能必须同时登记本矩阵，不得只做界面入口。

## 6. 执行器与评审清单

- 新动作 PR 必须同时改：`shortcuts_defs.rs`（若进快捷键）、动作执行入口、菜单/按钮（同一 label/提示）、
  CLI `schema::COMMAND_DOCS`（若 T0~T2）或动作矩阵标记 T3/缺口、`Config.shortcuts` 可录制验证。
- 守卫/测试：`shortcuts` 单测与设置页测试（键位录制/冲突/恢复默认）；`aimio-cli` envelope/schema/错误码测试；
  新增命令必须过 `cargo test -p aimio-cli`。
- 评审检查：是否已有动作被重复实现/硬编码快捷键/只做界面没 CLI 计划；是否遗漏快捷键页分组与提示。

## 7. 待办（Q-205 / Q-206）

- [ ] **Q-205-A**（本轮进行中，[方案](../plans/phase-25-action-registry.md)）：定义统一动作注册表（`aimio-actions` 零依赖 crate：
      id/label/group/default/cli/gate），由 `shortcuts_defs.rs` + 菜单/按钮/快捷键页同源共用；唯一 id 统一连字符（旧配置下划线键归一兼容）；
      补齐导出译文/导出到/删除块/复制 Markdown 可录制项（默认空）；`cli` 字段填 T1 目标或 T3 `GuiOnly(reason)` 并写 T3 登记表。
- [ ] **Q-205-B**（下一轮）：实现 `edit` / `export` / `batch` CLI 命令（复用 `aimio-markdown` / `aimio-editor` / `aimio-translate`
      公开入口，不写原文件除显式 `--output`/`--in-place` 且原子写），按注册表 `cli` 字段落地；覆盖矩阵填满。
- [ ] **Q-206**：`workspace` / `translate` / `settings` T2 命令与 T3 GUI-bridge 登记；自动检查“主要动作
      必须可 CLI 或登记 T3”的守卫/脚本。
