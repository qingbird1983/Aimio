# Phase-3 W5 设计稿：表格自研布局 + 图片 lightbox

- 状态：实现完成（待所有者实机目测）
- 日期：2026-12-15
- 关联：[Phase-3 合同](../../plans/phase-3-markdown-upgrade.md) · [W0 设计稿](00-w0-foundation.md) · [W4 设计稿](04-w4-html-footnotes-highlight.md) · [ADR-0004](../../adr/ADR-0004-self-built-markdown-upgrade.md) · [02-app-modules](../../../architecture/02-app-modules.md) · [standards/10](../../standards/10-ui-delivery.md)
- 何时读：维护表格渲染/列宽/宽表滚动，或图片 lightbox 交互前

## 1. 范围与不变式

合同 W5：① 表格单元格行内富文本（粗/斜/删/码/链接）、列宽按内容比例 + GFM 对齐、宽表容器
横向滚动不压缩裁切、表头底色/圆角与间距按 W0 规格表；② 图片遮罩层 lightbox：点击块级图片
（本地/SVG/远程）打开全窗遮罩居中，Esc / 点遮罩 / 关闭按钮退出，滚轮 + 按钮 1x~3x 缩放，
放大后拖动平移，不新开窗口。

不变式：

- 不新增 crate、不改配置 schema；`aimio-md` 不改（`Table/TableRow/TableCell/Align` 已具备）。
- 表格仍是翻译的整表单元（`split_units` 零改动）；既有 W0~W4 渲染零回归。
- 颜色/尺寸只走 `document_theme`（`TableSpec`/`DocumentColors`）；lightbox 遮罩用固定深底 token
  （亮暗一致）。
- 网络红线不变；远程图片仍走 `aimio-update` 缓存；lightbox 只显示已解码的 `ImageContent`。

## 2. 表格自研布局（`preview/table.rs`）

- 入口 `render(ui, doc, node, colors, links, footnotes)`，`md_view` 调用取代
  `md_extra::render_table`；`md_extra.rs` 只留 frontmatter 与系统浏览器打开。
- 数据：`TableRow` / `TableCell` 直接借用 AST 子节点；第一行为表头；列数取最大列数，
  `align` 数组补齐 `Align::None`（按 Left）。
- **测量与列宽**（纯函数 `layout_widths(natural: &[f32], available: f32) -> (Vec<f32>, bool)`）：
  - 逐格文本宽用 `FontSystem::measure(Font::ui(table.size)`（表头 bold）测 `plain_text`；
    列自然宽 = `max(每行格宽 + pad_x*2).clamp(min_col_width, max_col_width)`；
    `min_col_width = 64`、`max_col_width = 360`（超长格在列内折行）。
  - `sum <= available`（`available = ui.available_width().max(1)`）：按自然宽比例铺满
    `w_i = natural_i * available / sum`（列宽不小于内容自然宽）。
  - `sum > available`：列宽保持自然宽 `w_i = natural_i`，总宽 `sum`，返回 `scroll = true`；
    不压缩、不裁切。
- **布局与样式**（`TableSpec` 新增 `radius = 8`、`border = 1`、`min_col_width = 64`、
  `max_col_width = 360`；沿用 `size 14 / line_height 22 / pad_x 14 / pad_y 7 /
  min_row_height 42 / row_extra 4`）：
  - 宽表：`ui.scroll().flex_row().w_fill()`（横向滚动，高度随内容）包
    `ui.column().w(total)`；窄表直接 `ui.column().w(total)`。
  - 外框：`rounded(radius).border(border, colors.border)`（不设 `overflow_hidden`，避免 cpui
    主轴 clip 高度塌缩）；表头行 `bg(colors.code_bg).rounded_t(radius)` + 表头下 1px
    `colors.border` 分隔线；数据行间 1px `colors.border` 分隔线；整表 `w_fill` 居中列宽。
  - 单元格：`ui.column().w(col_w).px(pad_x).py(pad_y)`；每行 `.min_h(min_row_height)`（单行
    行高 42，多行随内容变高）；单元格内 `rich_text` `.w_fill().line_height(table.line_height)
    .text_size(table.size).text_align(列对齐)`。
  - 富文本：`md_inline` 新增 `render_cell_runs(t, doc, cell, colors, bold, footnotes)`（表头
    bold=true，数据格 false；沿用 Highlight/链接/脚注/强调映射）；`selectable().clicked_key()`
    → `click_link`（普通链接开浏览器、脚注跳转等）。
  - 已知限制：单元格内行内公式走 `md_inline` 现状（code 文本回退），不做自绘混排；HTML
    `<table>` 仍按块内文本/图片流渲染，不解析为 GFM 表格。

## 3. 图片 lightbox（`preview/lightbox.rs`）

- **状态**（`App.lightbox: Lightbox`，`Default`）：
  `open: Option<Item>`；`Item { content: ImageContent, alt: String, zoom: f32, pan: (f32, f32),
  drag: Option<((f32, f32), (f32, f32))> }`（`drag` = 按下 pointer 与起始 pan）。
  API：`open`（重置 zoom=1 / pan=0 / drag=None）、`close`、`is_open`；纯逻辑单测覆盖
  `set_zoom`（clamp 1.0..=3.0，zoom==1 时 pan 归零）与 `pan_clamped`（超出视口的平移上限）。
- **打开**：`md_image::draw_content` 增加 `lightbox: &mut Lightbox` 参数，位图 `ui.image` 与
  SVG `ui.canvas` 的 response `clicked()` 时 `lightbox.open(content.clone(), alt)`；本地/data/
  SVG/GIF/远程 Ready 同走 `draw_content`（HTML `<img>`/`<picture>` 也可点）；加载中/失败占位
  不可点。`CodeCtx` 新增 `lightbox: &'a mut Lightbox`，`panes.rs` / `translate_view.rs`
  take/restore `app.lightbox`。
- **渲染与关闭**：`title_bar::root` 之后由 `App::ui` 调 `lightbox::render(self, ui)`（最顶层，
  盖过页面与悬浮层）；lightbox 打开时跳过 `shortcuts::handle_actions`（防快捷键穿透）；
  `document::switch_to` / `clear_document` 关闭 lightbox。
  - 遮罩：`Color::hex(0x000000).alpha(0.78)`，全窗 `absolute().left(0).top(0).w(ww).h(wh)`；
    根容器 `children_with_response` 点击（落在遮罩而非图片/按钮）→ 关闭。
  - `render` 开头 `ui.take_key(Key::Escape)` → 关闭并返回；关闭按钮（右上 36×36 圆形）→ 关闭。
- **绘制**：基准适配 `base = min((ww-2*48)/img_w, (wh-2*48)/img_h, 1.0)`，实际缩放
  `scale = base * zoom`；`draw_w = img_w*scale`、`draw_h = img_h*scale`；位置
  `left = (ww-draw_w)/2 + pan.x`、`top = (wh-draw_h)/2 + pan.y`。
  - 位图：`ui.image(&bitmap).size(draw_w, draw_h).alt(alt)`；SVG：
    `ui.canvas(draw_w, draw_h).aria_label(alt).paint(|p| svg::paint(p, &doc, (0,0), scale, &system))`。
  - 图片外层 `ui.column().absolute().left(left).top(top).w(draw_w).h(draw_h)
    .children_with_response(...)` 作拖动热区。
- **缩放**：初始 1.0；按钮 `−` / `+` 步进 0.25；滚轮 `zoom *= (-ui.input().scroll * 0.002).exp()`
  再 clamp 1.0..=3.0；控制条显示 `{:.0}%` 文本，`1x` 重置按钮回 1.0 并清零 pan。
- **平移**：图片热区 `response.pressed()` 且按下时记录 pointer 与起始 pan；`ui.input().down`
  时 `pan = start_pan + (pointer - start_pointer)`；松开清 drag；`max_pan = ((draw_w-ww)/2,
  (draw_h-wh)/2)` 各收 `>=0`，pan clamp 到 `[-max_pan, max_pan]`（未放大或图小于窗口时 pan=0）。
- **按钮样式**：半透明深色遮罩上固定白字/白图标；按钮盒 36×36（关闭）/ 32×32（缩放/重置）
  圆形底 `#ffffff` α0.12（hover α0.24，上一帧 `ui.local_mut` 记忆，同 `control_button`）；
  底部居中控制条 `rounded(18).bg(#ffffff α0.12)` 内：`−`、百分比文本（13px 白，宽 56 居中）、
  `+`、`1x`，gap 4、px 8、py 6；提示文案 i18n 新增 `LightboxClose` / `LightboxZoomIn` /
  `LightboxZoomOut` / `LightboxZoomReset`（zh/en，`ui.tooltip`）。

## 4. 文件结构

| 文件 | 变更 |
|---|---|
| `preview/table.rs` | 新增：自研表格布局（`layout_widths` 纯函数 + 富文本单元格/表头样式/宽表横向滚动） |
| `preview/lightbox.rs` | 新增：`Lightbox` 状态、纯逻辑 zoom/pan clamp、遮罩层渲染与交互 |
| `preview/md_extra.rs` | 移除 `render_table`（迁 `table.rs`） |
| `preview/md_inline.rs` | 新增 `render_cell_runs`（单元格富文本，可选 bold 表头） |
| `preview/md_image/mod.rs` + `remote.rs` | `draw_content` 等加 `lightbox` 参数，位图/SVG 点击打开 lightbox |
| `preview/code.rs` | `CodeCtx` 加 `lightbox: &'a mut Lightbox` |
| `preview/md_view.rs` / `html/mod.rs` | 表格调用 `table::render`；图片调用传 lightbox |
| `preview/document_theme.rs` | `TableSpec` 增 `radius/border/min_col_width/max_col_width` |
| `preview/md_window.rs` | 表格估算沿用规格表（仅注释/数值核对） |
| `workspace/panes.rs` / `translate/translate_view.rs` | take/restore `app.lightbox` 并传入 `CodeCtx` |
| `app.rs` / `workspace/document.rs` | `App.lightbox` 字段与渲染入口/快捷键门控；切换/清文档关闭 |
| `aimio-i18n`（lib/zh/en） | 4 个 lightbox 提示 key |
| `xtask/src/main.rs` | 样本表格加富文本单元格（粗/斜/删/码/链接）；宽表保持 |

## 5. 测试与验证

- 单测：`table::layout_widths`（窄表按比例铺满、宽表自然宽不压缩、min/max clamp、空）；
  `TableSpec` 新字段；`lightbox` zoom clamp/pan clamp/reset。
- 集成布局测试 `tests/w5_table_lightbox.rs`：富文本单元格跑通（Label 文本含粗/斜/删/码/链接
  文本）；GFM 对齐（居中/右对齐墨迹或元素位置）；表头底色像素；宽表横向滚动（滚动前后最右列
  位置）；lightbox 点击本地 SVG 图片打开（遮罩 + 控制条 "100%"）、按钮/滚轮缩放百分比变化、
  放大后拖动图片位置变化、Esc 关闭、点遮罩关闭、关闭按钮关闭。
- shot：`tmp/shots/w5-table-{light,dark}.png`、`tmp/shots/w5-lightbox.png`。
- perf `long.md` 对比 W4 基线（preview steady p50 1.2 / p95 1.7 / max 1.8ms）。
- 门禁：fmt / clippy / check / test workspace / check-size / check-secrets；所有者实机目测。

## 6. 实现与验收记录

- [x] 实现 + 自动化测试：lib 145 例（新增 `table::layout_widths` 3、`lightbox` zoom/pan/fit 3、
  `TableSpec` 新字段断言）；集成 `tests/w5_table_lightbox.rs` 2 例（表格富文本/链接角色/GFM
  对齐墨迹/表头底色像素/宽表横向滚动；lightbox 点击打开、遮罩压暗、1x 居中、按钮 ±25%、
  滚轮到 300%、拖动平移 (+48,+36)、Esc/点遮罩/关闭按钮退出）；全 workspace 测试通过。
- [x] shot：`tmp/shots/w5-table-{light,dark}.png`（富文本表格 + 宽表横向滚动 + 图片）、
  `tmp/shots/w5-lightbox.png`（点击图片打开遮罩层，控制条 100%）。
- [x] perf：`long.md` preview open 13.7ms；steady p50 1.3 / p95 1.4 / max 1.6ms PASS
  （W4 基线 open 18.6ms / p50 1.2 / p95 1.7 / max 1.8ms）。
- [x] 门禁：fmt / clippy（`--workspace --all-targets --locked -D warnings`）/ check / test
  workspace / check-size / check-secrets 全绿（check-size 仅既有 briefs/tmp 提醒）。
- [ ] 所有者实机目测（待验收）
- 证据分级：自动化测试 passed；perf passed；shot 已生成；所有者实机目测 not run（待所有者）。
- 已知限制：单元格内行内公式走文本回退（不自绘混排）；HTML `<table>` 仍按块内文本/图片流渲染；
  超大表格未做行虚拟化（整表声明，常规规模表格无碍）。
