# 会话交接接口

- 更新：2026-12-28 · 会话主题：**更新检测代理 403 修复与启动更新提示（已验收；暂不推送；安装版已重建）** · 分支 `main`
- 下一轮首项：所有者指示推送或发布新版本（如 0.1.2）时再推送本地提交 `551c315` + 验收文档提交（**用户明确暂不推送**）；其余待定，候选项 = roadmap §3.1 代码卫生行登记的剩余 17 个 200~299 函数（后续 Q 分批清理，开工先重扫勘误）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.1**（本轮修复未升版本号）；仓库 `qingbird1983/Aimio`（public）；**`v0.1.1` 正式版已发布**（[Release](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.1)，资产 `aimio-0.1.1-setup.exe` 8,424,027 B，`sha256:ad0dd383…ba580d2e`，tag `v0.1.1`→`7a67e3d`）；`v0.1.0` 测试版历史已发布。
- 本轮修复已验收（2026-12-28，提交 `551c315`，**仅本地未推送**；安装版已重建 `dist\aimio-0.1.1-setup.exe` 8,440,380 B，0.1.1 未升；GitHub Release v0.1.1 资产仍为旧构建）：① 开代理检测更新 403 根因 = 共享代理出口的 `api.github.com` 匿名限流（实测代理出口 140.235.141.193 返回 403 rate limit exceeded，直连 200；`github.com` 资产下载走代理正常）；`aimio-update` 新增 `fetch_latest_resilient`（4s/8s 短超时直连优先 → 失败且配置代理时回退代理），`settings_update::start_check` 改用，下载仍走 `effective_proxy`。② 启动自动检查原有（release + `updates.auto_check` + 非 mock + 有配置文件，延迟 2.5s，失败/无更新静默），此前发现新版本也不提示且 403 静默失败 → 现发现新版本弹 toast，无更新/失败仍静默；`settings-update-auto-check-desc` 文案同步 zh/en。详情见 CHANGELOG、ADR-0024 修订、[P-074](pitfalls/P-074-github-api-anonymous-ip-rate-limit-behind-proxy.md)。
- 本轮：按所有者要求升级版本 0.1.0→0.1.1（`Cargo.toml`/`Cargo.lock`/exe 版本资源 0.1.1；README/CHANGELOG/roadmap 同步）并推送发布；remote 已改为 HTTPS `https://github.com/qingbird1983/Aimio.git`（SSH 22 被代理拦截）。
- Phase-26 收口：Q-223（`25b1726`，测试并行恢复；CI 并行已在 main CI `52210815813` 验证）、Q-224（`4aa1e0d`，长函数清理）均验收封存；v0.1.1 包含自 v0.1.0 以来的 Q-205-A/B、Q-206、Q-222、同文档重开修复、Q-223、Q-224。
- 前情（均已验收封存）：同文档重开预览白屏修复（`127d34f`）、Q-222 修复审计 39、Q-219/Q-220/Q-221、Q-205-A/B、Q-206；细节见 CHANGELOG 与 roadmap。

## 自验（2026-12-28，本轮更新检测修复 + v0.1.1 发布，证据分级）

- **passed（本轮修复）**：`aimio-update` 37 passed（含 `resilient_fetch_prefers_direct_then_falls_back_to_proxy`）；`aimio-app --lib settings_update` 5 passed（`newer_release_is_offered` 断言启动新版本 toast）；默认并行全量 **1313 passed / 0 failed / 1 ignored**（`tmp/update-fix-test.log`）；fmt / clippy `-D warnings` / check-size / check-secrets（389 文件）/ govern verify 全过；curl 实测代理 403 / 直连 200 / 代理下载 302。
- **passed（v0.1.1 发布）**：本地 `cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；默认并行全量测试 `cargo test --workspace --locked --offline --no-fail-fast`；`scripts/check-size`；`scripts/check-secrets`（387 文件）；`govern.py verify`；`cargo build --release -p aimio --locked --offline`（exe ProductVersion/FileVersion = 0.1.1）。
- **passed**：GitHub main CI `52210815813` 全绿（含默认并行 test，Q-223 首次 CI 验证）；Release `52212161375` 成功，GitHub Release v0.1.1 正式版已发布（资产/digest 见上）。
- 首轮 CI `52209458332` 失败：`aimio-workspace` `root_matching_uses_the_same_length_key_online_and_offline` 在 windows-latest 上因 TEMP 8.3 短名与 canonicalize 长名不同而期望失配；`7a67e3d` 改为 canonical 期望后复跑全绿（经验 P-073）。
- **not run**：本地 Inno Setup 安装包构建（安装包由 release 工作流构建发布）。

## 风险 / 待留意

- Q-224 教训见 [P-072](pitfalls/P-072-splitting-long-functions-also-file-size-and-guard-paths.md)：拆函数同时要算文件体量（大函数直接外移子模块，否则同文件加 helper 会破 600 闸）、守卫路径同步、扫描器 raw string 误报。
- 新结构守卫路径：`richtext` 渲染断言读 `richtext/render.rs`、菜单断言合并读 `context_menu.rs`+`context_menu/menu.rs`、输入断言合并读 `input.rs`+`input/keys.rs`、`cpui::App` 断言读 `app_runner.rs`；后续移动这些文件必须同步守卫。
- 新增路径测试注意 Windows 8.3 短名：比较 canonical 结果须两边 canonicalize/`plain` 后再断言（[P-073](pitfalls/P-073-windows-ci-83-short-temp-path-vs-canonical.md)）。
- Q-223 测试约束：异步 UI 新能力挂 `App::background_pending()`（或显式 pending 判据），测试用 `wait_idle`/`wait_until` 条件等待，禁止固定 sleep/短 deadline；系统剪贴板读取统一走 `ui::clipboard_text`（勿直接 `ui.clipboard_text()`）；详见 [P-010](pitfalls/P-010-并行测试共享进程级静态状态互相污染.md)、[P-049](pitfalls/P-049-cpui-clipboard-read-once-per-menu-open.md)。
- 保留前轮条目：cpui `Ui::quit()` 硬退须自查 dirty；CLI 契约两点（`batch` data=null；`edit --format text` 末尾换行）；`UpdateSettings::skip_version` 已删；`aimio_config::write_atomic` 写盘；CLI `settings show` 脱敏；bridge 转发失败 exit 2；Q-211 唯一活文档 `RichDoc` 必须保留（[P-070](pitfalls/P-070-document-page-release-keeps-live-doc.md)）；用户级 `govern.py` 有本地修改；check-size 常驻提醒 briefs(82>30)、tmp(>20)、活文档 151>150 软上限。
