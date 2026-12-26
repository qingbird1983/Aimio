# 会话交接接口

- 更新：2026-12-27 · 会话主题：**Q-204 余项收尾（Q-204-K 组件阶梯逐项评估与原生控件无障碍名称收口实现完成、待所有者实机验收）** · 分支 `main`
- 下一轮首项：待所有者验收 Q-204-F~K 后封存；按 roadmap §3.1 顺序取下一项（Q-205 动作注册表与 CLI 主功能命令化、Q-206 或测试债务）；开工前先清点债务与未决项

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag；详见 `git log`。
- **待所有者实机验收**：
  - Q-204-K（本批，方案 [phase-24-q204-component-ladder.md](../docs/design/plans/phase-24-q204-component-ladder.md)）：组件阶梯逐项评估结论落地 + 设置页空文本原生开关/下拉补 `.aria_label` + 守卫 + 原生开关焦点像素断言。
    - 评估结论（方案 §2）：G-02 焦点环原生经 theme 达标（新增原生开关像素断言）；G-03 行布局设置页统一 `setting_row` 达标；G-04 按钮原生经 theme 达标、弹层页脚 ghost 取消 + primary 保存、不新建包装入口；G-06 补齐空文本开关/下拉 `aria_label` + 语句级守卫；分段/tab 官方自带滑条不重复接；SideSheet 无使用场景不建统一组件（保留 §5 规格）；G-03/G-04 尺寸/状态回归测试缺口保留在测试债务。
    - 代码：`settings/mod.rs`（语言 select、hide-sidebar/reduce-motion/scroll-sync/status-bar 开关）、`settings/settings_editor_models.rs`（模型开关）、`settings/settings_provider.rs`（供应商开关）、`settings/settings_proxy.rs`（代理开关）、`settings/settings_translation.rs`（翻译模型 select、disable-reasoning 开关）补 `aria_label`；`settings/nav.rs` 从 `mod.rs` 拆出 `nav_column`（`mod.rs` 605 → 518 行，满足 ≤600）。
    - 测试：`tests/structure_guard.rs` 新增 `settings_native_controls_have_accessible_names`（16 passed）；`tests/input_focus_style.rs` 新增 `native_switch_keyboard_focus_uses_blue_hairline`（5 passed）。
  - Q-204-J（1e0ea4b）：侧栏文件树选中高亮改共享块接 `motion::glide`（方案 [phase-24-q204-glide-sidebar-row.md](../docs/design/plans/phase-24-q204-glide-sidebar-row.md)）。
  - Q-204-I（b3a76a1）：富文本与源码编辑器光标接 `motion::glide`（方案 [phase-24-q204-glide-editor-caret.md](../docs/design/plans/phase-24-q204-glide-editor-caret.md)）；IME/预编辑保持即时、选区矩形不接。
  - Q-204-H（92760e0）：设置页左导航与快速打开弹层选中行高亮改为单一共享块走 `motion::glide`（方案 [phase-24-q204-glide-navigation-rows.md](../docs/design/plans/phase-24-q204-glide-navigation-rows.md)）。
  - Q-204-G（574c3c1）：下拉弹层 `popup_list` 与菜单面板 `menu_system` 活动行高亮块走 `motion::glide`（方案 [phase-24-q204-glide-highlight.md](../docs/design/plans/phase-24-q204-glide-highlight.md)）。
  - Q-204-F（e10334d）：宫格列表时间列完整时间与 aria 标签守卫（方案 [phase-24-q204-aria-time-tooltips.md](../docs/design/plans/phase-24-q204-aria-time-tooltips.md)）。
- **已验收封存（历史）**：Q-204-D（安装版未重建）、Q-204-C、Q-204-B、Q-204-A、Q-201-B、Q-201-A、Phase-23、Phase-22、Q-211~217、Phase-18/20/21 等见 roadmap/CHANGELOG。
- 安装版：未重建（沿用所有者暂不构建的要求）；`dist\aimio-md-0.1.0-setup.exe` 仍为 Q-204-B 验收版 8,360,736 B。

## 本轮门禁（2026-12-27，Q-204-K）

- `cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0。
- 增量测试：`--test structure_guard` 16 passed；`--test input_focus_style` 5 passed；`--lib settings` 23 passed；`--test sidebar_standard` 3 passed（nav 拆分后）。
- 全量测试（`tmp\q204k-test4.log`）：107 targets 合计 **1256 passed / 0 failed / 1 ignored**；期间并行偶发：首轮与复跑 `layout::full_width_keeps_the_body_inside_the_document_area`（`no Label is named "Body text here."`）、单线程跑换 `aimio-markdown` 的 `media::image::cache::tests::width_reset_redecodes_when_previous_bitmap_is_smaller_than_new_request`（`cache_tests.rs:92` left 150 vs right 50），均单跑通过；layout 整跑 55 passed。
- `scripts/check-size` 通过（2 项既有提醒：briefs 82>30、tmp 277+>20）；`scripts/check-secrets` 通过（377 文件）。
- 实机目测待所有者验收；静帧 `shot` 不适用（仅无障碍名称与既有主题焦点环，末帧外观不变）。

## 下一步（下一轮）

1. 待所有者实机验收：Q-204-K、Q-204-J、Q-204-I、Q-204-H、Q-204-G、Q-204-F；验收后封存进 roadmap §1 已完成表并更新 CONTEXT。
2. 按 roadmap §3.1 顺序取下一项：Q-205 动作注册表与 CLI 主功能命令化、Q-206 workspace/translate/settings CLI 与 GUI-bridge、长函数清理、测试债务（G-03/G-04 控件尺寸/状态回归测试、并行偶发失败）。
3. 安装版重建待所有者通知。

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
