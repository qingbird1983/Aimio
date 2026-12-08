# ADR-0011：远端 CI 改为发版前触发（平时小推送不跑远端 CI）

- 状态：生效
- 日期：2026-12-08
- 关联：[standards/05](../standards/05-git-workflow.md) · [standards/02](../standards/02-coding.md) · `.github/workflows/ci.yml`
- 取代：`.github/workflows/ci.yml` 早期「每次 push `main` 自动跑 CI」策略
- 何时读：向远端推送提交、准备发布新版本或修改 GitHub Actions 触发条件前

## 背景

Aimio 是 Rust + GPUI Windows 桌面项目，单次远端 CI（`windows-latest` 全量编译与测试）耗时约 28 分钟（`v0.1.0` 实测 28m19s）。日常开发与文档维护经常产生小步推送，若每次 `push main` 都触发远端 CI，既消耗 Actions 配额与等待时间，也无实际收益。所有者于 2026-12-08 明确立规：**只有需要发布版本前，远端推送才开启 CI 跑测试；平时小推送不触发远端 CI**。

## 决策

1. **机械默认关闭日常 `push main` 触发**：`.github/workflows/ci.yml` 移除 `push: branches: [main]`，仅保留以下三类触发入口：
   - `workflow_dispatch`：发版前推送 `main` 后，通过 `gh workflow run ci.yml --ref main`（或 GitHub Actions 页面）显式运行远端全量 CI；
   - `push: branches: ['release/**']`：走发布分支时自动触发远端 CI；
   - `pull_request: branches: [main]`：外部或分支 PR 合并前自动触发远端 CI。
2. **发版前强制全绿硬门槛不变**：打 `vX.Y.Z` annotated tag 与创建 GitHub Release 前，对应提交必须已在远端 CI 全绿通过；不在 `v*` tag 上重复触发 CI，避免同一已绿提交再白跑一遍 28 分钟。
3. **日常质量防线留在本地**：平时每次本地提交仍严格遵守本地门禁全连（Rust 变更跑 `fmt / check / clippy / test`，所有变更跑 `check-size / check-secrets`）。

## 理由

- 否决了在 commit message 里手工写 `[skip ci]` 的方案：靠人工记忆容易漏写，违背 `standards/02 §1`「能机械化的纪律优先机械化」，且会把跳过语义污染到提交历史。
- 否决了在 job 上挂 `if: contains(commit, '[run-ci]')` 的方案：每次小推送仍会在 Actions 页面留下大量 `skipped` 灰点记录。
- 移除 `push: branches: [main]` 后，平时推 `main` 零触发、零配额消耗、Actions 列表干净；发版前有确定、显式的触发命令，不漏检。

## 后果

- 积极：平时文档与小步代码推送秒级完成，大幅节省 GitHub Actions 时长与排队等待。
- 代价与纪律：日常推送不再有远端自动兜底，本地自测与发版前显式跑 `gh workflow run ci.yml --ref main` 成为必须遵守的硬步骤（已写入 `standards/05` 与 `.agents/CONTEXT.md`）。
