# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-017 五次返工：左栏收放去掉逐帧重排 + 调试构建开优化**；看板 Q-001 ~ Q-012、Q-015、Q-016 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016 ✅**；**Q-017 🔄 五次返工完成，待所有者复验动画手感**。
- **Q-018 ⏳ 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见 phase-2 §10.4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

根因一句话：**左栏宽度做逐帧动画，等于每帧把整篇文档重新排版一次**——预览 `TextView` 的
`ListState::measure_all()` 在宽度变化时重测全部块（`measure_all` 与「只渲染可视区」不冲突，两件事）。

- **① 左栏收放拆成两块**（`sidebar.rs`）：
  `rail_spacer(open)` 在布局里**一次性**让出 280px；`rail_panel(id, open, bg, border, inner)` 是
  `absolute` 贴边浮层（宽度弹簧 0 ↔ 280 + `overflow_hidden`），不参与 flex 布局。
  主页与设置页共用这两块。实测：连续改宽度时每帧 debug（依赖 O0）425ms、release 52ms；
  收放动画本身 **7ms/帧**，每次收放只留**一次**重排（长文档约 200ms 尖峰，优化后的 debug 与 release 同量级）。
- **② 调试构建开优化**（`Cargo.toml`）：`[profile.dev] opt-level = 1`、
  `[profile.dev.package."*"] opt-level = 3`。此前 debug 的排版比 release 慢 8 倍（425ms vs 52ms），
  所有者跑 debug 二进制，会把「没优化」看成「卡死」。
- **③ 收起态图标同一 x**：`RAIL_HEADER_PAD = 12` 成为唯一来源；文档页顶栏原来用
  `TOPBAR_PAD_LEFT = 28`，收起后比设置页偏右 16px（按公式：按钮 28..60、图标约 45..58；设置页 12..44、
  图标约 29..42）。改后实测两页图标列**都是 29–42**。
- **④ 文档**：phase-2 §10.3 左栏口径重写、roadmap 决策日志三条、CHANGELOG、P-018 新增。

## 验收证据（分级，不混用）

- **passed**：`cargo fmt --check`、clippy `-D warnings`（全工作区）、`cargo test --workspace`、check-size、check-secrets。
- **passed（采样）**：收放动画帧间隔 6–8ms（短文档全程无尖峰）；长文档（6.7k 行 / 200KB）在收放瞬间
  有一次 0.2–0.4s 重排，随后动画仍按 7ms 走。
- **passed（像素量取）**：文档页 / 设置页收起态图标列均为 29–42（同一 x）。
- **passed（截图）**：设置页收起左栏后内容居中不裁切、无跳页。
- **未做**：`Ctrl+,` / `Ctrl+]` 的合成键注入（`keybd_event` 对本窗口无效，工具局限）；改用鼠标点击验证。

## 架构要点（改动涉及的文件）

- `crates/loommd-app/src/sidebar.rs`：`rail_spacer` / `rail_panel` / `rail_colors` / 行渲染 / `icon_button`（适配层）。
- `crates/loommd-app/src/app.rs`：文档页骨架 = `relative` 容器 + `h_flex(spacer + 正文)` + 浮层侧栏。
- `crates/loommd-app/src/settings_view.rs`：同一骨架（spacer + 主区 + 浮层导航）。
- `crates/loommd-app/src/glass.rs`：窗口背景 + `Root` 表面底色（P-017）。
- `crates/loommd-app/src/segmented.rs`：整仓唯一分段控件。
- `crates/loommd-app/src/title_bar.rs`：`icon_button` 唯一实现、收起态缩进取 `RAIL_HEADER_PAD`。
- `Cargo.toml`：dev / dev.package."*" 的 opt-level（性能口径，见 P-018）。

## 下一步（按优先级，注明阻塞项）

1. **所有者复验 Q-017**：左栏收放手感（尤其长文档）、毛玻璃透出程度（不透明度 40~100）、
   两页展开图标是否同位置。
2. **可选：给预览加最大正文宽度**（未做，需所有者点头）——窗口够宽时正文宽度不随左栏变化，
   长文档收放可做到零重排；顺带改善长行可读性。属设计变更，不在本轮擅动。
3. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在 phase-2 §10.4；缩略图按 0.28 线性重排。
