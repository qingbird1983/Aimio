# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**发布 `v0.1.1`（含应用内自动更新 Q-062/Q-063 与 v0.1.0 审查全批修复 Q-059~Q-061）**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **最新发布：`v0.1.1` 已发布**（2026-12-09，annotated tag `v0.1.1`，安装包 `aimio-0.1.1-setup.exe`，
  SHA256 `7299646D8628B0D729748B70C46DF7784DE1E1DF3C6E367AF5D68C5F045ADA1D`，GitHub Release 已创建）。
  - 本次小版本发布经所有者明确指示跳过远端 CI（`.github/workflows/ci.yml` 仅手动/release 分支/PR 触发，
    推送 `main` 与 tag `v0.1.1` 未触发远端 CI），以本地全量门禁把关；正式版本仍遵守 `ADR-0011`。
- **历史里程碑**：`v0.1.0`（2026-12-08，`ac5d44b`）与 `v0.1.1`（2026-12-09，Q-059~Q-063）均已折叠进
  roadmap §1.2；`v0.2.0` 当前里程碑待下一批立项；现存 24 条 Backlog、13 条轻量决策、9 条活跃风险。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）、**Q-063 升级闭环真实手验**（本机已装含自动更新代码的
  0.1.0，可直接对接刚发布的 `v0.1.1` Release 验证检测→下载→校验→UAC→静默升级→自动重启全链路）。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须明确要求。

## 本轮完成了什么

- **静默升级重启修复**：排查发现旧版在启动安装器后会立即 `cx.quit()`，UAC 确认后 Inno Restart Manager 看不到
  运行中的旧进程，且原 `[Run]` 含 `skipifsilent` 会导致静默升级后不自动重启。已在 `installer/aimio.iss`
  的 `[Run]` 增补 `Filename: "{app}\{#MyAppExeName}"; Flags: nowait runasoriginaluser skipifnotsilent`，
  确保静默升级完成后按原登录用户普通权限自动拉起新版；并同步修正 `ADR-0012` 中两处细节描述（`GetVersionComponents`
  与静默重启条目）。
- **验证非提权启动 UAC**：实测 Inno Setup 6 外壳 manifest 为 `asInvoker`（内部再 `ShellExecuteEx` 提权），
  普通权限进程调用 `Command::new(setup.exe).spawn()` 不会报 WinError 740。
- **发布 `v0.1.1`**：
  - 根 `Cargo.toml`（及 `Cargo.lock`）workspace 版本升至 `0.1.1`；
  - `CHANGELOG.md` 将 `[Unreleased]` 归档为 `## [0.1.1] - 2026-12-09`；
  - `docs/design/roadmap/00-roadmap.md` 将 Q-059~Q-063 折叠进 `§1.2 已发布里程碑摘要`；
  - 本地构建 `release` 并经 Inno Setup 6.7.3 打包产出 `dist/aimio-0.1.1-setup.exe`（自动读取版本 `0.1.1`）；
  - 提交、打 annotated tag `v0.1.1`、推送 `origin/main` 与 `v0.1.1`，并发布正式 GitHub Release（上传安装包并核验
    `/releases/latest` 接口与 `sha256` digest）。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all --check`、`cargo check --workspace --all-targets`、
  `cargo clippy --workspace --all-targets -- -D warnings` 零警告；`cargo test --workspace --locked`
  255 项全绿；`bash scripts/check-size` 与 `bash scripts/check-secrets` 通过；
  `RUSTC_WRAPPER= cargo build --release -p aimio -j 2` + Inno 6.7.3 打包产出 `dist/aimio-0.1.1-setup.exe`（12M）；
  GitHub `/releases/latest` 实测返回 `tag_name = "v0.1.1"` 且 `assets[].digest` 匹配本地 SHA256。
- **skipped（按所有者要求）**：远端 CI（`ci.yml`）本次小版本发布经所有者确认跳过。
- **not run（待所有者本机手验）**：本机已装 0.1.0 启动检测 `v0.1.1` → 对话框 → 下载校验 → UAC → 静默升级 →
  自动重启且版本变 `0.1.1`；升级后再次启动静默 / 断网静默 / 跳过版本 / 关自动检查开关。

## 下一步

1. **Q-063 升级闭环真实手验**：由所有者直接启动本机已安装的 0.1.0 测试一键升至 `v0.1.1`；若发现缺陷按
   `standards/07` 先写复现测试再修。
2. **文档债**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 滞后于当前版本（所有者确认后修订）。
3. **清理债务**：`briefs/`（89>30）与 `tmp/`（169>20）超软上限；首次 `standards/09` 例行复查在下一个 Phase 收尾执行。

## 坑与注意

- **Inno 静默升级后自动重启**：应用调用 `run_installer` 后立即 `cx.quit()`，UAC 耗时期间旧进程已退完，
  Restart Manager 不会登记它；必须靠 `[Run]` 的 `nowait runasoriginaluser skipifnotsilent` 按原用户权限重启，
  避免管理员提权残留导致拖放失效（UIPI）。
- **ISPP 版本函数**：`GetVersionNumbersString` 返回四段（0.1.0.0）；`GetVersionNumbers` 仅 2 个 out；
  三段 semver 用 `GetVersionComponents(ExePath, A, B, C, D)`（返回值经变量转接再 `#if VerOK == ""` 判空）。
- **gpui 强/弱 Entity.update 返回值不同**：`WeakEntity::update` 返回 `Result`，强 `Entity::update` 返回 `()`。
- **异步回 UI 拿 window**：用 `window.window_handle().downcast::<App>()` 后 `handle.update(cx, |this, window, cx| …)`；
  `Progress::value` 是 0–100 百分比。
- **原子写必须唯一临时名**；防抖任务关窗必全刷（`save.rs::flush_before_close`）。
- **单源文件硬卡 600 行**：`more_menu.rs`（596）与 `app.rs`（~605）贴近红线，补功能优先拆伙伴模块。
- **heredoc 追加到 UTF-8 源文件不可靠**（改用 Edit/Write 或 Python 显式读写）；release 构建用
  `RUSTC_WRAPPER= cargo build --release -j 2` 控内存峰值。
