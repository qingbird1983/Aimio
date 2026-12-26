# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-219 修复审计 38 全部发现（所有者验收通过并封存，安装版已重建）** · 分支 `main`
- 下一轮首项：按 roadmap §3.1 顺序取下一项——Q-205 动作注册表与 CLI 主功能命令化、Q-206 workspace/translate/settings CLI 与 GUI-bridge、长函数清理、测试债务；Q-218 编号 12（`projection.rs` 参数 struct，可选）留后续 Q

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；详见 `git log`。
- **本轮 Q-219（2026-12-27 所有者验收通过并封存，安装版已重建）**：按 [调研 38](../docs/design/research/38-ponytail-audit-2026-12-27.md) 编号 1–10 全部实施，并带掉两处每帧小分配（明细见 CHANGELOG）。注：发现 6 的共享实现按依赖方向落在 `aimio-translate`（workspace 重导出 `same_path_resolved`/`same_spelling`/`normalized_path_text`），未放进 workspace（workspace→translate，反向会成环）。
- **已验收封存（历史，2026-12-27 所有者全部验收通过）**：Q-204-A~K 全部实现并验收（明细见 roadmap §1 已完成表与 CHANGELOG）；Q-204 唯一未并入项为统一浮层宿主 G-01（维持只收锚定输入浮层）；G-03/G-04 控件尺寸/状态回归测试留测试债务。
- **已验收封存（2026-12-27 所有者通知验收通过）**：Q-218（审计 37 修复轮）——按 [调研 37](../docs/design/research/37-ponytail-audit-2026-12-27.md) 编号 1–11 与未编号小项清理；**未做**：编号 12（`projection.rs` 参数 struct，Nice/可选，留待单独 Q）。
- 安装版最新（Q-219 验收后重建，2026-12-27 04:06:15）：`dist\aimio-md-0.1.0-setup.exe` **8,382,070 B**；`target\release\aimio-md.exe` 22,073,344 B；0.1.0 未升。

## 本轮自验（2026-12-27，Q-219）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0；`cargo test --workspace --locked --offline --no-fail-fast` 107 targets **1257 passed / 0 failed / 1 ignored**（`target\test-out-219c.txt`；首轮并行 `source_editor` 光标游走偶发失败、单跑通过，已记 roadmap §3.1）。
- `scripts/check-size --quiet` 通过（2 项既有提醒：briefs 82>30、tmp 289>20）；`scripts/check-secrets --quiet` 通过（379 文件 × 8+2 模式）。
- 验收后安装版重建（2026-12-27）：`cargo build --release -p aimio --locked --offline`（3m51s）→ `ISCC.exe installer\aimio-md.iss`（4.589s）→ `dist\aimio-md-0.1.0-setup.exe` 8,382,070 B（0.1.0 未升）。
- 未做：实机 UI 目测（无 UI/行为变更，所有者验收通过）。
- 未编号小项：带掉右键菜单未打开每帧构建菜单项/文案、列表时间文本每帧重复 `format_time`（渲染与 tooltip 共用一次计算）；其余按审计 38（sidebar 行模型、`ui_signature`、`byte_to_anchor`、`locale` TODO、`projection.rs`）保留不动或留单独 Q。
- 实测代码 diff（含测试，不含文档）：25 个文件 +261 / -189 行；无新增依赖。

## 风险 / 待留意

- 路径同一性两套语义勿混用：`aimio_workspace::same_path` 是无 IO 写法归一版（侧栏/配置热路径用）；需要 `canonicalize` 兜底（symlink/subst）用共享的 `same_path_resolved`（实现在 `aimio-translate::view`，workspace 重导出）。路径折叠唯一实现 `aimio_translate::folded_path`。
- `DocumentColors` 只镜像实际绘制读取的 8 个字段；新页面要其它色值直接取核心 `aimio_markdown::render::colors`，不要恢复整份零读镜像与 `#[allow(dead_code)]`。
- `source_editor.focused` 每帧开头清零：绘制期判断源码编辑器聚焦必须用 `App.editor_was_focused`（上一帧值），不要改回读 `state.focused`；`editor_response` 是 scroll 容器响应，不代表画布聚焦。
- `paint_caret` 参数已达 8 个（带 `#[allow(clippy::too_many_arguments)]`），后续再加参数应改为传入结构体。
- `ui.spring` 首次见键即目标：光标首见键直接落在目标（不滑入），之后移动才追；失焦/重新聚焦走 `ui.snap_spring`。
- 富文本侧 `app.rich_editor.focused` 不每帧重置，可直接用于绘制期判断。
- 设置导航/快速打开共享块父列不裁剪；侧栏文件树高亮以内容坐标跨行绘制段，依赖行容器裁剪（不拦指针）；分组头（主页/资料库）不参与共享块，保持即时；行高用上一帧实际值（折叠动画中相差一帧）。
- 菜单面板高亮目标由上一帧计算：活动行出现有一帧延迟。
- `focusable_controls_have_aria_labels` 为语句级检查 + 3 文件白名单；新增 `.focusable()` 需确认同句/后续语句有 `.aria_label(...)`；原生控件（非 focusable canvas）由 `settings_native_controls_have_accessible_names` 守 `src/settings` 的 `ui.switch(`/`ui.select(`。
- `settings/mod.rs` 在 Q-204-K 曾达 605 行（超过 600 硬上限）：新增代码前先看行数，`nav_column` 已拆到 `settings/nav.rs`，继续增长应按同样方式拆子模块。
- 原生 `<select>`/`switch` 等空文本控件必须挂 `.aria_label(...)`，否则读屏只能读到空名（左侧标签不自动关联）。
- 全量并行偶发失败见 roadmap §3.1；`check-size` 既有 `briefs/` 与 `tmp/` 提醒仍有效。
