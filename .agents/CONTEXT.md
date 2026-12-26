# 会话交接接口

- 更新：2026-12-26 · 会话主题：**Q-201-B 查找替换条迁统一锚定浮层（富编辑 + 源码；已实现、自测通过，待所有者实机验收）** · 分支 `main`
- 下一轮首项：所有者实机验收 Q-201-B → 验收通过后重建安装版（0.1.0 不升）；之后按 roadmap 取下一项（Q-204 等，以 roadmap 为准）

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；本轮改动已提交（见 `git log`）。
- **Q-201-B 已实现、自测通过，待所有者实机验收（2026-12-26）**：
  - 宿主：`crates/aimio-app/src/ui/anchor_overlay.rs` 新增 `AnchorOverlayKind::Find`（动效键 `anchor-overlay-find`）与 `show_top_end(ui, pane, width, progress, children)`：锚点 `Rect::new(pane.x, pane.y, pane.w, 0)` + `Place::Anchored { side: Bottom, align: End }`，贴编辑区右上角；窄窗宽度上限 `win_w - 8`；Esc/外点遮罩沿用宿主。`show`/`show_aligned` 未动。
  - 富编辑：`richtext/find.rs` 的 `render_overlay(app, ui, pane, progress)` 把查找/替换条（`render_find_bar`）装进 `show_top_end`；`richtext/mod.rs` 在画布与 `panels::render` 之后调用（pane = `scroll_rect`）；不再从正文流内渲染，不占正文流、不改块顶/滚动；展开替换同排、右缘钉住；计数/无结果态沿用共享外壳；Esc/外点/关闭按钮 → `close_and_refocus`（关状态 + `app.rich_editor.refocus = true`）。
  - 源码页：`editor/find_replace.rs` 的 `render_find_bar` 由 `render_overlay(app, ui, pane, progress)` 包装进 `show_top_end`（pane 每帧取 `editor_response.rect()`，见 `editor/view/mod.rs`）；`close_source_find` 关状态并置 `source_editor.refocus = true`；回焦帧经 `refocus_scroll` 保存/恢复源码滚动偏移（不拉回文首）。
  - 宽度：两处共用 `find_bar_width(replace_open)`：收起 460 / 展开 800，计数槽预留；`ponytail:` 注记：窄窗（< 约 850）会被夹到窗宽 - 8，后续如需按编辑区宽自适应再改。
  - 核心改动：`aimio-editor` 的 `find.rs`/`find_edit.rs`/`model.rs` 配合共享查找条与替换状态；`richtext/state.rs`、`richtext/mod.rs`、`richtext/panels.rs`、`richtext/find.rs` 接线。
  - 新增 `richtext/tests_q201_find.rs` 3 条：富编辑浮层贴右上且跳转/正文滚动时位置不变；展开替换同排 + 右缘钉住 + 无结果计数 0；源码打开/关闭/外点不改滚动、Esc 真实回焦（`harness.focused() == Role::MultilineTextInput`）。
  - 测试更新：`richtext/tests_m1a.rs` 查找替换用例补外点关闭语义（外点画布现在关闭查找条，继续替换前需重开）；`tests/source_editor.rs::replace_all_is_one_undo_step` 替换全部后先 Esc 关浮层再回焦（测试编辑区仅 395 宽，浮层会覆盖原点击点，是预期行为）。
- **已验收封存（历史）**：Q-201-A（2026-12-26 验收，安装版 8,355,585 B 重建于 20:39:36）、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。

## 本轮门禁（2026-12-26）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过。
- `cargo test --workspace --locked --offline --no-fail-fast` 完整复跑 **1241 通过 0 失败 1 ignored**（107 targets）。首轮全量 CLI 过滤输出只剩 `error: 1 target failed`，失败目标名被截断未定位；复跑完整日志 0 失败，若再现按测试债务记录。
- `scripts/check-size` 通过（既有 briefs 82 / tmp 超阈值提醒）；`scripts/check-secrets` 通过（367 文件）。
- 文档：CHANGELOG 已加 Q-201-B 条目；方案 §9、roadmap、component-standards、editing-flow-checklist 已标「已接入、待验收」。

## 下一步（下一轮）

1. **请所有者实机验收 Q-201-B**：富编辑/源码页打开查找（Ctrl+F/H）→ 条贴编辑区右上角、不顶动正文；跳转/滚动正文时条不动；展开替换同排；无结果显示 0；Esc/外点/关闭按钮只关不改正文、回焦且源码不跳回文首。
2. 验收合格后：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` → `dist\aimio-md-0.1.0-setup.exe`（版本 0.1.0 不升），并更新 CHANGELOG/CONTEXT/roadmap。
3. 计划外 backlog：Q-204 统一动效迁移、Q-205/Q-206、测试债务（并行偶发记录见 roadmap §3.1）等，按 roadmap 取。

## 风险 / 待留意

- **窄编辑区遮挡**：条固定 460/800 宽，窄编辑区（如源码分栏或小窗）会向左覆盖正文，可能盖住正文/编辑区点击点（`tests/source_editor.rs` 已按此调整）；若验收反馈需要按编辑区宽自适应，改 `find_bar_width` 并让 `show_top_end` 收到可用宽。
- **面板叠放**：查找条在画布与 `panels::render` 之后绘制，与 Q-201-A 面板同时打开时位于其上；若出现互压，按需在打开查找时收其它面板或调整调用顺序。
- **外点语义**：查找条打开时，点击正文（含富编辑）只关闭查找条并回焦，不透传到正文选区/命中——已由测试覆盖，属 Q-201 统一宿主口径。
- **门禁偶发**：全量并行曾出现 `error: 1 target failed`（首轮被截断未定位）与 `layout::translation_refills_translated_text` 5s 加载超时一例（单跑通过）；复跑通过后记入 roadmap §3.1 测试债务，后续留意。
- `check-size` 既有 `briefs/`（82 文件）与 `tmp/`（>20 文件）提醒仍有效。
