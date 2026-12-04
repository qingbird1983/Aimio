# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-017 收尾（图标同一 x + 左栏收放不再逐帧重排）→ 所有者验证通过 → 正文宽度三档排进计划**；看板 Q-001 ~ Q-012、Q-015 ~ Q-017 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016、Q-017 ✅**（Q-017 所有者 2026-12-05 验证通过：毛玻璃质感、两页左栏一致、图标同 x、长文档收放不卡）。
- **Q-018 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见视觉重做 §4）。
- **Q-019 未开始**：正文宽度三档（标准 820 / 较宽 1020 / 全宽），设计见视觉重做 §6——所有者已点名「参照参考项目的三档」。
- **Q-020 未开始**：左栏**展开**时右栏先让位、面板还在半路，中间露出一条空档（所有者 2026-12-05 实测；根因与解法见 P-018 坑 4），与 Q-019 同轮收。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

本轮是**收尾 + 排期**，不动代码（`Q-017` 已在 `5ad2748` 交付）：

- **① 复核 Q-017 两处细节落地**：收起态图标同一 x（`title_bar.rs` 按 `RAIL_HEADER_PAD` 分支）、
  左栏收放走 `rail_spacer` + `rail_panel` 浮层（不再逐帧动画布局宽度）。所有者已确认验证通过。
- **② 排 Q-019 正文宽度三档**（本轮唯一设计产出，见视觉重做 §6）：口径照 quiet-md
  `PageWidth`——标准 820 / 较宽 1020 / 全宽；**全局配置 `body_width`**、入口只在设置页 › 通用；
  只有单栏视图（预览 / 仅译文 / 仅原文）套 `max_w + mx_auto`，分栏与对照不套。
  顺带收益：窗口宽到「阈值 + 侧栏」以上时正文宽度恒定，收放左栏与拖窗口都**零重排**。
- **③ 文档**：视觉重做 §6 新增；roadmap 看板加 Q-019 并补 Q-018 缺的状态格、
  backlog 加「按文档记忆宽度」、决策日志三条；CHANGELOG 不动（无用户可见变更）。
- **④ 记账 Q-020**（所有者实测反馈）：左栏**展开**时右栏已让位、面板还在半路，中间露出一条空档
  （收起时看不出）。根因是「占位一次 + 浮层动画」两个时钟不一致，解法挂在 Q-019 的正文上限上，
  已写进 P-018 坑 4 与视觉重做 §6，与 Q-019 同轮收。

## 验收证据（分级，不混用）

- **passed（本轮实跑）**：`cargo fmt --check`、clippy `-D warnings`（全工作区）、`cargo test --workspace`
  （含 doctest）、`bash scripts/check-size`（0 提醒）、`bash scripts/check-secrets`（2960 文件）。
- **blocked（环境，与代码无关）**：本机 `RUSTC_WRAPPER=sccache` 报 `Compiler not supported`，
  跑测试需 `RUSTC_WRAPPER= cargo test`；clippy 走缓存不受影响。
- **passed（前轮遗留，本次未复测）**：收放动画 6–8ms/帧、两页图标列 29–42、release 拖窗口 52ms/帧。
- **Q-019 无代码证据**：尚未开工，只有设计口径与自验清单。

## 架构要点（改动涉及的文件）

- `crates/loommd-app/src/sidebar.rs`：`rail_spacer` / `rail_panel` / `rail_colors` / 行渲染 / `icon_button`（适配层）。
- `crates/loommd-app/src/app.rs`：文档页骨架 = `relative` 容器 + `h_flex(spacer + 正文)` + 浮层侧栏。
- `crates/loommd-app/src/settings_view.rs`：同一骨架（spacer + 主区 + 浮层导航）。
- `crates/loommd-app/src/glass.rs`：窗口背景 + `Root` 表面底色（P-017）。
- `crates/loommd-app/src/segmented.rs`：整仓唯一分段控件。
- `crates/loommd-app/src/title_bar.rs`：`icon_button` 唯一实现、收起态缩进取 `RAIL_HEADER_PAD`。
- `Cargo.toml`：dev / dev.package."*" 的 opt-level（性能口径，见 P-018）。
- **Q-019 将要动**：`loommd-config`（`BodyWidth` + `body_width`）、`settings_pages.rs`（通用栏一行）、
  `settings_view.rs`（镜像 + `ChoiceKey::BodyWidth`）、`panes.rs`（单栏正文容器限宽居中）、`loommd-i18n`。

## 下一步（按优先级，注明阻塞项）

1. **Q-019 + Q-020 同轮收**（无阻塞）：先做正文宽度三档（视觉重做 §6），再做左栏展开同步——
   后者依赖前者的正文上限：spacer 不再改正文宽度后，spacer 就能跟左栏用同一个弹簧（P-018 坑 4）。
   第一步先量 `TextView` 在限宽容器里是否居中。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在视觉重做 §4；缩略图按 0.28 线性重排。
3. **可选**：按文档记忆宽度（backlog）、sccache 环境修复（换 Rust 工具链后重装 sccache）。
