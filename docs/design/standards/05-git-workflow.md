# 规范 05：Git 工作流

- 状态：定稿
- 日期：2026-12-08
- 关联：[standards/03](03-security.md) · [standards/04](04-size-control.md) · [ADR-0011](../adr/ADR-0011-release-gated-remote-ci.md)
- 何时读：建分支、写提交信息、触发远端 CI、打里程碑 tag、更新 CHANGELOG 前

## 1. 分支与远端 CI 策略

- `main`：常绿分支，本地每次提交前须过对应门禁全连（Rust 变更跑 `fmt / check / clippy / test`，所有变更跑 `check-size / check-secrets`）。
- 建分支与推送属授权动作（见 `AGENTS.md` 授权边界）；复杂或并行特性走短生命周期 feature 分支合并入 `main`。
- **远端 CI 触发规则（[ADR-0011](../adr/ADR-0011-release-gated-remote-ci.md)，2026-12-08 修订）**：
  - **平时小推送不开启远端 CI**：直接向 `main` 推送日常提交不会触发 GitHub Actions（`.github/workflows/ci.yml` 已移除 `push: branches: [main]`），省去单次约 28 分钟的重复远端构建。
  - **仅发布版本前开启远端 CI**：准备对外发布版本时，推送 `main` 后显式运行 `gh workflow run ci.yml --ref main`（或在 Actions 页面手动 Run workflow），或走 `release/**` 分支 / PR 自动触发 CI；**必须等远端 CI 全绿后**才允许打 `vX.Y.Z` tag 与发布 Release。

## 2. 提交信息（Conventional Commits）

- 格式：`type(scope): subject`（英文）；body 可中文，说明"为什么"。
- type：`feat` / `fix` / `docs` / `refactor` / `test` / `chore` / `build`。
- scope：受影响模块/目录名（如 `save`、`outline`、`docs`、`governance`）。
- 示例：`feat(outline): pixel-level smooth outline scrolling`、`chore(governance): upgrade to tier2 (standard)`。

## 3. 合并与里程碑

- 合并方式：merge 或 squash 皆可，但 merge commit 信息须保留分支语义。
- 阶段里程碑：开工打 `phase-N.start`、验收通过打 `phase-N.end`（annotated tag，附一句话验收结论）。
- 版本号：代码发布用 semver（`vX.Y.Z` tag）；文档里程碑沿用 CHANGELOG 的版本序列（§4）。

## 4. CHANGELOG 义务（里程碑聚合制）

- CHANGELOG 是**唯一流水账**，面向非技术读者（说"能做什么/修了什么"，不说重构细节）。
- **版本号只在里程碑递增**：阶段收尾（Phase 或一批 Q 任务闭环）或对外发布时新增一个版本段；
  日常轮次靠 git 提交历史追溯，**不逐轮新增版本条目**。
- 重大事件（事故、密钥泄露、验收失败、延期）不受里程碑限制，**当日登记**（坏消息优先）。
- 进度类变更（阶段状态、验收结果）同日更新 roadmap 看板。

## 5. 回滚

- main 上发现问题优先"向前修复"；确需回滚时 revert（禁止 force-push 已公开历史）。
- 用户数据、本地配置不进 git，与代码回滚无关（[standards/03](03-security.md)）。
