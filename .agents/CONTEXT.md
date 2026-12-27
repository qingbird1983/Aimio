# 会话交接接口

- 更新：2026-12-27 · 会话主题：**治理校验清理 + Q-205-A 动作注册表统一（实现完成待验收）** · 分支 `main`
- 下一轮首项：所有者实机走查 Q-205-A（快捷键页四个新动作可录制、菜单标签/快捷键提示）→ 验收通过后重建安装版（0.1.0 不升）→ 进入 **Q-205-B** `aimio-core` 的 `edit` / `export` / `batch` CLI 命令（按 `aimio-actions` 注册表的 `cli` 字段落地）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）已发布。
- **规划（2026-12-27）**：新增方案 [phase-25-action-registry.md](../docs/design/plans/phase-25-action-registry.md)（两轮 grilling 所有者确认）；Q-205 拆两轮（本轮 Q-205-A 注册表/快捷键同源，下一轮 Q-205-B CLI 命令）；roadmap §1/§3.1/§4 同步。
- **治理校验清理（2026-12-27，提交 `e2baa2a`）**：
  - 用户级 `govern.py verify` 修 bug：链接检查跳过围栏/行内代码与任意 URI scheme（`data:` 等）、URL 解码、只扫 git 已跟踪+未忽略的 `.md`（跳过 `briefs/`、`tmp/` 等本地目录）、跳过 `third_party/` 等 vendor 与 `.agents/skills/*/references/` 外部文档快照。
  - 项目侧：删除 `.zcode/` 残留；旧 plan 里 20 处方括号「一票否决」标记改全角括号（不再误判占位符）；修复 30 处真实相对断链（docs/CHANGELOG/ADR/specs 深度与改名目标）。
  - `govern.py verify` 现全部通过（残留 0 / 占位符 0 / 断链 0 / check-size passed）。
- **Q-205-A 实现（2026-12-27，待所有者验收）**：
  1. 新 crate `crates/aimio-actions`（零依赖/零 UI/零 IO）：`ACTIONS` 36 条动作唯一真源（`id` 小写连字符、`label` i18n key、`group`、`default`、`cli` = `Core(command)` | `GuiOnly(reason)`、`gate`），查询 `action` / `specs_in_group` / `canonical_id`。
  2. app 同源：`shell/shortcuts_defs.rs` 保留 `cpui::actions!` 的 `Action` 枚举作 keymap 类型句柄（新增 `BlockDelete` / `BlockCopyMarkdown` / `ExportTranslation` / `ExportTo` 变体，测试锁定与注册表一一对应）；删 `Def`/`DEFS`，快捷键页 `settings_shortcuts.rs` 与 `shortcuts.rs` 直接消费 `ACTIONS`；`shortcuts::label(id)` 统一取显示名；更多菜单、块菜单、源码/富文本右键菜单、顶栏/侧栏/首页的键位与静态标签改经注册表或连字符 id。
  3. id 统一连字符（配置覆盖键如 `save-as` / `block-move-up`）；`aimio-config::Config::normalize_shortcut_ids` 在 load/save 归一旧下划线键（新旧并存新键优先，其他项保留）；`keymap` 对直接传入的旧覆盖表也容错归一。
  4. 补齐四个可录制动作（默认空、Document 组、快捷键页可见）：`export-translation`、`export-to`、`block-delete`、`block-copy-markdown`；`handle_actions` 接通导出与块级快捷键（块快捷键仅富文本编辑页聚焦时对光标顶层块生效，复用 `richtext::command::{delete_block_shortcut, copy_block_markdown_shortcut}` → `run_delete_block` / `run_copy_block_markdown`；块菜单同步挂上四项快捷键提示）。
  5. CLI 分类预登记 + T3 GUI-only 登记表（11 个窗口态动作）：`docs/design/ui/action-standards.md` §5 重写为逐动作矩阵（默认键位/gate/CLI）与 §5.2 登记表；§6 守卫清单、§7 待办（Q-205-A 勾选待验收，Q-205-B 留待下轮）同步。`translate` 类动作 `cli = translate`（T2 目标 Q-206），`find = scene`（T0 已有），`edit`/`export` 为 Q-205-B 目标。
  6. 守卫/测试：`aimio-actions` 单测 4 条；`shortcuts_defs::tests::action_enum_matches_the_registry_one_to_one`；`shortcuts_tests` 更新并新增四新动作断言；`aimio-config/tests/shortcuts_legacy.rs`；`structure_guard::action_ids_used_in_menus_and_shortcuts_exist_in_registry`；`tests/action_registry.rs` 锁定设置 › 快捷键页显示四个新动作标签。
  7. 文档：动作标准、`crates/aimio-actions/README.md`、根 `AGENTS.md` 仓库地图、架构总览、roadmap、CHANGELOG、方案状态同步；`Cargo.lock` 仅新增 workspace 成员 `aimio-actions`（无新增第三方依赖）。

## 本轮自验（2026-12-27，Q-205-A）

- `cargo fmt --all -- --check` 通过。
- `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0。
- `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1`：**111 targets / 1277 passed / 0 failed / 1 ignored**（`tmp/q205a-test2.log`；首轮曾 3 条块手柄用例失败——注册表误用 `settings-shortcut-block-move-up` 改了块菜单文案，改回菜单键 `richtext-block-move-up/down` 后全绿）。
- `scripts/check-size --quiet` 通过（2 项既有提醒：briefs 82>30、tmp >20）；`scripts/check-secrets --quiet` 通过（383 文件）；`govern.py verify` 全部通过。
- **未做**：实机/截图目测（快捷键页与菜单走查）、安装版重建（等所有者验收后按惯例执行）。

## 风险 / 待留意

- 动作注册表 `gate` 字段目前只作真源登记，不改运行时既有分发；`cli` 字段为「目标入口/分类」语义，`edit` / `export` / `translate` 命令本身尚未实现（Q-205-B / Q-206）。
- 用户级 `govern.py` 已做本地修改（verify 链接检查修正），影响所有使用该技能的项目的 verify 行为；如将来同步/重装技能需保留这些修正。
- 旧配置 `Config.shortcuts` 下划线键已在 load/save 归一；若其他调用方绕过 `Config::load` 直接构造覆盖表，`keymap` 仍容错，但 `bound`/`conflict` 查表只认连字符 id。
- 保留前轮遗留：应用内更新包含 prerelease（正式版发布后若要区分稳定/测试通道需另设计）；CI test 串行执行约 10~16 分钟（恢复并行前继续排查共享全局状态/异步加载测试）；工作区路径别名仅在 `gallery::open` 兜底；旧 `%APPDATA%\Aimio-MD` 不迁移。
