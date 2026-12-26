# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-204 余项收尾（Q-204-F~K 已全部验收通过，安装版已重建）** · 分支 `main`
- 下一轮首项：按 roadmap §3.1 顺序取下一项——Q-205 动作注册表与 CLI 主功能命令化、Q-206 workspace/translate/settings CLI 与 GUI-bridge、长函数清理、测试债务；开工前先清点债务与未决项

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；详见 `git log`。
- **已验收封存（历史，2026-12-27 所有者全部验收通过）**：
  - Q-204-F（e10334d）：宫格列表时间列完整时间 tooltip 与 aria 标签守卫（方案 [phase-24-q204-aria-time-tooltips.md](../docs/design/plans/phase-24-q204-aria-time-tooltips.md)）。
  - Q-204-G（574c3c1）：下拉弹层 `popup_list` 与菜单面板活动行高亮块接 `motion::glide`（方案 [phase-24-q204-glide-highlight.md](../docs/design/plans/phase-24-q204-glide-highlight.md)）。
  - Q-204-H（92760e0）：设置页左导航与快速打开弹层选中行高亮改单一共享块走 `motion::glide`（方案 [phase-24-q204-glide-navigation-rows.md](../docs/design/plans/phase-24-q204-glide-navigation-rows.md)）。
  - Q-204-I（b3a76a1）：富文本与源码编辑器光标接 `motion::glide`（IME/预编辑保持即时、选区矩形不接；方案 [phase-24-q204-glide-editor-caret.md](../docs/design/plans/phase-24-q204-glide-editor-caret.md)）。
  - Q-204-J（1e0ea4b）：侧栏文件树选中高亮跨行共享块走 `motion::glide`（方案 [phase-24-q204-glide-sidebar-row.md](../docs/design/plans/phase-24-q204-glide-sidebar-row.md)）。
  - Q-204-K（da7f68e）：组件阶梯逐项评估落定（G-02/G-03/G-04 原生经 theme 达标、G-06 补齐空文本开关/下拉 `aria_label` + 守卫、分段/tab 官方自带滑条不重复接、SideSheet 无使用场景不建）；`settings/nav.rs` 从 `mod.rs` 拆出 `nav_column`（方案 [phase-24-q204-component-ladder.md](../docs/design/plans/phase-24-q204-component-ladder.md)）。
- Q-204 余项全部闭环：Q-204-A~K 全部已实现并验收；唯一未并入项为统一浮层宿主 G-01（维持只收锚定输入浮层）；G-03/G-04 控件尺寸/状态回归测试留测试债务。
- 安装版：2026-12-27 验收后已重建（0.1.0 未升）——`dist\aimio-md-0.1.0-setup.exe` **8,384,366 B**（2026-12-27 02:08:04），`target\release\aimio-md.exe` 22,066,688 B。

## 本轮验收与安装版（2026-12-27，Q-204-F~K）

- 所有者通知验收全部通过并要求构建安装版；Q-204-F~K 全部封存。
- 构建：`cargo build --release -p aimio --locked --offline` exit 0；`ISCC.exe installer\aimio-md.iss` exit 0（4.797s）→ `dist\aimio-md-0.1.0-setup.exe` 8,384,366 B；版本 0.1.0 未升。
- 之前门禁（Q-204-K）：fmt 通过；clippy exit 0；全量测试 107 targets 1256 passed / 0 failed / 1 ignored（`tmp\q204k-test4.log`）；check-size 通过（2 项既有提醒：briefs 82>30、tmp 281>20）；check-secrets 通过（377 文件）。

## 下一步（下一轮）

1. 按 roadmap §3.1 顺序取下一项：Q-205 动作注册表与 CLI 主功能命令化（`edit`/`batch`/`export` 等）、Q-206 workspace/translate/settings CLI 与 GUI-bridge、长函数清理、测试债务（G-03/G-04 控件尺寸/状态回归测试、并行偶发失败）。
2. 安装版已重建，待所有者实机核验新版本。

## 风险 / 待留意

- `source_editor.focused` 每帧开头清零：绘制期判断源码编辑器聚焦必须用 `App.editor_was_focused`（上一帧值），不要改回读 `state.focused`；`editor_response` 是 scroll 容器响应，不代表画布聚焦。
- `paint_caret` 参数已达 8 个（带 `#[allow(clippy::too_many_arguments)]`），后续再加参数应改为传入结构体。
- `ui.spring` 首次见键即目标：光标首见键直接落在目标（不滑入），之后移动才追；失焦/重新聚焦走 `snap_glide` 对齐。
- 富文本侧 `app.rich_editor.focused` 不每帧重置，可直接用于绘制期判断。
- 设置导航/快速打开共享块父列不裁剪；侧栏文件树高亮以内容坐标跨行绘制段，依赖行容器裁剪（不拦指针）；分组头（主页/资料库）不参与共享块，保持即时；行高用上一帧实际值（折叠动画中相差一帧）。
- 菜单面板高亮目标由上一帧计算：活动行出现有一帧延迟（已记入方案 §3）。
- `focusable_controls_have_aria_labels` 为语句级检查 + 3 文件白名单；新增 `.focusable()` 需确认同句/后续语句有 `.aria_label(...)`；原生控件（非 focusable canvas）由 `settings_native_controls_have_accessible_names` 守 `src/settings` 的 `ui.switch(`/`ui.select(`。
- `settings/mod.rs` 在 Q-204-K 曾达 605 行（超过 600 硬上限）：新增代码前先看行数，`nav_column` 已拆到 `settings/nav.rs`，继续增长应按同样方式拆子模块。
- 原生 `<select>`/`switch` 等空文本控件必须挂 `.aria_label(...)`，否则读屏只能读到空名（左侧标签不自动关联）。
- 全量并行偶发失败见 roadmap §3.1；`check-size` 既有 `briefs/` 与 `tmp/` 提醒仍有效。
