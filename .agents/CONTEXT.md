# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-205-A/B 与 Q-206 全部验收通过 + 安装版重建** · 分支 `main`
- 下一轮首项：按 §3.1 backlog 顺序取下一项（长函数清理、测试债务等）；无待验收项。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0（不改）；仓库 `qingbird1983/Aimio`（public）；`v0.1.0` 测试版（prerelease）已发布。
- **Q-205-A 动作注册表统一（2026-12-27 所有者验收通过）**：提交 `1731496`；`crates/aimio-actions` 真源（36 动作）、app 菜单/快捷键/提示同源、旧配置下划线键归一、四个可录制动作、T3 GUI-only 登记表。
- **Q-205-B CLI 主功能命令化（2026-12-27 所有者验收通过）**：提交 `7b8e2b9`；`aimio-core` 新增 `edit`（15 种 JSON ops，显式 `--in-place` 保留末尾换行）、`export`（markdown/text/html，禁止覆盖原文件；后端 `document/export_text.rs`）、`batch`（JSONL 每行 envelope，坏行隔离）；`commands/schema.rs` 拆为 `schema/{mod,input,output}.rs`；`COMMAND_DOCS` 15 命令。CLI 不随 GUI 安装包分发（`installer/aimio.iss` 只含 `aimio.exe` / LICENSE / THIRD-PARTY-NOTICES.md）；安装版已随同批 Q-206 验收重建。
- **Q-206 T2 域命令与 T3 GUI-bridge（2026-12-27 所有者验收通过）**：提交 `9f61279`；
  1. `aimio-core workspace --input <dir|spec|-> [--action scan|rows|path|link|save-as|validate-name|next-path|targets]`（`commands/workspace.rs`）：复用 `aimio-workspace` 公开扫描/侧栏行/路径/链接/文件计划入口；全部只读。`scan` 目录缺失 `NOT_FOUND`、非目录/坏规格 `INVALID_INPUT`。
  2. `aimio-core translate --input <md|-> [--action plan|render|export] [--cache <path>] [--view both|translation|source]`（`commands/translate.rs`）：复用 `aimio-translate` 公开切块/计划/渲染/导出入口；`export` 收口译文派生文件（`derived_path` + 显式 `--output` 原子写且禁止指向原文件，纯译文文件配 `--format text`）；无网络、不调用 provider、不读凭据。
  3. `aimio-core settings [--input <config.json>] [--action show|validate|path]`（`commands/settings.rs`）：`aimio-config::Config::load_read_only`（同迁移/归一规则但绝不写回旧版本配置，`Config::load` 行为不变）；`show` 将 `providers[].api_key` 非空值替换为 `<redacted>` 并标 `api_key_set`；`validate` 不输出配置值；`path` 不读文件；显式缺失 `NOT_FOUND`、坏 JSON/版本不符 `INVALID_INPUT`、`--input -` 拒绝；`--output` 禁止指向输入配置（`commands::ensure_output_not_source` 共用）。
  4. T3 GUI-bridge：`aimio-actions::GUI_BRIDGE_ACTIONS`（`toggle-sidebar` / `settings` / `quick-open` / `layout-source` / `layout-split` / `layout-preview`，⊆ `GuiOnly`）+ `is_gui_bridge`；`aimio-platform` 新增 bridge 消息前缀 `\u{1}bridge:<id>`、`Incoming.bridge`、`send_bridge_to_running`；`aimio.exe --bridge <action-id>`（已有实例经 IPC 转发，无实例启动并排队；无效 id 报错退出 2）；app `pending_bridge` + `apply_pending_bridge`（每帧消费，落点路由主窗口/存活子窗口）；`save`/`save-as`/`open-file`/`add-folder`/`new-document` 保持纯 GUI-only 不桥接。
  5. 自描述与文档：`COMMAND_DOCS` 18 命令、三命令 schema、`features` 增 `workspace-scan-rows-path` / `translate-units-cache-export` / `settings-config-validate`、`security.writes`、`HELP_TEXT`、各 README、动作标准 §5/§6/§7（§5.2 加 GUI-bridge 列）、Phase-25 方案 §8、roadmap、CHANGELOG。
  6. 守卫/测试：`crates/aimio-cli/tests/domains.rs` 5 条；`aimio-actions` 文档矩阵守卫 + bridge 白名单守卫；`aimio-platform` bridge 分类/发送测试；`aimio-app` `single_instance` bridge 分派/路由测试；`aimio-config/tests/load_read_only.rs`；`tests/cli.rs` 命令清单/计数 18。
- **安装版（2026-12-27 Q-206 验收后重建）**：`cargo build --release -p aimio --locked --offline`（4m07s，`target\release\aimio.exe` 22,321,152 B，23:32:58）→ `ISCC.exe installer\aimio.iss`（4.281s）→ `dist\aimio-0.1.0-setup.exe`（8,435,525 B，23:33:08）；版本 0.1.0 未升；构建前无运行中的 aimio.exe。
- **桌面 dev 启动 bat**（本机桌面，不入库）：已改指向 `target\debug\aimio.exe`。
- **治理校验清理（提交 `e2baa2a`）**：用户级 `govern.py verify` 修 bug；`verify` 全部通过。

## 自验（2026-12-27，Q-206）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0。
- `cargo test -p aimio-cli` 20 passed；`-p aimio-actions` 6 passed；`-p aimio-platform` 5 passed；`aimio-config --test load_read_only` 1 passed。
- 全量 `cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1`：**114 targets / 1295 passed / 0 failed / 1 ignored**（`tmp/q206-test.log`）。
- `scripts/check-size --quiet` 通过（2 项既有提醒：briefs 82>30、tmp >20）；`scripts/check-secrets --quiet` 通过；`govern.py verify` 全部通过。
- **未做**：真实 GUI 中手测 `aimio.exe --bridge` 交互（只覆盖 IPC 分类/发送、app 路由与分派映射单测）；安装版未实机重装验证。

## 风险 / 待留意

- `Config::load` 对旧版本配置会迁移并写回原文件（app 启动用）；`settings` 必须走 `Config::load_read_only`（测试已锁旧版本不被改写）。
- `settings show` 脱敏靠序列化后替换 `providers[].api_key`；新增敏感字段时需同步 `redact`。
- GUI-bridge 为单向转发（无 ACK/返回码）；白名单仅窗口瞬态六动作，写盘/系统对话框/文档会话动作不桥接；bridge 在快捷键录制或 lightbox 打开期间延迟到之后帧消费。
- `translate` 不联网、不调用 provider（联网翻译/探测未纳入 Q-206）；`export` 的译文派生纯文件需配 `--format text`（默认 JSON envelope）。
- `workspace rows` 规格字段全可选但有默认；坏规格报 `INVALID_INPUT`。
- 用户级 `govern.py` 有本地修改（verify 链接检查修正），重装/同步技能时需保留。
- 保留前轮遗留：应用内更新包含 prerelease；CI test 串行约 10~16 分钟；工作区路径别名仅在 `gallery::open` 兜底；旧 `%APPDATA%\Aimio-MD` 不迁移。
