# 规范 05：Git 工作流

- 状态：定稿（项目暂未启用 git 时，本篇在 `git init` 后生效）
- 日期：2026-12-12

## 1. 分支模型

- `main`：常绿分支，任何时候 CI 应可通过。
- 一切变更（含文档）经 feature 分支合并入 main；禁止直接 push 到 main。
- 分支生命周期短平快：一个分支对应一个可独立描述的变更集；完成即合并，不长期滞留。
- 私有远端仓库（分钟数计费类）允许攒批 push：本地小步 commit、按里程碑批次推送；合并前必须已推送。

## 2. 提交信息（Conventional Commits）

- 格式：`type(scope): subject`（英文）；body 可中文，说明"为什么"。
- type：`feat` / `fix` / `docs` / `refactor` / `test` / `chore` / `build`。
- scope：受影响模块/目录名（如 `session`、`docs`、`ci`）。
- 示例：`feat(session): implement append-only entry writer`、`docs(adr): add ADR-0007 on data format`。

## 3. 合并与里程碑

- 合并方式：merge 或 squash 皆可，但 merge commit 信息须保留分支语义。
- 阶段里程碑：开工打 `phase-N.start`、验收通过打 `phase-N.end`（annotated tag，附一句话验收结论）。
- 版本号：代码发布用 semver（`vX.Y.Z` tag）；文档里程碑沿用 CHANGELOG 的版本序列（§4）。
- 安装版：功能、优化或修复经所有者验收合格后，**主动构建 Inno Setup 安装包**（不逐次询问；命令与产物见根
  `AGENTS.md` 授权边界 + `installer/aimio-md.iss`，版本取自 exe 版本资源）。无特别要求**默认不升级版本号**；
  升级版本号须所有者明确通知（改 workspace / 包版本后重新构建）。

## 4. CHANGELOG 义务（里程碑聚合制）

- CHANGELOG 是**唯一流水账**，面向非技术读者（说"能做什么/修了什么"，不说重构细节）。
- **版本号只在里程碑递增**：阶段收尾（Phase 或一批 Q 任务闭环）或对外发布时新增一个版本段；
  日常轮次靠 git 提交历史追溯，**不逐轮新增版本条目**。
- 重大事件（事故、密钥泄露、验收失败、延期）不受里程碑限制，**当日登记**（坏消息优先）。
- 进度类变更（阶段状态、验收结果）同日更新 roadmap 看板。

## 5. 回滚

- main 上发现问题优先"向前修复"；确需回滚时 revert（禁止 force-push 已公开历史）。
- 用户数据、本地配置不进 git，与代码回滚无关（standards/03）。
