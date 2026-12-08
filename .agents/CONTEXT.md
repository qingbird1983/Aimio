# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-09（会话主题：**发布 `v0.1.2`：启动自动更新弹窗修复 + 全局网络代理（Q-064）**）

## 当前状态（对照 roadmap 看板）

- **治理级别：T2（标准）· 模板版本：v2.1**。
- **最新发布：`v0.1.2` 已发布**（2026-12-09，annotated tag `v0.1.2`，安装包 `aimio-0.1.2-setup.exe`，
  SHA256 `7A26F1119D5B37D5FBD5AB715DC69AE3746F72B8F40360252AB5BFD30198387F`，GitHub Release 已创建）。
  本次小版本发布经所有者明确指示跳过远端 CI（同 `v0.1.1`，以本地全量门禁把关）。
- **历史里程碑**：`v0.1.0`（2026-12-08）与 `v0.1.1`（2026-12-09，Q-059~Q-063）、`v0.1.2`（2026-12-09，Q-064）
  均已折叠进 roadmap §1.2；`v0.2.0` 当前里程碑待下一批立项；现存 24 条 Backlog、13 条轻量决策、9 条活跃风险。
- **遗留手验**：Q-031（另存为落盘）、Q-039（免费源限流）、**Q-064 启动自动弹窗 + 走代理下载实测**
  （所有者已装好含 Q-064 的 0.1.1 并在通用页配了代理，启动应自动弹「发现 v0.1.2」并走代理高速下载）。
- git：本地提交在自测合格后主动执行（所有者 2026-12-04 授权）；建分支 / 推送 / 开 PR / 发布 / 改仓库设置仍须明确要求。

## 本轮完成了什么

- **发布 `v0.1.2`**（Q-064 内容已在上一轮交付并本地提交 `3dbb2d4`）：
  - 根 `Cargo.toml`（及 `Cargo.lock`）workspace 版本升至 `0.1.2`；
  - `CHANGELOG.md` 将 Q-064 条目归档为 `## [0.1.2] - 2026-12-09`；
  - `docs/design/roadmap/00-roadmap.md` 将 Q-064 折叠进 `§1.2 已发布里程碑摘要`，§1.1 置空待立项并更新 Q-064 手验清单
    （启动自动弹「发现 v0.1.2」、走代理下载、升级后再启动静默、关闭代理直连、手动端口、本地 Ollama 直连）；
  - 本地构建 `release` 并经 Inno Setup 6.7.3 打包产出 `dist/aimio-0.1.2-setup.exe`（自动读取版本 `0.1.2`）；
  - 提交、打 annotated tag `v0.1.2`、推送 `origin/main` 与 `v0.1.2`，并发布正式 GitHub Release
    （上传安装包、核验 `/releases/latest` 与 `sha256` digest、确认远端 CI 零触发）。

## 验收证据（分级，不混用）

- **passed（本轮机器验收）**：`cargo fmt --all --check`、`cargo check --workspace --all-targets`、
  `cargo clippy --workspace --all-targets -- -D warnings` 零警告；`cargo test --workspace --locked`
  263 项全绿；`bash scripts/check-size` 与 `bash scripts/check-secrets` 通过；
  `RUSTC_WRAPPER= cargo build --release -p aimio -j 2` + Inno 6.7.3 打包产出 `dist/aimio-0.1.2-setup.exe`（12M）；
  GitHub `/releases/latest` 实测返回 `tag_name = "v0.1.2"` 且 `assets[].digest` 匹配本地 SHA256；
  `gh run list` 确认本次推送与 tag 未触发远端 CI。
- **skipped（按所有者要求）**：远端 CI（`ci.yml`）本次小版本发布经所有者确认跳过。
- **not run（待所有者本机手验）**：本机已装 0.1.1（含 Q-064 + 代理已配）启动自动弹「发现 v0.1.2」→ 走代理
  下载校验 → UAC → 静默升级 → 自动重启且版本变 `0.1.2`；升级后再次启动静默；关闭代理直连与手动端口。

## 下一步

1. **Q-064 升级闭环真实手验**：由所有者直接启动本机已安装的 0.1.1 测试一键升至 `v0.1.2`（开代理）；
   若发现缺陷按 `standards/07` 先写复现测试再修。
2. **文档债**：`docs/design/ui/pages.md` 滞后（仅记到 Q-032）；`README.md` 滞后于当前版本（所有者确认后修订）。
3. **清理债务**：`briefs/`（89>30）与 `tmp/`（169>20）超软上限；首次 `standards/09` 例行复查在下一个 Phase 收尾执行。

## 坑与注意

- **`gpui_kit::open_window` 窗口根实体是 `Root`，不是 `App`**：异步回窗内操作严禁
  `window.window_handle().downcast::<App>()`（必返回 `None`）；必须保留 `AnyWindowHandle`，
  在 `handle.update(cx, |_, window, cx| ...)` 内再通过 `WeakEntity<App>::update` 访问 `App`。
- **`ureq 3.5` 默认 `Config::default()` 会自动吃进程环境变量代理**：用户关闭代理或目标为本机地址时，
  必须显式调用 `.proxy(None)` 确保真直连；`socks-proxy` feature 零新 crate 依赖。
- **Win32 `HKEY_CURRENT_USER` 常量在 64 位下需符号扩展**：应写 `0x8000_0001_u32 as i32 as isize`。
- **Inno 静默升级后自动重启**：必须靠 `[Run]` 的 `nowait runasoriginaluser skipifnotsilent` 按原用户权限重启。
- **ISPP 版本函数**：用 `GetVersionComponents(ExePath, A, B, C, D)` 拼三段 semver（返回值经变量转接判空）。
- **单源文件硬卡 600 行**：`app.rs`（596）、`more_menu.rs`（596）、`menu.rs`（596）、`gallery_card.rs`（599）均贴近红线，
  新功能必须拆伙伴模块。
- **release 构建**：用 `RUSTC_WRAPPER= cargo build --release -p aimio -j 2` 控制内存峰值。
