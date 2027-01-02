# 工作上下文交接卡

- 更新：2027-01-02（会话主题：分支合并清理、CI 修复与 v0.1.6 发布）

## 当前状态（对照 roadmap 看板）

- 治理：T2 标准、模板版本 v2.1。版本 **0.1.6（已发布）**，仓库 `qingbird1983/Aimio`（public，base `main`）。
- 分支：`main` 与 `origin/main` 同步（最新提交 `f53d7f5`；发布记录文档 `c7a53ea`、CI 触发优化 `f53d7f5`）；`phase-30-markdown-dialects` 已合并入 `main`，本地已合并分支 `phase-29-unified-source-truth`、`q-244-gallery-thumb-pipeline`、`phase-30-markdown-dialects` 及临时发布/修复分支均已删除；当前无本地 feature 分支。
- CI：**触发机制已改（2027-01-02，所有者要求）**——`ci.yml` 不再随 push main / PR 自动跑，仅 `workflow_call`（由 `release.yml` 的 `check` job 在发布 tag 时调用，门禁通过才构建发布）与 `workflow_dispatch`（手动）。历史 main CI 绿（run `53263692131`，提交 `23798c1`；文档提交 `c7a53ea` 的 run `53267497209` 也已完成 success）；Release workflow 绿（run `53265001804`）。
- 发布：[GitHub Release Aimio v0.1.6](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.6)（正式版，资产 `aimio-0.1.6-setup.exe` 8,884,430 B，digest `sha256:1c67e77717912052df66596a8ec24b680baffecc7172b0990ec08dd3ba86969e`）。
- 安装版（最终提交 `23798c1` 本地重建）：`target\release\aimio.exe` 24,463,872 B（2027-01-02 15:29:43，版本 0.1.6，sha256 `d32b8e2637f43f401c23155b180dbd607367881674a7c67a74e43f41ab642fbb`）；`dist\aimio-0.1.6-setup.exe` 8,886,175 B（15:29:49，sha256 `89bc15905f6cde258d1083bad6d133fa259c32776d2cd95e6208d21001a2b456`）。

## 本轮完成了什么（2027-01-02）

1. **分支合并与清理**：`phase-30-markdown-dialects` fast-forward 合并入 `main`（含 Phase-30 M1~M6 与启动链路修复）；删除 3 个已合并本地分支及临时 `release-v0.1.6` / 修复分支。远端只有一个分支 `main`。
2. **v0.1.6 发布**：版本 0.1.5→0.1.6（`Cargo.toml` / `Cargo.lock`）；发布日志 `.github/release-notes/v0.1.6.md`；发布提交 `6ca70ef`；tag `v0.1.6` 推送触发 Release workflow，产物 `aimio-0.1.6-setup.exe` 8,884,430 B（digest `sha256:1c67e77717912052df66596a8ec24b680baffecc7172b0990ec08dd3ba86969e`），Release 正式版已创建。
3. **CI 抖动与真实缺陷修复（4 个提交）**：
   - `a76382b` `ci(tests)`：`ci.yml` test 步骤限制 `RUST_TEST_THREADS=2`；缩略图等待测试超时 20s→60s；`aimio-platform` 管道测试接收超时 2s→5s；移除 roadmap §3.1 既有 CI flaky 条目。
   - `21ab0a7` `docs`：清除 CHANGELOG/CONTEXT 中本机绝对路径（check-secrets 命中）。
   - `3f57377` `fix(platform)`：命名管道监听 `ConnectNamedPipe` 返回非 pending 错误（如 `ERROR_NO_DATA`，客户端抢先连上又立即关闭）时不再等事件直到 10s 连接超时，改按未连接关闭重开；这是管道测试偶发超时的真实根因（空探测连接后转发停顿约 10 秒）。
   - `23798c1` `fix(platform)`：清掉未使用的 `ERROR_NO_DATA` 常量（clippy `-D warnings` 硬门禁）。
4. **CI 失败排查记录**：`6ca70ef`/21ab0a7/3f57377 上多次失败分别来自 gallery 缩略图等待超时（runner 并发/时序）、`aimio-platform` 管道测试、`layout.rs` fresh_start 时序、check-secrets 本机路径、clippy 死常量；修复后最终 `23798c1` CI 绿灯。
5. **测试基线**：本地 `cargo test --workspace` 1614 passed / 0 failed；fmt、clippy `-D warnings`、check-size、check-secrets 通过；Release workflow 成功。
6. **CI 触发优化（所有者反馈：改文档不必跑 CI，以后只在发布前跑）**：`ci.yml` 改 `workflow_call` + `workflow_dispatch`（去 push/PR 触发、加 `contents: read`）；`release.yml` 加 `check` job 复用 `ci.yml`，`release` `needs: check`；同步 AGENTS.md 发布段、standards/00 §3、CHANGELOG。推送 `f53d7f5` 后已验证不再产生新的 main CI run（最新仍为 `c7a53ea` 的 `53267497209`）。

## 下一步（按优先级）

1. 后续阶段/任务按所有者指示立项（先设计/看板再动代码）。
2. 既有 backlog：WikiLink 文件表后台扫描（无已扫描工作区/大根目录首次仍有同步扫描一次；`wiki_click_target` 点击仍实时扫描）、转义 `\#tag` 源字节修复、`![[文档]]` 文档嵌入、定义列表 B3、Emoji 短码 B8。

## 未决问题

- 无。

## 关键提醒

- CI 只在发布 tag 前跑（`release.yml` 的 `check` job 调用 `ci.yml`）或手动 `workflow_dispatch`；不要重新加回 push/PR 触发（除非所有者要求）。
- CI test 步骤限制 `RUST_TEST_THREADS=2`（`ci.yml`）用于降低 4 核 runner 时序敏感测试抖动；若后续测试变慢可按需评估。
- 命名管道监听对 `ConnectNamedPipe` 只对 `ERROR_PIPE_CONNECTED`（已完成）与 `ERROR_IO_PENDING`（等事件）分支处理，其它错误直接关闭重开。
- 文档/日志中禁止写个人绝对路径（check-secrets 硬门禁）：用“用户本机某目录”等脱敏表述。
- 本地 `dist\aimio-0.1.6-setup.exe` 与 GitHub Release 资产不是同一构建（本地 8,886,175 B vs CI 8,884,430 B），两者版本均为 0.1.6。
