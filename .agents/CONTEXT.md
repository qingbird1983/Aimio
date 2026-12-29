# 会话交接接口

- 更新：2026-12-30 · 会话主题：**Q-238 预览 / 编辑体验修复批次（所有者点名 5 条；①③④⑤已实现，②待复现）** · 分支 `main`
- 下一轮首项：**等所有者实机验收 Q-238 并补充 ② 宽表最右裁切复现样例/截图**；验收通过后按惯例重建安装版（默认不升 0.1.2）。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.2（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-238 实现完成待验收（2026-12-30）**：[方案](docs/design/plans/q-238-preview-edit-bugfix.md)。
  - ① 仅译文有序列表未回填：`aimio-translate::projection` 容器递归变化回写祖先 `origin_hash`（补回归）。
  - ③ 代码块语言栏与代码内容间距：`CodeSpec.body_pad_top` 12 → 4（卡顶 40；visual-baseline 同步）。
  - ④ 预览隐藏右侧悬停复制按钮：`UiState.hide_copy` 由阅读基座置 true；代码/Mermaid/表格复制在排版期不生成，编辑页保留。
  - ⑤ 块公式统一走行内同款公式浮层：`MathTarget::{Inline, Block}`；点击/键盘进入/Enter 打开（浮层锚定公式本体，补普通/滚动后坐标回归），提交 `edit_source_block` 写回并移出光标；块公式无源码卡/源码按钮/悬停焦点环，新增 `query::block_math_at/block_math_rect`、`richtext-block-math-label`。
  - ② 超宽表格横向滚到最右右边被裁：常规场景（多窗口宽/字号/GFM/HTML/callout/list/最大滚动位像素）未复现，**待所有者提供样例文件或截图（注：视图模式、窗口宽、DPI 缩放）**。
- 既有封存：Q-237 侧栏滚动容器化与树区留白 8px（验收通过，安装版已重建）、调研 42 PDF（延期立项）。
- 测试基线 **1410**（+ projection 容器 origin_hash 回归 1、块公式滚动后浮层锚点回归 1）。

## 关键实现事实（下一轮排查/续作用）

- Q-238 公式浮层：`richtext/inline_edit.rs::MathTarget`；`query/caret.rs::normalize_caret` 对 MathBlock 特判保留光标（块公式无行文本 span）；`typeset/source_box.rs::layout_math_editing` 仅登记媒体槽 + `source_path` 定位，无 `.source()`；`richtext/blocks.rs::is_media_source_kind` / `state.rs::source_card_editable` 与 `aimio-editor::source_box::source_context` 均不含 MathBlock。
- Q-238 预览复制：`UiState.hide_copy`（`typeset/types.rs`）；`code_card.rs::push_header_buttons` 跳过复制按钮、`table_layout.rs::push_table_copy_chrome` 早返回；`reading_base/mod.rs::render_document` 置 true（编辑页 `richtext/blocks.rs::ui_state` 默认 false）。
- Q-237 既有速查仍有效：侧栏行模型只在 `aimio-workspace::sidebar`；`tree.rs`/`tree_row.rs` 分工；ISCC 用绝对正斜杠路径；调研编号已到 42；测试并行偶发竞争见风险。
- 既有速查：`cargo test` temp PermissionDenied 时 TEMP/TMP 指仓库内 `target-scratch`；但 `aimio-workspace` 路径别名用例须系统 temp 单跑，全量默认 temp 可过；**不要**自动启动 Aimio GUI 或桌面 bat。

## 自验（2026-12-30，Q-238）

- **passed**：`cargo fmt --all`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace` **1410 passed / 0 failed / 1 ignored**；`scripts/check-size`（1 项活文档软上限 162>150 提醒）；`scripts/check-secrets`（473 文件通过）。
- **not run**：安装版重建（待所有者验收）、push。

## 风险 / 待留意

- Bug ② 宽表右缘裁切未复现：不能排除特定表格内容/模式（预览 vs 编辑 vs 对照、DPI 缩放）；需所有者样例。
- 本机完整性标签坑（2026-12-29 实证）：仓库根曾被注入 Low 完整性 + Everyone DENY；写 APPDATA/temp 被拒先 `icacls <仓库>` 排查。
- 发布链路依赖代理 7897；git/gh 直连 github 常 reset；既有教训 P-072 / P-073 / P-010 / P-049 / P-070 / P-074 / P-075；cpui 快照补丁 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。
- 安装版构建后清理仓库 `target/` 缓存（roadmap §3.5）。
