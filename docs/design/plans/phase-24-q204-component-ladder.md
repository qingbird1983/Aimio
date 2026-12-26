# Phase 24 · Q-204-K 组件阶梯逐项评估与原生控件无障碍名称收口

- 何时读：接手 Q-204 余项收尾、评估组件选型、或改动设置页原生控件可访问名称时。
- 状态：实现完成、待所有者实机验收（2026-12-27）。
- 范围：逐项评估组件阶梯（G-02 焦点环 / G-03 行布局 / G-04 按钮 / G-06 无障碍名称）并给出结论；补齐设置页空文本原生开关/下拉的 `aria_label` 与语句级守卫；评估 SideSheet 是否建统一组件。不改组件视觉、尺寸或交互语义。

## 1. 背景

组件标准 §9 的「评估中」项（开关/分段/下拉/滑块/复选、按钮）与 §10「后续补 G-03/G-04 控件尺寸/状态测试」需在 Q-204 余项里逐项给出结论，避免长期挂着「评估中」。调研结论：

- 原生控件（switch/checkbox/select/segmented/slider）全部经 theme：`ui/tokens.rs` 的 `app_theme` 设 `ring: accent`、`focus_ring_width: 1.0`，`motion` 受 `reduce_motion` 控制；
- 设置页原生控件在 `setting_row` 右侧；按钮用 `ui.button` 变体（primary/outline/ghost/danger/small）；
- 设置页多处空文本 `ui.switch` / `ui.select` 未挂 `.aria_label`（名称只在左侧标签上，读屏读不到）。

## 2. 逐项结论（阶梯）

| 项 | 档位 | 结论 |
|---|---|---|
| G-02 焦点环 | 原生经 theme | ✅ 达标：焦点环由 `theme.ring`/`theme.focus_ring_width` 统一（1px accent 发丝线）；新增原生开关像素断言，原生按钮/原生下拉/自建下拉/导航行已有断言；分段/滑块/复选走同一 theme，不另造环 |
| G-03 行布局 | 原生经 theme + 标准行容器 | ✅ 达标：设置页统一 `setting_row`/卡片行（`ui/components.rs`），控件在右侧 |
| G-04 按钮 | 原生经 theme | ✅ 达标：全部 `ui.button` 变体经 theme；弹层页脚统一 ghost 取消 + primary 保存（`settings_editor.rs`）；不新建包装入口（YAGNI） |
| G-06 无障碍名称 | 原生 + 应用层补名称 | ✅ 已补齐 + 守卫：空文本 switch/select 加 `.aria_label(...)`；新增 `settings_native_controls_have_accessible_names` 守卫 |
| 分段/tab | 原生 | 官方 `ui.segmented` 自带滑条，不重复接 glide（Q-204-H 已裁决） |
| SideSheet | 不建 | 当前无使用场景（src 无调用；官方 `ui.sheet` 路径已顺延），保留 §5 规格，未来有场景再立项 |

## 3. 改动落点

- `settings/mod.rs`：语言 `ui.select` 加 `aria_label(t!("settings-language"))`；open-hides-sidebar / reduce-motion / scroll-sync / show-status-bar 四个开关加名称（show-markup / input-assist 原有）。
- `settings/settings_editor_models.rs`：模型开关 `aria_label(name.clone())`，行文本 tooltip 改 clone 保留所有权。
- `settings/settings_provider.rs`：供应商开关 `aria_label(title.clone())`。
- `settings/settings_proxy.rs`：代理开关 `aria_label(t!("settings-proxy-enabled"))`。
- `settings/settings_translation.rs`：翻译模型 `ui.select` `aria_label(label)`；disable-reasoning 开关 `aria_label(t!("settings-disable-reasoning"))`。
- `settings/nav.rs`：从 `settings/mod.rs` 拆出 `nav_column`（aria_label 增加使 `mod.rs` 达 605 行超过 600 硬上限；拆出后 `mod.rs` 518 行，行为不变）。
- `tests/input_focus_style.rs`：新增 `native_switch_keyboard_focus_uses_blue_hairline`（Tab 到「显示 Markdown 标记」开关，断言 1px accent 发丝环、-2..-5px 无蓝色）。
- `tests/structure_guard.rs`：新增 `settings_native_controls_have_accessible_names`（`src/settings` 下 `ui.switch(`/`ui.select(` 语句链须带 `.aria_label(`，跳过测试文件与注释行）。
- 文档：`component-standards.md` §5 SideSheet 状态、§9 归属表、§10 执行器；`roadmap` §1.1/§3.1/§4；`CHANGELOG`；`.agents/CONTEXT.md`。

## 4. 自验

- `cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；
- 增量：`--test structure_guard` 16 passed；`--test input_focus_style` 5 passed；`--lib settings` 23 passed；
- 全量：`cargo test --workspace --locked --offline --no-fail-fast` → 107 targets 合计 1256 passed / 0 failed / 1 ignored（`tmp\q204k-test4.log`）；期间三轮并行偶发（layout `full_width` ×2、`aimio-markdown` image cache `width_reset` ×1）均单跑通过，已记 roadmap §3.1 测试债务；
- `scripts/check-size`、`scripts/check-secrets`。

## 5. 未覆盖 / 边界

- 未为分段/滑块/复选逐个补像素级焦点环测试（同一 theme 机制，已由 tokens 单测 + 原生按钮/开关/下拉断言覆盖）；G-03/G-04 控件尺寸/状态回归测试缺口保留（原 §10「后续补」）。
- 未改变任何视觉、尺寸、交互语义；未做静态 `shot`（仅无障碍名称与既有主题环，末帧外观不变）；实机目测待所有者验收。
