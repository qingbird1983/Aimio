# 工作上下文交接卡

- 更新：2026-12-31 · 会话主题：**Q-247~Q-250 验收通过 + 路线图总览整理压缩 + v0.1.4 发版** · 当前分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.4（发版中）**；仓库 `qingbird1983/Aimio`（public）。
- 2026-12-31 所有者验收通过 Q-247~Q-250（审计 45 全部 44 条发现）；`00-roadmap.md` 已整理压缩（256 行，归档细节链接 / 决策日志精简 / backlog 清掉已闭环项）。
- 发版 v0.1.4（版本 0.1.3→0.1.4；`Cargo.toml` / `Cargo.lock` workspace 包；发布日志 `.github/release-notes/v0.1.4.md`）。
- 待执行：本地构建安装版、提交、推送 main（本机代理 7897）、CI 绿后 tag `v0.1.4` 触发 Release、回填发布事实（CHANGELOG / roadmap §1.2 / CONTEXT）。

## 本轮实现事实（Q-247~Q-250，已验收）

- 详见 `CHANGELOG.md` Q-247 ~ Q-250 条目与提交 `0e914b5`；依赖 `zune-jpeg 0.5.17`（仅升级，无新增包）；拆分 `decode/scaled.rs` 与 `free/markup/extra_tests.rs` 守 600 行；新 pitfall P-077。
- 自验基线：1510 passed / 0 failed / 1 ignored；fmt / clippy / check-size / check-secrets 通过。

## 下一轮（按优先级）

1. 完成 v0.1.4 发版并更新 roadmap 1.2 / CHANGELOG 发布条目 / CONTEXT。
2. Q-246 图片批注待所有者决定是否立项；Q-241 遗留 `![[...]]`/`<details>/<summary>`、笔记方言 B2~B8、D2 定义维护入口待裁决；`links.rs::toggle_task_at` 外部修改清空活文档。

## 未决问题

- Q-246 批注模型/压平与导出范围待所有者确认立项。
- Q-241 遗留待所有者裁决：`![[...]]`、`<details>/<summary>`；笔记方言 B2~B8；D2 定义维护入口。

## 自验（本轮）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace --no-fail-fast` **1510 passed / 0 failed / 1 ignored**。
- **passed**：`scripts/check-size`（仅既有活文档软上限 WARN）；`scripts/check-secrets`（1310 文件 × 8+3 模式）。
- **passed（实机验收）**：所有者 2026-12-31 验收通过 Q-247~Q-250。
- **not run**：v0.1.4 本地安装版重建 / push / tag / Release（发版时执行）。
