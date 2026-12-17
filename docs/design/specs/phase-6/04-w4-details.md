# Phase-6 W4 设计 / 实施稿：细节补齐与提示块

- 状态：已验收（2026-12-16 所有者实机验收通过）
- 日期：2026-12-16
- 关联：[W0 设计稿](00-w0-foundation.md) · [W3 实施稿](03-w3-interactions.md) · [Phase-6 合同](../../plans/phase-6-markdown-polish.md) · [visual-baseline](../../ui/visual-baseline.md)
- 何时读：改脚注、HTML 片段/对齐/表格、kbd/上下标、公式选区、表格公式/虚拟化、Callout 前

## 1. 落地对照

### ① 脚注（`preview/footnote.rs` + `md_view` 脚注 URL 最小接线）

- `FootnoteIndex`：每条脚注记录**全部引用顶层块索引**（`ref_blocks: Vec<usize>`，按出现顺序，同块多次引用也保留）；`ref_block(number, index)` 按引用序号查块；`definition_info` 返回 `(编号, 引用次数)`。
- 定义渲染：`render_definition(ui, base, doc, node, colors, links, code)` 左侧 36z 标记列（2026-12-17 Q-150 按 ArcMD 改为编号 + 每个引用的 `↩` 回链链接色 12z，与正文首行同行），定义内子块在其右侧逐个经 `md_view::render_block` 递归（多段落、列表、引用、代码块完整块级渲染）。
- 回链 URL：`aimio://footnote/ref/<number>/<index>` → `LinkClick::FootnoteRef { number, index }` → `OutlineMap.link_jump = footnotes.ref_block(number, index)`；正文引用仍 `aimio://footnote/def/<number>`。
- 单测/布局测试：`footnote.rs` 多引用记录；`tests/w4_content.rs` 定义多段落+列表分块排列、两处引用各自回链跳回对应引用块。

### ② HTML（`preview/html/` + `md_inline` + `md_view`）

- **`align` 跨顶层块传播**（`html/align.rs`）：`track_align(value, stack)` 扫描顶层 `Html` 块中的块级标签开闭（div/p/center/section/article/main/header/footer/aside/nav/figure/blockquote/details），`align` 属性 / `text-align` / `<center>` 入栈，匹配闭合标签出栈；`md_view` 在 `render_document`（含窗口前未渲染 Html 块预扫）与 `render_markdown` 中维护栈并把当前对齐写入 `ReadingStyle.block_align`（新增字段，默认 Start），段落/标题 rich_text 用 `.w_fill().text_align(block_align)` 生效（P-019 对齐需撑满宽）。闭合边界明确：`</div>` 后恢复外层对齐。
- **HTML `<table>`**（`html/build.rs`）：`Block::Table(HtmlTable { rows: Vec<HtmlTableRow { header, cells: Vec<HtmlTableCell { pieces, align }> }> })`；`<thead>` 内整行或整行均 `<th>` 视为表头；不处理 colspan/rowspan；单元格内递归收集富文本 pieces（段落/列表文本、图片 alt 降级文字）；`html::render_html_table` 复用 `table::layout_widths/total_width` 与同一套表格视觉 token（`TableSpec` 字号/行高/padding/圆角、表头底色、行/列/外框线、≤5 列铺满、>5 列横滚）。
- **`kbd` 键帽**：`md_inline` 行内 HTML 状态机 `HtmlState` 识别跨兄弟节点的 `<kbd>`/`<sub>`/`<sup>` 开闭标签；`Inline` 增 `kbd/sub/sup`。kbd run：`0.84em`、字重 500、`InlineText` 色、面 `code_header_fill`、1px `code_border`、圆角 4.5、左右 pad 3.5（ArcMD 三层键帽的底影/外扩以 cpui 现有 run 能力近似）。HTML 块内（`build.rs` Piece + `html::push_piece`）同样支持 kbd/sub/sup。
- **`<sub>` / `<sup>`**：`0.72em`；sub `baseline_shift(+0.18)`（基线下移 0.18em）、sup `baseline_shift(-0.35)`（上移 0.35em），行高不撑开。
- 布局测试：`tests/w4_callout.rs`（align 跨块居中/闭合复位、HTML 表格渲染与表头底色、行内 kbd/sub/sup 无原始标签泄漏+KBD 面像素）。

### ③ 表格单元格行内公式混排 + 超大表虚拟化（`preview/table.rs` + `math/inline*.rs`）

- **单元格行内公式混排**：表格单元格含行内公式时走自绘混排入口（复用行内排版器），字号/行高取
  `colors.typo.table`、表头字重 500、可用宽 = 列宽 − 左右 padding、GFM 对齐落到每行 x 偏移；公式行高按
  实测 `MathBox` 上下沿撑开；单元格 `overflow_hidden` 包裹避免超宽公式/长文本溢出（其自适应尺寸由行宽
  约束，不走位图路径）。普通富文本单元格路径不变。数学单元格内暂不处理链接点击（按合同允许）。
- **大表行虚拟化**：行数 ≥120 时按阅读视口 + 240px overscan 只声明可见数据行，表头恒渲染，上下用占位高度
  维持总滚动高度；`TableSession` 缓存内容坐标 `content_top`，`panes` 每帧写入阅读滚动视口（`md_view::
  render_markdown` 清理视口回退全量）；复制按钮/TSV 仍基于全表。小表全量渲染。
- 测试：`table_tests.rs`（拆出的表格单测，含公式单元格与虚拟化行数断言）、`preview::table` 7 passed。

### ④ 含行内公式段落自绘选区 + 复制（`preview/math/inline*.rs`）

- `inline_source.rs`：AST → 显示 token 与逐字符原文偏移映射（公式/行内代码为不可分割单元）；原段落
  `doc.source()` 保留 `$...$`、强调等原写法。
- `inline_layout.rs`：折行/对齐/公式实测行高/绘制/选区高亮；`inline_select.rs`：选区状态与命中（按下、
  拖动、释放保留选区，点选清空，支持跨文本 segment）。
- `inline.rs`：段落入口挂自绘选区；`canvas.keys([Key::Copy, Key::SelectAll])` 处理 Ctrl/Cmd+C 与 Ctrl+A，
  通过 `ui.copy_text` 把选区内原文写入剪贴板（公式保留 `$...$` 原写法）；选区底色取 `theme.selection`，
  不受 `reduce_motion` 影响；表格单元格入口共用排版器。
- 测试：`inline_tests.rs`（对齐、选区复制原文含 `$...$`、`reduce_motion` 交互）——`preview::math` 22 passed。

### ⑤ GitHub Callout（`preview/callout.rs` + `document_theme` + `md_extra`）

- 语法：`> [!NOTE]` / `[!TIP]` / `[!IMPORTANT]` / `[!WARNING]` / `[!CAUTION]`（大小写不敏感），可带自定义标题（`[!TYPE] 标题`）与内部 Markdown 子块；从引用原文剥离 `>` 前缀，首行解析标记与标题，其余正文按 Markdown 重新解析后复用 `md_view::render_block` 递归渲染（支持段落/列表/代码/嵌套引用等）。
- 几何：满列宽卡片、圆角 8z、1px 边框 `Tone.Border`、底 `Tone.Fill`、左右上下 16z padding；图标盒 24z（18z 线性图标）与内容间距 8z（内容左起 16+24+8=48z，与 ArcMD 设计稿一致）；标题正文规格 + 字重 600 + tone 墨色；块间距上 16z / 下 24z（16z+8z，`md_extra::block_spacing`）。
- 色调（`document_theme::callout_tone`，亮/暗各五组，取自 W0 设计稿 §2.10）：NOTE blue / TIP green / IMPORTANT purple / WARNING yellow / CAUTION red；图标 Info / Lightbulb / Alert / Warning / Stop。
- 文案：默认标题 `preview-callout-{note,tip,important,warning,caution}`（中英 `.ftl`）。
- 测试：`tests/w4_callout.rs` 五调默认/自定义标题、子列表、五种底色像素、不显示 `[!NOTE]` 标记。

## 2. 自验记录（2026-12-16）

- `cargo test -p aimio-app --lib preview::footnote`：3 passed；`--test w4_content`：5 passed。
- `cargo test -p aimio-app --test w4_callout`：4 passed（Callout/align/HTML table/inline kbd-sub-sup）。
- 全 workspace 测试、`cargo fmt --check`、`clippy --workspace --all-targets -D warnings`、`scripts/check-size`、`scripts/check-secrets` 通过（合并后复跑）。
- 样本：`xtask/src/sample.rs` 增补多段/列表脚注、HTML `<table>` 与三种 Mermaid 新图；`cargo run -p xtask -- samples` 重新生成 `tmp/samples/`；shot `tmp/shots/final-sample-*.png`（W4 Callout 五调/图片/GIF 可见）。

## 3. 已知限制 / 待目测

1. 脚注 `↩` 回链置于定义末尾独立行（便于多引用逐条点击），不内嵌最后一段段尾。
2. HTML 表格不处理 colspan/rowspan、表头多行样式只区分行底色；HTML 表格不做 TSV 复制按钮（GFM 表格有）。
3. kbd 键帽用现有 run 能力近似（有面色/边框/圆角/pad，无三层底影与左右外扩 3.5 之外的额外处理）。
4. 对齐传播只对段落/标题等富文本块生效（列表/表格/公式块保持自身对齐）。
5. Callout 正文经重新 Markdown 解析渲染，内部任务框点击不会回写原文；自定义标题支持与类型同行的剩余文本。
6. 公式选区：选中强调/链接内部部分文本时复制显示文本对应的源字符；整段全选/全段拖选才包含全部 Markdown 标记；选区交互以鼠标拖选与 Ctrl/Cmd+C/Ctrl+A 为主。
7. 表格虚拟化：离屏行高按 `plain_text` 字宽估算，复杂换行富单元格进入视口时可能与估算有少量高度差（进入视口后实测回填）；小表（<120 行）仍全量渲染。
8. 所有者实机目测重点：Callout 五调观感/图标/间距、脚注多段与多回链、HTML 对齐与表格、kbd/上下标、公式选区交互与复制、表格公式与滚动性能。
