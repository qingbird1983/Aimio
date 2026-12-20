# Phase-12 W0：覆盖度审计、差异基线与垂直切片探针

- 状态：定稿（2026-12-20，W0 交付记录）
- 日期：2026-12-20
- 关联：[Phase-12 设计稿](00-unified-markdown-base.md) · [Phase-12 合同](../../plans/phase-12-unified-markdown-base.md) ·
  [ADR-0014](../../adr/ADR-0014-unified-markdown-base.md) · [roadmap](../../roadmap/00-roadmap.md)
- 何时读：实现/评审 Phase-12 W1 基座内核与影子对比之前

## 1. 结论（证据分级）

| 项 | 结论 | 证据 |
|---|---|---|
| `RichDoc` 覆盖度审计 | **passed（审计）**：预览所需块/行内/元信息均可由 `RichDoc` 表达或经模型只读辅助解析；无必须改模型形状的阻断缺口 | §2 矩阵；缺口 G1~G9 均有处置 |
| 垂直切片探针 | **passed（单测）**：`md_base/` 切片实现 `RichDoc → LaidDoc`（段落/标题/列表/表格/代码/公式/图片占位/引用/分隔线/HTML·Raw 兜底）+ 几何查询 + 绘制项 + 画布冒烟；7 个单测通过 | `crates/aimio-app/src/md_base/`，`cargo test -p aimio-app --lib md_base` |
| 200KB 性能采样 | **passed（采样，非门禁）**：测试构建下 204,868 B 文档导入 46.7ms + 整篇布局 29.4ms（无缓存/无窗口化/无局部重排） | `md_base::tests::probe_200kb_layout_performance_sample`；W1 需补缓存/窗口化后再与 Phase-11 基线比较 |
| 差异基线采集 | **部分完成（样本级）**：固定混合夹具 1300×820 亮色，记录预览块高度与编辑展示块几何；整篇总高一致（515.05px），逐块/多宽度/亮暗全量 diff 工具留给 W1 影子对比 | `richtext::tests_baseline`；§4 |
| 绘制可视化 | **passed（冒烟）**：自定义 `cpui::App` 经 `paint_doc` 在 320×120 白底画布画出文字墨迹（>100 像素）；未做视觉走查 | `md_base::tests::paint_smoke_renders_items_to_pixels` |
| W0 门禁 | **通过（带 1 项移交）**：接口/命中/绘制/性能可行性成立、覆盖缺口有解；全量多宽度亮暗影子对比工具移交 W1 首批实现（作为 W1 门禁） | 本文件 §5 |

## 2. 覆盖度矩阵（预览能力 → `aimio-richtext` 模型 → 基座 W1 工作）

### 2.1 块级

| 预览能力 | 模型表达（`aimio-richtext`） | 盘点结论 / W1 动作 |
|---|---|---|
| 段落/标题（含首块 H1 页面标题规格） | `Paragraph` / `Heading{level}` + `RichText` | 已覆盖；W1 行内排版需补链接热点/任务删除线等完整样式（探针已有基础基线） |
| 列表/任务/嵌套 | `List{ordered,start}` → `ListItem{checked}` → 子块 | 已覆盖；W1 补嵌套缩进/列表标记图形/任务框可点击与源位置映射；探针为简化版 |
| 引用/Callout（五类头+正文） | `Blockquote{callout:Option<CalloutHead>}` + children（头 raw 保留） | 已覆盖；W1 补 callout 卡片/标题/图标/子块缩进与 G10 嵌套源范围说明 |
| 围栏代码/Mermaid | `CodeBlock{lang}` + `RichText::plain`（Mermaid 为 lang="mermaid"） | 已覆盖；W1 补高亮/行号/标题栏/复制/折行切换/横向滚动与 Mermaid 渲染态 |
| GFM 表格 | `Table{align,header,rows}`（单元格 `RichText`） | 已覆盖；W1 补网格/圆角/宽表横滚/行虚拟化/TSV 复制/对齐；单元格 `<br>` 见 G9 |
| 块公式 | `MathBlock{tex}` | 已覆盖（tex 原文）；W1 接 `preview::math` 渲染态与编辑源码框显示参数；探针仅居中文本盒 |
| 独占图片（含链接包图片、引用式） | `BlockKind::Image{source}`（原始 Markdown）；链接图片/行内图片为 `Paragraph` + `InlineObject::Image/ImageRef` + Link 标记 | 原始信息保留；W1 需统一解析（alt/url/title + 定义表）并识别「段落仅单图/链接图」为读态图片块；W1 接 `md_image` 解码/缓存/lightbox；探针占位 |
| HTML 块（白名单/表格/图片/align 传播） | `HtmlBlock{raw}` 保留原文 | 模型无缺口；**G3**：现 `preview/html` 消费 `aimio_md::Document` AST，W1 需改/包一层从 raw 片段与富模型 runs 渲染并保持对齐传播语义 |
| Frontmatter | `Frontmatter{raw}` | 已覆盖原文；W1 读态折叠摘要/展开键值表 + 编辑态源码框显示参数（现 `md_extra::render_frontmatter` 逻辑迁移） |
| 脚注定义/引用/回链 | `FootnoteDefinition{identifier,label}` + children；`InlineObject::FootnoteRef` | 模型已覆盖；**G2**：编号/回链/跳转索引现有 `preview/footnote.rs` 与 `richtext/display_meta.rs` 两份口径，W1 合并为基座/模型唯一辅助 |
| 引用式链接/图片定义（隐藏块） | `Definition{raw}`；`LinkTarget::Ref`/`ImageRef` 保存标识 | 模型已覆盖；**G1**：定义解析/规范化散在 `md_extra` 与 `display_meta`，W1 提为 `aimio-richtext` 只读辅助（或基座唯一解析器）供链接/图片 URL 解析；定义块不显示不占位 |
| 分隔线 | `ThematicBreak` | 已覆盖；探针有基础行高/线；W1 对齐预览块高/间距 |
| 未知/未建模块 | `Raw{raw}` | 已覆盖（按源码框显示）；不丢内容 |
| 空段落/编辑占位 | `Paragraph` 空 `RichText` | 模型已有编辑期空段语义；读态不显示空段（与现预览对齐），W1 明确映射 |

### 2.2 行内与元信息

| 预览能力 | 模型/来源 | 盘点结论 / W1 动作 |
|---|---|---|
| 粗体/斜体/删除线/高亮/行内代码 | `Marks{bold,italic,delete,highlight,code}` | 已覆盖；探针已排基础样式；W1 对齐预览样式数值 |
| 行内链接/引用链接/自动链接 | `Marks.link: LinkTarget::{Inline,Ref}` | 模型覆盖；Ref 解析走 G1；W1 产 `Item::Link` 热点（探针暂未产出） |
| 行内公式 | `InlineObject::Math(tex)` | 已覆盖；W1 接 `preview::math::inline` 排版与编辑对象几何（探针为文本标签） |
| 行内图片/引用图 | `InlineObject::Image/ImageRef` | 模型覆盖；W1 真实图片内联渲染与属性面板；探针为胶囊标签 |
| 脚注引用上标 | `InlineObject::FootnoteRef` | 模型覆盖；编号走 G2；W1 排上标编号与跳转 |
| 硬换行 | `InlineObject::Break{hard}` | 已覆盖；W1 统一段落/表格单元格 `<br>` 口径（G9） |
| 行内 HTML `<kbd>/<sub>/<sup>` 等 | 以 `InlineObject::RawHtml{raw}` 保留片段；`<strong>/<em>/<del>/<mark>` 导入为 marks | 信息保留；**G5**：W1 将现 `richtext/inline_html.rs` 的标签状态机与预览 HTML 标签处理统一进基座行内排版 |
| 任务完成态（文字色+删除线） | `ListItem.checked` | 已覆盖；W1 通过块环境传播到基座 |
| 脚注编号/回链计数 | 由文档引用/定义顺序计算 | **G2**；模型未存派生编号（派生量不入模型） |
| 引用定义 URL 解析 | `Definition.raw` | **G1**；派生表不入模型 |
| 图片 `title`/alt、文档内链接锚点/相对 md | 链接/图片 title 在 `LinkTarget::Inline.title`；引用式保留标识；图片块 source 保留原文 | **G4**：`image_source_meta` 当前只取 url/alt 未取 title，W1 统一解析保留；锚点/相对文档动作沿用覆盖层（`workspace/links.rs`） |
| HTML `align` 跨顶层块传播 | `HtmlBlock{raw}` 序列 | **G3**；W1 从 raw 重新解析对齐指令，保持现预览语义 |
| 任务框/脚注跳转/链接点击的原文位置 | 统一模型位置 `DocPos{block,path,offset}` | **G7/G10**：顶层块 `source` 为原文绝对范围，嵌套重解析块（如 callout 正文）源范围为子文本相对；基座/覆盖层交互统一用 `DocPos`，旧阅读用原文偏移跳转改为模型位置或块内定位辅助 |

### 2.3 缺口与处置（W1 必办，不改模型形状）

- **G1 定义表**：提供唯一解析（规范化 label → URL/title），供链接/图片/引用图共用；消除 `preview/md_extra` 与 `richtext/display_meta` 两份实现。
- **G2 脚注索引**：提供唯一索引（编号按引用首次出现顺序、未引用定义按文档序续号、回链计数与引用目标位置），供阅读/翻译/编辑共用；`preview/footnote.rs` 与 `richtext/display_meta.rs` 两份实现合并。
- **G3 HTML 渲染适配**：把 `preview/html/*` 的输入从 `aimio_md::Document` 改为统一块视图/raw 片段（`HtmlBlock.raw`、`InlineObject::RawHtml` 序列）；`align` 传播、HTML 表格单元格图片/宽度、`<kbd>/<sub>/<sup>` 语义保留；W1 用现有 HTML 样张回归。
- **G4 图片块解析**：`BlockKind::Image.source` 与段落内单图/链接图统一解析 alt/url/title/引用定义；读态识别为块级图片；接图片解码/缓存/lightbox/GIF/远程。
- **G5 行内 HTML 状态机**：合并 `richtext/inline_html.rs` 与预览 `md_inline` 中标签处理进基座行内排版（`<kbd>/<sub>/<sup>` 样式）。
- **G6 Frontmatter 渲染**：读态折叠摘要 + 展开键值表（沿用预览）、编辑态源码框显示参数；原 `render_frontmatter` 的 `ui.local_mut` 折叠状态改由覆盖层状态提供。
- **G7 任务勾选定位**：统一用模型路径 + 顶层块源范围定位 `[ ]`；W1 先保证基座/编辑交互走模型事务；阅读任务框写回原文的偏移换算由覆盖层通过 `aimio-richtext` 源区间补丁或模型辅助完成。
- **G8 Callout 子块源范围**：嵌套正文源范围相对重解析文本（非原文绝对）；`DocPos` 定位与保存/往返仍由现有富模型保证；依赖原文绝对偏移的旧阅读跳转在 W1 改用模型位置。
- **G9 表格单元格 `<br>`**：模型支持 `Break`；预览当前渲染为空格（Phase-11 已知边界），编辑页为硬换行。**W1 已定稿：所有者确认采用硬换行**，预览与已知边界测试已同步（见 [w1-kernel.md](w1-kernel.md) §4）。

结论：无模型结构阻断；W1 需新增 `aimio-richtext` 只读辅助（定义表、脚注索引、图片源解析，如放模型层）或放 `md_base` 但输入只读 `RichDoc`（不另读 AST）。禁止在基座排版层直接读 `aimio-md` AST。

## 3. 垂直切片探针（W0 已落地代码）

- 代码：`crates/aimio-app/src/md_base/`
  - `types.rs`：`DisplayKey`/`DisplayOptions`/`MarkVisibility`/`Item`/`ModelMap`/`Span`/`LaidLine`/`LaidBlock`/`LaidDoc`/`Hit`（切片版契约）。
  - `inline.rs`：唯一行内排版切片（富文本 runs/对象标签/样式/折行 `wrap_styled`/行盒/命中/模型映射）。
  - `layout.rs`：`RichDoc → LaidDoc` 整页方框流切片；块间距、行盒、块高变化、表格权重列宽/横向滚动标记。
  - `query.rs`：`hit_test` / `caret_rect` / `selection_rects`（块内/跨行切片）。
  - `paint.rs`：`paint_doc` 可见块裁剪与绘制项绘制（Text/Fill）。
  - `tests.rs`：7 测（块高变化下移；命中/光标映射；表格路径与宽表滚动；跨行选区；显示参数入键；绘制冒烟；200KB 采样）。
- 探针有意简化（W1 补齐，不计交付完成）：图片为占位框（不解码）、公式为居中文本盒（无 TeX 布局）、代码无高亮/行号/复制/横滚、列表标记与任务框简化、无链接热点/脚注/书签锚点、不实现标记显隐排版分支（仅 `DisplayKey` 入键）、无块级缓存/局部重排/离屏降级/窗口化。
- 200KB 采样（测试构建 `cargo test`，204,868 B，`layout_doc` 全篇一次 + `import`）：`import=46.7ms`、`layout=29.4ms`（多次运行 45.8~46.7 / 28.8~29.4ms）。说明：探针无缓存/无窗口化/无局部重排，绝对值不可直接对比 Phase-11（200KB steady p95 1.56ms）；W1 必须落块级缓存 + 局部重排 + 离屏降级后再比门禁。

## 4. 差异基线（W0 样本）

- 采集入口：`crates/aimio-app/src/richtext/tests_baseline.rs::baseline_preview_vs_edit_block_geometry_sample`（仅测试；`preview::md_window::BlockWindow::measured_heights()` 为 `#[cfg(test)]` 访问器）。夹具 `MIXED`：H1、段落（粗体/行内代码/链接）、H2、3 项嵌套列表、2×2 表格、rust 代码块；窗口 1300×820 亮色。
- 预览测得顶层块高度（含块间距）：`[55.25, 48.0, 52.8, 102.0, 107.0, 150.0]`，合计 **515.05**。
- 编辑页：`content_h=703.05`，扣除 `page.top=48` 与 `page.bottom=140` 后正文占高 **515.05**，整篇总量一致；编辑展示块为 11 项（H1 55.25、段落 26、H2 30.8、列表 3×26 含 8px 项距、表格 2 行×42、代码 128）。
- 局限（如实登记）：预览的 `BlockWindow` 高度是「块 + 间距」聚合值（列表/表格/代码各记一个顶层高度），编辑页按展示叶记录；本样本只能证明整篇总高一致，不能证明每个块内部行盒/基线/折行与像素零差异。**全量多宽度/亮暗/逐块矩形/行盒 diff 工具移交 W1 影子对比首批实现**（作为 W1 门禁；输出逐块几何差清单与截图对比，不再靠抽样断言）。
- 已知两套口径的高风险块（W1 影子对比重点）：表格单元格行盒/垂直居中/列宽；代码卡标题栏/行号/内容宽度；callout 卡片内边距与子块；列表嵌套/任务框；脚注上标/回链；HTML 块/行内标签；图片圆角/尺寸/题注；公式/Mermaid 渲染尺寸。

## 5. W0 门禁与移交 W1

- W0 门禁结论：**接口/几何/命中/绘制/性能可行性成立；覆盖缺口均有模型/辅助层解法 → 进入 W1**。
- 移交 W1 首批：
  1. 全量影子对比工具（多宽度×亮/暗；逐块高度/行盒/绘制项；旧预览 vs 新基座并行）与基线清单；
  2. 基座块级缓存/局部重排/离屏降级/窗口化（200KB/1MB 对齐 Phase-11 门禁）；
  3. G1~G8 辅助与渲染环节迁入（定义/脚注/HTML/图片/行内 HTML/frontmatter/任务定位）；G9 `<br>` 口径在 W1 定稿（需所有者确认时先问再改）；
  4. 基座内补全 `Item` 完整变体（Corners/Image/Spot/Check/Code/Table/Path/Polygon 等按实际需要）、链接热点、锚点、标记显隐排版分支（默认隐藏 + 全局显示）。
