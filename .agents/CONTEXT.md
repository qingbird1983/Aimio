# 会话交接接口

- 更新：2026-12-30 · 会话主题：**v0.1.3 已发布（Q-238 验收通过；push / tag / GitHub Release 完成）** · 分支 `main`
- 下一轮首项：**无进行中任务；从 roadmap §3 backlog 取新任务或等所有者指派**。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **v0.1.3 发布成功（2026-12-30）**：Q-238 所有者验收通过；`Cargo.toml` / `Cargo.lock` 升 0.1.3；发布日志 `.github/release-notes/v0.1.3.md`；本地安装版 `dist\aimio-0.1.3-setup.exe` 8,535,430 B（01:25，FileVersion 0.1.3）。main CI `52574671792` 全绿；tag `v0.1.3`（`17c3974`）触发 Release `52574699295` 成功（8m36s）：[Aimio v0.1.3](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.3)（正式版，非 prerelease，body 为手写发布日志），资产 `aimio-0.1.3-setup.exe` 8,530,248 B，digest `sha256:c93151016e0e49ae08026ea2b7f055bb238292462527bb563ac22f0cf318bf1c`；推送经本机代理 7897（HTTPS remote）。
- **Q-238 已验收（2026-12-30）**：[方案](docs/design/plans/q-238-preview-edit-bugfix.md)。
  - ① 仅译文有序列表未回填：`aimio-translate::projection` 容器递归变化回写祖先 `origin_hash`（补回归）。
  - ③ 代码块语言栏与代码内容间距：`CodeSpec.body_pad_top` 12 → 4（卡顶 40；visual-baseline 同步）。
  - ④ 预览隐藏表格右侧悬停复制按钮（仅表格）：`UiState.hide_table_copy` 由阅读基座置 true；仅 `TableCopy` 在排版期不生成，代码块 / Mermaid 复制保留。
  - ⑤ 块公式统一走行内同款公式浮层：`MathTarget::{Inline, Block}`；点击/键盘进入/Enter 打开（浮层锚定公式本体，补普通/滚动后坐标回归），输入框 `TextField.multiline(1).max_rows(6)` 超长 TeX 自动折行增高（多行走自适应外框不套定高 frame）、面板宽随渲染公式自适应（超宽等比缩放 `paint_math_box(..., scale)`）、Enter 仍提交；提交 `edit_source_block` 写回并移出光标；块公式无源码卡/源码按钮/悬停焦点环，新增 `query::block_math_at/block_math_rect`、`richtext-block-math-label`。
  - ② 超宽表格（>5 列横滚）右边线缺失：横滚表外框 `Border` 固定可视区宽度，`scroll_clip::apply` 对视口框 `Border` 不平移不裁剪（补初始+滚到最右边线回归）。
- 既有封存：Q-237 侧栏滚动容器化与树区留白 8px（验收通过，安装版已重建）、调研 42 PDF（延期立项）。
- 测试基线 **1412**（+ projection 容器 origin_hash 1、块公式滚动锚点 1、宽表视口框边线 1、长公式折行 1）。

## 关键实现事实（下一轮排查/续作用）

- Q-238 公式浮层：`richtext/inline_edit.rs::MathTarget`；`query/caret.rs::normalize_caret` 对 MathBlock 特判保留光标（块公式无行文本 span）；`typeset/source_box.rs::layout_math_editing` 仅登记媒体槽 + `source_path` 定位，无 `.source()`；`richtext/blocks.rs::is_media_source_kind` / `state.rs::source_card_editable` 与 `aimio-editor::source_box::source_context` 均不含 MathBlock。
- Q-238 预览复制：`UiState.hide_table_copy`（`typeset/types.rs`）；仅 `table_layout.rs::push_table_copy_chrome` 早返回（`code_card.rs` 复制按钮保留）；`reading_base/mod.rs::render_document` 置 true（编辑页 `richtext/blocks.rs::ui_state` 默认 false）。
- Q-238 宽表外框：`table_layout.rs` 横滚表 `Border` 宽 = 可视列宽；`scroll_clip::apply` 对视口框 `Border`（x/宽等于滚动区）直接保留；`typeset/scroll_clip` 其它 Border 仍平移裁剪。
- Q-237 既有速查仍有效：侧栏行模型只在 `aimio-workspace::sidebar`；`tree.rs`/`tree_row.rs` 分工；ISCC 用绝对正斜杠路径；调研编号已到 42；测试并行偶发竞争见风险。
- 既有速查：`cargo test` temp PermissionDenied 时 TEMP/TMP 指仓库内 `target-scratch`；但 `aimio-workspace` 路径别名用例须系统 temp 单跑，全量默认 temp 可过；**不要**自动启动 Aimio GUI 或桌面 bat。

## 自验（2026-12-30，v0.1.3 发布）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets -- -D warnings`；全量 `cargo test --workspace` **1412 passed / 0 failed / 1 ignored**；`scripts/check-size`（1 项活文档软上限 162>150 提醒）；`scripts/check-secrets`（407 文件通过）。
- 本地安装版：`dist\aimio-0.1.3-setup.exe` 8,535,430 B（2026-12-30 01:25，FileVersion/ProductVersion 0.1.3）。
- 发布：main CI `52574671792` 全绿（9m16s）；tag `v0.1.3`（`17c3974`）触发 Release `52574699295` 成功（8m36s）：[Aimio v0.1.3](https://github.com/qingbird1983/Aimio/releases/tag/v0.1.3)（正式版，非 prerelease；body 为手写发布日志）；资产 `aimio-0.1.3-setup.exe` 8,530,248 B，digest `sha256:c93151016e0e49ae08026ea2b7f055bb238292462527bb563ac22f0cf318bf1c`。
- **not run**：无（push / tag / Release 均完成）。

## 风险 / 待留意

- 实现口径：预览隐藏复制只针对表格（所有者明确纠正）；公式浮层输入框为多行自动换行（Role = MultilineTextInput），Enter 仍提交。
- 本机完整性标签坑（2026-12-29 实证）：仓库根曾被注入 Low 完整性 + Everyone DENY；写 APPDATA/temp 被拒先 `icacls <仓库>` 排查。
- 发布链路依赖代理 7897；git/gh 直连 github 常 reset；既有教训 P-072 / P-073 / P-010 / P-049 / P-070 / P-074 / P-075；cpui 快照补丁 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。
- 安装版构建后清理仓库 `target/` 缓存（roadmap §3.5）。
