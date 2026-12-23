# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-23 · 会话主题：**迁移期门面 crate 退役删除（`crates/aimio-md`/`crates/aimio-richtext`）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本地提交见 `git log`。
- **Phase-18 已完成并所有者验收通过（2026-12-23）**：安装包已重建 `dist/aimio-md-0.1.0-setup.exe`（未升版本号）；
  详见 CHANGELOG 与 `docs/design/specs/phase-18/report.md`。
- **本轮完成：迁移期门面 crate 退役删除**（实现已在 `aimio-markdown::{parse,document}`）：
  - 删除 `crates/aimio-md`、`crates/aimio-richtext` 目录与根 `Cargo.toml` workspace 依赖声明；`Cargo.lock` 同步移除两包。
  - 原门面集成测试（11 个）迁入 `crates/aimio-markdown/tests/`，import 改 `aimio_markdown::{parse,document}::*`；
    `aimio-app`/`aimio-translate`/`xtask` 源码、测试与 Cargo 依赖全部切到 `aimio-markdown`。
  - 守卫：`aimio-markdown/tests/dependency_guard.rs` 新增 `migrated_facade_crates_stay_deleted`（两目录不得重建），
    逻辑 crate 守卫列表移除旧门面 crate 名；`aimio-editor`/`aimio-workspace`/`aimio-cli` 守卫同步。
  - 文档同步：`AGENTS.md` 仓库地图/红线、`docs/architecture/{overview,02-app-modules}.md`、
    `docs/design/standards/{01-repo-structure,02-coding}.md`、`crates/aimio-markdown/README.md`、
    `crates/aimio-translate/README.md`、`xtask/README.md`、roadmap（backlog 项移除 → 已完成表一行）、CHANGELOG。
  - 根 `aimio-md/`（Windows 可执行薄壳，bin `aimio-md.exe`）不在删除范围，保持不变。

## 证据 / 门禁

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过。
- `cargo test --workspace --locked` 全通过（含迁入 `aimio-markdown/tests/` 的 11 个原门面集成测试与 `migrated_facade_crates_stay_deleted`）。
- `bash scripts/check-size`、`bash scripts/check-secrets` 通过（仅既有 `briefs/`、`tmp/` 提醒）；`Cargo.lock` 已移除 `aimio-md`/`aimio-richtext` 两包。

## 下一步

- 本轮改动已本地提交（未推送）；等所有者验收，验收后按约定重建安装版（默认不升版本号）。
- 后续按 roadmap §3 backlog 排期；Phase-19 顺延（需所有者明确安排）。

## 风险 / 待留意

- 本机无 cpui 外的字体系统：核心几何测试用固定 `TextEngine` 桩。
- 根 `aimio-md/` 目录名与已删除的 `crates/aimio-md` 不同，勿混淆。
