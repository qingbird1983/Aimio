# Phase-6 W2 设计 / 实施稿：排版偏好设置 UI（字号 / 行距 / 四档列宽）

- 状态：实现完成（2026-12-16），待所有者实机目测验收（standards/10）
- 日期：2026-12-16
- 关联：[W0 设计稿](00-w0-foundation.md) · [W1 实施稿](01-w1-typography.md) · [Phase-6 合同](../../plans/phase-6-markdown-polish.md) · [ADR-0007](../../adr/ADR-0007-cpui-dependency-for-remote.md) · [pages](../../ui/pages.md)
- 何时读：改设置页外观 › 文档排版偏好、顶栏「更多」页宽入口、离屏译文视图自检前

## 1. 落地对照

| 项 | 落位 |
|---|---|
| 外观 › 文档三行 | 新增 `settings/reading.rs`（`settings/mod.rs` 调 `reading::rows`，避免 600 行超限）：正文字号滑杆（12–28，步进 1，默认 16）、行距滑杆（1.2–2.2，步进 0.1，默认 1.625）、正文宽度四档分段（窄 680 / 标准 820 / 较宽 1040 / 全宽） |
| 控件与取值显示 | cpui `Slider` + `.label(...)`（W2 本地补丁：滑杆可访问名）；右侧显示当前值：`{ $value } px` 与行距 `1.625`（最多三位小数、去尾零；拖动后 0.1 步进） |
| 写回与持久化 | 仅 `ui.slider(...).changed()` 时写 `app.config` 并 `save_config(app)`；行距写回前归到 0.1 步进（浮点吸附尾差），**静止时不写回**，默认 1.625 不会被吞成 1.6 |
| 实时生效 | 配置改动每帧由 `App::reading_style` 推导 `ReadingStyle`；`panes::reading_body` 以 `reading_style_key`（字号 bits + 行距 bits）变更清空 `block_window` 与 `translation_window`（W0 接线）——原文 / 仅译文 / 对照三处共用 |
| 页宽入口同步 | `shell/more_menu.rs` 顶栏「更多」菜单页宽四档（补「窄」）；文案与设置页统一用 `settings-width-*`（删除 `settings-body-width-{standard,wide,full}` 三旧 id） |
| 文案 | `locales/{zh-CN,en-US}/settings.ftl`：`settings-reading-font-size` / `-desc` / `-value`、`settings-reading-line-height` / `-desc` / `-value`、`settings-width-narrow` |
| cpui 本地补丁 | `ui/slider.rs`：`Slider::label(...)` 给滑杆加 accessible name（`describe` 的 `label`）；登记 ADR-0007 |
| 离屏自检修复 | 打开文档会把 `translation_on` 重置为 false，旧 `+translation` / `+both` 截图实际落在原文预览；新增 `App.offscreen_translation: Option<bool>`，在 `App::ui` 文档就绪后调 `set_translation_view(side)`，译文 / 对照真正进入译文视图（`+both` 走对照）；另增 `+reading-large` 后缀（字号 22 / 行距 1.9）做偏好对照 shot |

## 2. 自验记录（2026-12-16）

- 单元 / 交互测试（`settings::reading::tests`）：
  - `sliders_and_four_widths_update_config_and_persist`：四档宽度文案齐备；点「窄」→ `BodyWidth::Narrow`；字号
    滑杆可访问名「正文字号」+ 方向键改值且 `{N} px` 显示即时更新；行距滑杆 `End` → 2.2 并显示；静止时
    默认 1.625 保持不变且显示 `1.625`；`Config::load` 读回 `body_width` / `reading_font_size` /
    `reading_line_height` 新值。
  - `reading_config_live_updates_source_and_translation`：`preview` / `document+translation` /
    `document+both` 三视图（后两者断言 `translation_on` 为真，确实走 `translate_view`）修改配置后段落
    高度实时放大，仅改行距也重排。
- 布局测试：`tests/layout.rs::more_menu_has_document_width_views_and_document_actions` 改四档分段。
- i18n：`cargo test -p aimio-i18n` 两语言 id/变量一致通过。
- 门禁：`cargo fmt --check`、`clippy --workspace --all-targets -D warnings`、`check --workspace --all-targets`、
  `test --workspace --locked`、`scripts/check-size`、`scripts/check-secrets` 全绿；cpui `cargo check -p cpui` 通过。
- 离屏 shot（`tmp/shots/` 不入库）：`w2-settings-light.png`、`w2-settings-dark.png`；
  `w2-large-light.png`、`w2-translation-light.png`、`w2-large-translation-light.png`、`w2-large-both-light.png`。

## 3. 已知差异 / 待目测

1. 滑杆为 cpui 原生样式（6px 轨道 + 16px 圆拇指），无刻度与数值气泡；当前值以右侧文本显示，非可输入数字框。
2. 设置页外观长屏下新增两行使文档组更长；窄窗需要滚动（`ui.scroll()` 已有）。
3. 离屏 `+translation` 切换后会触发 mock 窗口翻译；shot 为切换后早期帧（首块已译、其余「未翻译 · 翻译此段」）。
4. 所有者实机目测重点：字号/行距滑杆拖动是否即时刷新原文与译文（含对照）、值文本是否清晰、四档列宽
   在设置页与「更多」菜单都可用、减少动效无关（滑杆无动画）、中英界面文案换行。
