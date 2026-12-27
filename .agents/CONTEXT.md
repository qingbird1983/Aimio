# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-205-A 验收 + 桌面 dev 启动脚本修复 + Q-205-B CLI `edit`/`export`/`batch`（实现完成待验收）** · 分支 `main`
- 下一轮首项：所有者验收 Q-205-B（CLI 三命令；无需安装版则跳过构建）→ 进入 **Q-206** `workspace`/`translate`/`settings` 域 CLI 与 T3 GUI-bridge 登记/守卫（`translate` 类动作的 `cli = translate` 待落地；`export` 的译文派生文件也归 Q-206）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）已发布。
- **Q-205-A 动作注册表统一（2026-12-27 所有者验收通过；按所有者要求暂不构建安装版）**：提交 `1731496`；`crates/aimio-actions` 真源（36 动作）、app 菜单/快捷键/提示同源、旧配置下划线键归一、四个可录制动作、T3 GUI-only 登记表；详见上轮 CONTEXT/CHANGELOG 与该提交。
- **桌面 dev 启动 bat**（本机桌面，不入库，不在仓库写绝对路径）：已改指向 `target\debug\aimio.exe`（原 `aimio-md.exe` 改名残留）；未运行 bat 本身（会打开 GUI）。
- **治理校验清理（提交 `e2baa2a`）**：用户级 `govern.py verify` 修 bug（链接检查跳过围栏/行内代码、URI scheme、URL 解码、只扫 git 跟踪+未忽略文档、跳过 vendor 与技能 references 快照）；删 `.zcode/`、旧 plan 20 处方括号「一票否决」改全角括号、修 30 处真实断链；`verify` 全部通过。
- **Q-205-B CLI 主功能命令化（2026-12-27 实现完成，待所有者验收）**：
  1. `aimio-core edit --input <md|-> --ops <json|-> [--in-place]`：`crates/aimio-cli/src/commands/edit/{mod.rs,ops.rs}`；顺序应用 15 种 ops（`replace_all`/`toggle_format`/`set_link`/`apply_link`/`insert_text`/`delete_selection`/`paste`/`set_block_kind`/`move_block`/`delete_block`/`block_markdown`/`edit_source_block`/`set_code_language`/`set_callout_head`/`table_edit`），复用 `aimio-markdown::document` 公开规划/导出入口；位置 `{block,offset,children?,cell?}` + `selection{anchor,caret}`；JSON `data.{changed,ops_applied,markdown,results,block_count,semantic_hash,in_place}`；`--format text` 输出 Markdown；`--in-place` 原子写回并保留末尾换行（与 stdin/`--output` 互斥）；失败 op 立即返回带 `op_index`/`op`/`applied_before` 的错误且不写盘；`--ops -` 从 stdin 读 ops（`--input -` 不可同用）。
  2. `aimio-core export --input <md|-> --to <markdown|text|html>`（`commands/export.rs`）：后端新增 `aimio-markdown::document::{export_plain_text, export_html}`（`crates/aimio-markdown/src/document/export_text.rs`，纯逻辑归后端）；`--output` 原子写派生文件并拒绝指向输入原文（`same_path` canonicalize 比较）；`--format text` 输出派生内容。
  3. `aimio-core batch --input <jsonl|->`（`commands/batch.rs`）：每行 `{"id","command","args"}` → 每行响应 envelope（`id` 插在最前）；`args` 布尔 true→flag、false/null 省略、对象/数组→JSON 字符串；复用 `dispatch`；坏行/未知命令/失败命令逐行隔离不中断；默认且仅支持 `--format jsonl`（`args.rs` 对 batch 默认 jsonl、`main.rs` 对 batch 直接输出逐行文本）；支持 `--output`。
  4. 自描述：`commands/schema.rs` 拆为 `commands/schema/{mod.rs,input.rs,output.rs}`；`COMMAND_DOCS` 15 命令、新增 input/output schema、`features` 增 `edit-ops`/`export-markdown-text-html`/`batch-jsonl`、`security.writes` 更新、`HELP_TEXT` 更新；`crates/aimio-cli/README.md` 同步。
  5. 文档：Phase-25 方案新增 §7（Q-205-B 追加方案；原独立 q-205-b 方案文件已并入并删除以免文档数超软上限）；action-standards §5.3/§7、roadmap、CHANGELOG 同步。
  6. 测试：`crates/aimio-cli/tests/edit_export_batch.rs` 7 条；`export_text` 单测 2 条；`tests/cli.rs` 命令清单/计数 15 更新。

## 本轮自验（2026-12-27，Q-205-B）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0。
- `cargo test -p aimio-cli` 15 passed（cli 6 + dependency_guard 2 + edit_export_batch 7）；`cargo test -p aimio-markdown export_text` 2 passed。
- 全量 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1`：**112 targets / 1286 passed / 0 failed / 1 ignored**（`tmp/q205b-test.log`）。
- `scripts/check-size --quiet` 通过（2 项既有提醒：briefs 82>30、tmp >20）；`scripts/check-secrets --quiet` 通过（383 文件）；`govern.py verify` 全部通过。
- **未做**：安装版构建（所有者要求暂不构建）；未在真实 GUI 中演示（本次为 CLI 功能）。

## 风险 / 待留意

- `export` 的 HTML 为语义化片段（无 `<html>/<head>`/样式主题）；`LinkTarget::Ref` 链接输出 `#ref-<identifier>` 锚点，完整引用定义解析未做；纯文本导出保留列表标记与表格 tab 分隔，格式契约以 `document/export_text.rs` 单测为准。
- `export` 不产出译文派生文件（归 Q-206 `translate`）；T2/T3 命令（`workspace`/`translate`/`settings`/GUI-bridge）未做。
- `batch` 内请求等价单命令参数，若带 `output`/`in-place` 会写盘（显式参数才生效）；`batch` 输出固定 JSONL（`--format text` 拒绝）。
- `edit` 每条 op 独立规划顺序应用，无撤销历史/事务列表；块级 op 定位取块内首个可编辑叶起点。
- 用户级 `govern.py` 有本地修改（verify 链接检查修正），重装/同步技能时需保留。
- 保留前轮遗留：应用内更新包含 prerelease；CI test 串行约 10~16 分钟（恢复并行前继续排查共享状态测试）；工作区路径别名仅在 `gallery::open` 兜底；旧 `%APPDATA%\Aimio-MD` 不迁移。
