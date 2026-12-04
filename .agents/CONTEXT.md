# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-019 正文宽度三档 + Q-020 左栏展开同步**；看板 Q-001 ~ Q-012、Q-015 ~ Q-017、Q-019、Q-020 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016、Q-017、Q-019、Q-020 ✅**（Q-017 由所有者 2026-12-05 当面验证通过）。
- **Q-018 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见视觉重做 §4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 / Q-019 / Q-020 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **① Q-019 正文宽度三档**：`loommd-config::BodyWidth`（`standard` / `wide` / `full`，缺字段回默认）+
  `loommd-app::body_width`（像素真源 820 / 1020 / `None`）+ 设置页 › 通用 › 新增「正文宽度」一行（segmented）+
  `panes.rs::single_column` 给单栏视图套 `max_w + 居中`。分栏与逐段对照**不套**上限。
- **② Q-020 左栏展开不再断开**：`sidebar::RailMotion` 两条路径——
  `Synced`（单栏 + 上限 + 窗口够宽：占位与面板共用 `RAIL_SPRING`，两边逐帧同步）、
  `Yielding`（其余情形：占位一次到位，左栏底色与边框先铺满、行内容按弹簧宽度滑入）。
  设置页恒 `Synced`；选择逻辑在 `App::rail_motion`。
- **③ 文档**：CHANGELOG 一条（用户视角）、看板两行转 ✅、决策日志三条、P-018 补「落地结果」、CONTEXT 重写。

## 验收证据（分级，不混用）

- **passed（门禁）**：`cargo fmt --check`、clippy `-D warnings`（全工作区）、`cargo test --workspace`
  （`loommd-config` 18 项，含两条新增宽度用例）、check-size、check-secrets。
- **passed（像素量取，窗口 2816 宽、左栏 280）**：三档正文起始 x = **1159 / 1059 / 309**，
  与公式 `280 + (2816 − 280 − cap) / 2 + 20` 完全吻合（cap = 820 / 1020 / 铺满）。
- **passed（连拍，long.md 预览布局）**：`Synced` 展开时内容左边缘 20→24→35→…→233 平滑推进，
  其左侧像素恒为左栏底色（185~189, 193~199, 200~207），无第三种颜色（即无空档）。
- **passed（连拍，long.md 分栏布局）**：`Yielding` 展开 90ms 时 x=30…284 全是左栏底色，内容自 292 起。
- **未做**：`Ctrl+]` 合成键仍注入不进窗口（沿用鼠标点击验证）；动画掉帧率未单独测（`Yielding` 路径按设计不重排）。

## 架构要点（改动涉及的文件）

- `crates/loommd-config/src/lib.rs`：`BodyWidth` + `Config.body_width`（serde lowercase，缺字段回 `Standard`）。
- `crates/loommd-app/src/body_width.rs`：`STANDARD` / `WIDE` / `column_max()`——像素唯一真源。
- `crates/loommd-app/src/panes.rs`：`single_column()`（`Layout::Preview` 分支用它包右栏）。
- `crates/loommd-app/src/sidebar.rs`：`RailMotion` + `rail_spacer(id, open, motion)` + `rail_panel(…, motion, …)` + `App::rail_motion`。
- `crates/loommd-app/src/settings_view.rs`：`mirror.body_width`、`ChoiceKey::BodyWidth`、`set_body_width`、`seg_body_width_from`。
- `crates/loommd-app/src/settings_pages.rs`：通用页「正文宽度」行；`settings_widgets.rs` 的 `ChoiceKey` 分支补空臂。
- `crates/loommd-i18n/src/lib.rs`：`SettingsBodyWidth` / `SettingsBodyWidthDesc` / `BodyWidthStandard|Wide|Full`。

## 下一步（按优先级，注明阻塞项）

1. **所有者目测 Q-019 / Q-020**：三档手感（标准档在宽屏上的留白是否合适）、左栏展开是否还有断开感
   ——分栏布局走 `Yielding`，观感是「底色先到、行内容滑入」，与单栏的完全同步不同，需要所有者认可这个取舍。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在视觉重做 §4；缩略图按 0.28 线性重排。
3. **可选**：按文档记忆宽度（backlog）、sccache 修复（换工具链后需 `RUSTC_WRAPPER=` 绕过）。
