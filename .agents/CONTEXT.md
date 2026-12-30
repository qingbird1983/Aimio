# 工作上下文交接卡

- 更新：2026-12-31 · 会话主题：**Q-247~Q-250 验收通过 + 路线图整理压缩 + v0.1.4 已发布** · 当前分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.4（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- 2026-12-31 所有者验收通过 Q-247~Q-250（审计 45 全部 44 条发现）；`docs/design/roadmap/00-roadmap.md` 已整理压缩（约 260 行；看板一行式、backlog 清理、决策日志精简）。
- **v0.1.4 已发布**：[GitHub Release Aimio v0.1.4](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.4)（正式版），资产 `aimio-0.1.4-setup.exe` 8,792,349 B，digest `sha256:c70f0126f38a7db1a12720e9be5505fa88ac57c7727530a4c5a5e5f33aceee4a`；发布日志 `.github/release-notes/v0.1.4.md`；本地安装版同体积同哈希。
- GitHub Actions 状态：CI（`52811398140`）与 Release（`52811406379`）均停在 `queued`（GitHub-hosted runner 未分配；对照旧成功运行 rerun 也 queued）。Release 经 `gh release create` 手动发布；`release.yml` 已幂等化，Actions 恢复后可重跑。已修 CI pin：`Swatinem/rust-cache` 改为 v2.9.3 解引用 commit SHA `d1527c8f…`。教训见 P-078。
- 提交：`07f843d`（v0.1.4 版本/发布日志/roadmap 压缩）、`3e36223`（rust-cache pin）、`8e1a9e9`（release 幂等）、随后文档回填提交。

## 本轮实现事实（Q-247~Q-250，已验收）

- 详见 `CHANGELOG.md` Q-247 ~ Q-250 条目与提交 `0e914b5`；依赖 `zune-jpeg 0.5.17`（仅升级，无新增包）；拆分 `decode/scaled.rs` 与 `free/markup/extra_tests.rs` 守 600 行；新 pitfall P-077 / P-078。
- 自验基线：1510 passed / 0 failed / 1 ignored；fmt / clippy / check-size / check-secrets 通过。

## 下一轮（按优先级）

1. Actions runner 恢复后如重跑受影响的 workflow：CI 最新运行（文档回填提交）与 Release v0.1.4（幂等，应覆盖资产并同步说明）；无需重复发布。
2. Q-246 图片批注待所有者决定是否立项；Q-241 遗留 `![[...]]`/`<details>/<summary>`、笔记方言 B2~B8、D2 定义维护入口待裁决；`links.rs::toggle_task_at` 外部修改清空活文档。
3. 其余待办见 roadmap §3 Backlog。

## 未决问题

- Q-246 批注模型/压平与导出范围待所有者确认立项。
- Q-241 遗留待所有者裁决：`![[...]]`、`<details>/<summary>`；笔记方言 B2~B8；D2 定义维护入口。

## 自验（本轮）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace --no-fail-fast` **1510 passed / 0 failed / 1 ignored**。
- **passed**：`scripts/check-size`（仅既有活文档软上限 WARN）；`scripts/check-secrets`（1311 文件 × 8+3 模式）。
- **passed（实机验收）**：所有者 2026-12-31 验收通过 Q-247~Q-250。
- **passed（本地安装版）**：release 构建 → ISCC → `dist\aimio-0.1.4-setup.exe` 8,792,349 B（FileVersion/ProductVersion 0.1.4）。
- **blocked（远端 CI / Release workflow）**：均 queued，GitHub-hosted runner 未分配；已手动发布 GitHub Release v0.1.4 并核对资产 digest。
