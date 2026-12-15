# Phase-6 W1 设计 / 实施稿：ArcMD 排版精修落地

- 状态：实现完成（2026-12-16），待所有者实机目测验收（standards/10）
- 日期：2026-12-16
- 关联：[W0 设计稿](00-w0-foundation.md) · [Phase-6 合同](../../plans/phase-6-markdown-polish.md) · [ADR-0007](../../adr/ADR-0007-cpui-dependency-for-remote.md) · [visual-baseline](../../ui/visual-baseline.md)
- 何时读：改阅读区视觉/排版、代码卡、表格、图片、公式样式前；Phase-6 W1 验收时

## 1. 落地对照（W0 设计稿 §2）

| 项 | 落位 |
|---|---|
| 字号/行距偏好推导 | `preview/typography.rs`：`TYPOGRAPHY` 基线改为 ArcMD 纸面（标题 400 / 粗体 600 / 表头 500、H4 行高 25.2、页尾 140、列表项距 8、代码卡规格、公式 19.36 / 17.6 / pad 18、图片最大宽 = 列宽）；`from_reading` 继续按 `z` 缩放并固定页面框 |
| 阅读区色板 | `document_theme.rs`： Palette 全部按 0xRRGGBBAA（ArcMD 派生色：正文/说明/标记/链接/边框/引用线/分隔线/占位/任务/图片阴影/代码填充·边框·文字/行内码/表格线·表头/代码卡 chrome）；语法高亮、Mermaid 配色、`==高亮==` 底色保留 |
| 行内 | `md_inline.rs`：粗体 600；链接用文档 `link` 色（悬停仍下划线）；`==高亮==` 圆角 2；行内码 0.875em + `InlineFill/InlineText` + 圆角 4 + pad 4；`ReadingStyle.strike` 供已完成任务 |
| 标题/引用/列表/分隔线 | `md_view.rs`：标题字重 400；引用文字装饰色 `Caption`、竖线圆角；已完成任务 `task_done` 色 + 删除线；分隔线块高 25z + 居中 1px 线；块间距特例：表格上下 22z、独立图片块上 16z/下 18z |
| 代码块 | `code.rs` 重写渲染：满列宽圆角 12z 卡片 + 阴影；卡头高 36z（底色 `HeaderFill` + 1px 分隔线 + 内缘高光线）；语言 pill（常显）与复制/折行 pill（Button 语义，ArcMD 样式覆写；复制 1500ms 成功态，折行不折行态常显 active 色，否则悬停显现）；代码区起卡顶 48z（36+12）、左 56z、右 18z、底 14z；行号右对齐锚点 38z、`LineNumber` 色、tnum、≥2 行显示；纯文本 token 用 `code_text`；回退卡片按 raw 口径（圆角 8 / 左右 20 / 上下 16 / 无卡头） |
| 表格 | `table.rs`：表头底 `table_header`、线 `table_line`（外框/行线/列竖线），表头字重 500（`md_inline::render_cell_runs`），无斑马纹；**自研智能列宽不变** |
| 图片 | `md_image/`：最大宽 = 正文列宽（只缩小不放大）；位图/矢量圆角 8 + 阴影 + 说明色；题注用正文规格（随 z）+ 图注居中、图注距图 8；占位圆角 8 虚线边框 |
| 公式 / Mermaid | 公式块 19.36z + 上下 18z、行内 1.1×（自绘加粗同步 600）；Mermaid 静态态上下 18z 留白（配色不变） |
| 配置 / 译文预览 | W0 已接线；W1 的视觉改动经同一 `ReadingStyle` 同步到原文/译文/对照 |

## 2. cpui 本地补丁（已登记 ADR-0007）

- `rich.rs` / `ui/rich_text.rs`：run 级 `font_scale` / `baseline_shift` / `bg_radius` / `pad_x` / `border`，
  `look()` 与 `paint` 解析并绘制；新增 cpui 单测 `local_patch_run_overrides_reach_the_look`（7 passed）。
- `ui/button.rs`：`Button` 增加 `text_color` / `fills` / `corner_radius` / `pad_x` / `control_height` /
  `font_size` 覆写，供代码卡 pill 使用并保留 Role::Button 与键盘可达性。

## 3. 与设计稿的已知差异 / 待目测项

1. 代码卡复制 pill 的 **180ms 0.08 缩放脉冲** 未实现：仅文字/颜色切换 + 1500ms 保持（cpui Button 无缩放动画接口；`reduce_motion` 无需处理）。
2. 代码卡 hover 边框为即时切换颜色（无淡入过渡动画）。
3. 引用竖线高度随内容撑满（未做 ArcMD 底部 `−8z` 裁短）；圆角与说明色已生效。
4. `kbd` 键帽、`sub`/`sup` 基线偏移的视觉在 W4 接入（cpui patch 已备好）；`<table>` / Callout / 任务勾选交互等同合同后续 W。
5. 图片圆角/阴影依赖容器 `rounded + overflow_hidden + shadow`，需所有者实机确认视觉（自动化图片/lightbox 测试通过）。

## 4. 自验记录（2026-12-16）

- 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `cargo check --workspace --all-targets`、`cargo test --workspace --locked`（全绿）、
  `cpui` lib 测试 171+7 项全过（含新增 run 样式单测）。
- 性能：`cargo run -q --release -p aimio-app --example perf -- tmp/samples/long.md`：
  document steady p50 1.3 / p95 1.9 / max 2.0 ms；preview steady p50 1.3 / p95 1.4 / max 1.5 ms（预算 16.7ms，PASS）。
- 离屏 shot 基准（`tmp/shots/` 不入库）：`w1-preview-light.png`、`w1-preview-dark.png`、
  `w1-translation-light.png`（译文预览同源排版）。
- 更新测试：`code_block.rs`（pill 悬停显现/不折行激活常显/复制 1500ms/Button 语义）、
  `w5_table_lightbox.rs`（ArcMD 表头/表格线像素色）、`document_theme` / `typography` 单测。

## 5. 验收缺口

- 所有者实机目测（standards/10）：重点看 ArcMD 纸面观感（标题/粗体字重、引用/列表、表格线、图片圆角与题注、代码卡卡头/缩进/pill/行号、公式尺寸、分隔线与页尾留白）与译文预览一致性。
- 目测通过后勾选合同 A3；若对差异项（复制脉冲/引用线裁短等）有要求再排入 W1 返工或登记 backlog。
