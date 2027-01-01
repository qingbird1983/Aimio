# Phase-30 设计稿 00：Markdown 笔记方言与 CJK 定界符

- 状态：定稿（2027-01-01 grilling 共识）
- 日期：2027-01-01
- 关联：[Phase-30 方案](../../plans/phase-30-markdown-dialects.md) · [调研 44](../../research/44-syntax-coverage-inventory.md) · [语法覆盖矩阵](../phase-12/02-syntax-coverage-matrix.md) · [ADR-0015](../../adr/ADR-0015-independent-markdown-core.md) · [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md) · [ADR-0026](../../adr/ADR-0026-source-text-single-truth.md) · [standards/11](../../standards/11-backend-first.md)
- 何时读：实现/验收 Phase-30 任何一个方言语法（WikiLink / 图片嵌入 / 行内标签 / `[TOC]` / CJK 定界符）之前

## 0. 现状实测（2027-01-01，`aimio-core export --to html` 探针）

| 语法 | 实测 | 结论 |
|---|---|---|
| A2 `**《女人啊》**MV` | `<strong>《女人啊》</strong>MV` | Q-241 F2 已落地（`parse/dialect.rs::split_dialect`），本轮不重做 |
| A3 `**（括号边界）** 与全角方括号包裹的另一组粗体` | 原标准单个 `<strong>` 包住全部；现解析为两组独立 `<strong>` + 中间「与」普通文本 | 缺口已补：M5 `parse/cjk_emphasis.rs` 跨组/悬空链重切 |
| B7 `H~2~O mc^2^` | `H<sub>2</sub>O mc<sup>2</sup>` | Q-241 F1 已落地（`~x~`/`^x^`），backlog 原条目过时，已更正 |
| B2 `[TOC]`、B4 `[[…]]`、B5 `![[…]]`、B6 `#标签` | 全部字面输出 | 本轮实现 |

> 调研 44 是 Q-240 开工前的盘点：B7 与 A2 已在 Q-241 完成，backlog 原「笔记方言批 B2~B8」「CJK 待裁决」已按本设计更新。

## 1. 原则与后端归属

1. **先归一，再渲染**（矩阵 §1）：方言写法在 parse/L1 归一为语义节点/属性；L2/L3/L4 不识别方言字符串。
2. **先加矩阵台账行**（矩阵 §6）：M1 先在 `specs/phase-12/02-syntax-coverage-matrix.md` §2/§3/§4/§5 补节点、分组、等价写法与状态行，再实现。
3. **Phase-29 单一真源**：编辑页/阅读页共用 `TextDoc → parse → RichDoc → semantic → typeset → scene`；新语法在 L1 归一后自动阅读/编辑同源，编辑写的是源文本（原字节保留），无需第二套往返。
4. **后端优先（standards/11）**：

| 能力 | 归属 | 入口/落点 |
|---|---|---|
| 语法识别与语义归一 | `aimio-markdown` | `note_dialect.rs`（顶层行内方言切分，semantic 与导出共用）、`document/toc.rs`（`[TOC]` 识别与大纲条目）、`semantic/{inline_atoms,inline_build,source,mod}.rs`；document 模型不改（文本即源原文，往返天然保真） |
| 源映射与标记显隐 | `aimio-markdown` | `document/source_map`、`query::marker_reveal_ranges` |
| 排版/场景/命中/导出 | `aimio-markdown` | `render`（调色板 token）、`typeset`、`scene`（`HitRegion`）、`document/export*.rs` |
| WikiLink/嵌入目标解析、缺失判定、TOC 大纲 | `aimio-workspace` / `aimio-markdown::parse::outline` | `aimio-workspace::links::{resolve_wiki_link, resolve_wiki_image, WikiTarget}`；`heading_slugs` 下沉 markdown、`toc_entries`/`TocEntry`（workspace 重导出保持 API） |
| 主题外观 token | `aimio-markdown::render` 单一真源，`aimio-app` 只映射 | 内部链接/缺失态/标签/大纲块 token |
| App | `aimio-app` | 只消费场景命中与解析结果表：Ctrl+单击路由、缺失提示、TOC 滚动；零业务/算法/文件解析 |
| 文案 | `aimio-i18n` | 缺失提示文案键 |

## 2. 方言语法规格

### 2.1 B4 WikiLink

- **写法**：`[[target]]`、`[[target|alias]]`、`[[target#anchor]]`、`[[target#anchor|alias]]`、`[[#anchor]]`。
- **边界**：同一行内、双中括号内非空、不嵌套、不跨行；`|` 与 `#` 取各自第一个（`#` 在 `|` 之前）；反斜杠转义 `\[[` 不识别；GFM 表格单元格内用 `\|` 转义（解析层还原为 `|` 后交给 WikiLink 识别）。
- **L1 归一（M1 落地）**：`note_dialect.rs`（M3 从 `semantic/inline_dialect.rs` 上移，供 semantic 与导出共用）从普通 `Text` 原子切出 `InlineNode::WikiLink { target, alias, anchor }`（不改 parse `NodeKind`、不改 `Link` 与 document 模型）；显示文字由 `wiki_link_label` 派生，`InlineSource::Text` 映射回模型偏移（alias/target/anchor 在 `rich.text` 中的位置）；目标编码 `wiki_link_href`（`[[target#anchor]]`）。
- **显示文本**：`alias` 非空时显示别名；否则 `[[#锚点]]` 显示锚点文本；否则显示 `target`（原文，不自动加 `.md`）。
- **样式（M3 落地）**：内部链接沿用 `DocumentColors.link`（链接色/悬停下划线/命中规则）；缺失态用新 token `DocumentColors.wiki_missing`（按亮暗调色板定义语义名，不写死颜色）。
- **解析（M2，`aimio-workspace::links` 新纯函数）**：`resolve_wiki_link(target, anchor, current_document, workspace_root, files) -> WikiTarget { Anchor(String) | Document { path, anchor } | Missing }`
  - `target` 为空 + `anchor` 存在 → 同文档 `Anchor`；
  - 含路径分隔（`/`/`\`）：相对当前文档目录解析（省略 `.md`/`.markdown` 时按 Markdown 补全），canonicalize 后必须位于工作区根之内（复用 `path::strip_path_prefix` 前缀校验）；拒绝盘符/UNC/绝对路径/`..` 逃出工作区根（沿用 `resolve_link` 的拒绝矩阵）；
  - 纯名称：按文件名在工作区 Markdown 文件表匹配（先精确、再 ASCII 忽略大小写；扩展名可省略）；多个候选 → 当前文档同目录优先，其次按工作区相对路径字典序第一（确定性）；
  - 命中当前文档 → 按锚点归为 `Anchor`（无锚点 → `Missing`）；命中其它 Markdown → `Document { path, anchor }`；非 Markdown/无命中 → `Missing`；
  - 锚点归一沿用 `normalize_anchor`，标题跳转沿用现有 anchor 跳转口径（`heading_slugs`/`jump_to_anchor`）。
- **M2 已落地（2027-01-01）**：`aimio-workspace::links::{resolve_wiki_link, resolve_wiki_image}` 已实现上述规则——按名匹配先精确再 ASCII 忽略大小写；多候选同目录优先 → 工作区相对路径字典序第一；`..` 仅允许不逃出工作区根并做词法规范化；盘符/UNC/绝对路径拒绝、canonicalize 前缀校验；文件表内越界条目同样拒绝。`heading_slugs` 下沉 `aimio_markdown::parse::outline`（`aimio_workspace` 重导出保持 API），新增 `toc_entries`（`TocEntry { depth, text, slug }`）。单测：`links_tests.rs` 3 条 + `parse::outline` 1 条。
- **交互（M4 落地 2027-01-01）**：沿用 Phase-29 手势总表——编辑页 Ctrl+单击链接打开（`Document` 走 `doc_windows.queue` 新窗口，`Anchor` 同窗口跳转，`Missing` 提示「未找到」）；阅读/译文页沿用现有链接点击规则（`Document` 同窗口打开并跳锚点，`Anchor` 同文档滚动，`Missing` 提示「未找到」）。`aimio-markdown::document::collect_wiki_links` 提取本文档全部 WikiLink（只在普通 `Text` run 内识别，跳过代码/行内对象/HTML/frontmatter，含表格单元格）；`aimio-workspace::{parse_wiki_href, is_wiki_href, resolve_wiki_href}` 解析 `[[target#anchor]]` 载荷，`scan::{collect_files, scanned_files}` 提供工作区文件表；App `workspace/wiki.rs` 缓存解析结果表（键含文档代次/`text.revision()`/解析代次/扫描代次/工作区与文档路径）并在布局前注入 `UiState.wiki`，点击时按当前文件表重新解析。文档不在任何工作区时以文档所在目录为解析根。缺失只提示（i18n `workspace-wikilink-missing`），**不新建、不写盘**；同文档锚点未命中同样按缺失提示处理。
- **缺失态进入渲染的契约（M3 落地）**：`UiState.wiki: HashMap<String, WikiLinkStatus>`（键 = `wiki_link_href` 编码 `[[target#anchor]]`；枚举 `WikiLinkStatus { Resolved, Missing }`，默认 `Resolved`），App 在布局前用 `aimio-workspace` 批量解析本文档全部 WikiLink 填充（M4 已接入）；`BlockCacheKey.wiki` 与窗口键 `ui_signature` 含解析表签名（缺失态变化只失效受影响块）。场景沿用现有 `HitRegion::Link { url }` 携带内部链接载荷（url 为 `[[target#anchor]]`；TOC 条目为 `#slug`），`A11yNode` 复用 `Role::Link` + 显示文字（无新增命中枚举）。

### 2.2 B5 Obsidian 图片嵌入

- **写法**：`![[file.png]]`、`![[file.png|300]]`（`|` 后纯数字 = 宽度 px；其它如 `|300x200` 本轮不识别、保留字面）；表格内 `\|` 同 2.1。
- **仅图片**：目标扩展名属图片格式表（png/jpg/jpeg/gif/webp/svg/bmp/ico，与 `ImageFormat` 一致）才识别为嵌入；其余（如 `![[README]]`）保留字面文本，不做文档嵌入。
- **L1 归一（M1 落地）**：`note_dialect.rs` 识别 `![[…]]`，归一到既有 `InlineNode::Image(ImageNode)`：`source` 为相对当前文档目录的 target，`sizing = Px(w)` 或 `Natural`，`alt` 为 target；非图片扩展名或非法宽度参数整段保留字面（内部 `[[…]]` 不再识别为 WikiLink）；L3/L4 走唯一图片策略（行内/块流、宽度上限、占位、裂图、缩放）。
- **目标解析**：相对当前文档目录（含工作区按名解析与 2.1 共用同一解析入口/结果表；M2 已落地 `resolve_wiki_image`）；解析到工作区外/不存在 → 既有 `MediaState::Missing` 占位（不新增占位组件）。
- **交互**：沿用图片既有交互（放大查看器等），无新手势。

### 2.3 B6 行内标签

- **触发**：`#` 位于行首或前一字符为空白/常见开启分隔（`(` `[` `{` `（` 等）；`#` 后至少 1 个允许字符（字母/数字/CJK/下划线/`-`/`/`），遇其它字符或空白结束；前一字符是字母数字、`]`、`)`、`#`、`/` 等时不触发（防 `foo#bar`、URL 片段、`##` 标题）。
- **排除**：ATX 标题 `# `（块解析已消费）、代码块/行内代码/公式/HTML（仅在普通 `Text` 节点内识别）、转义 `\#`、链接 URL 片段（不在 `Text` 节点内）。
- **L1 归一（M1 落地）**：`note_dialect.rs` 切出标签片段 → `InlineNode::Text` + `TextStyle.tag = true`（不新增节点）；**M3 已接入 L2 标签样式 token**：前景 `DocumentColors.tag` + 圆角底色 `DocumentColors.tag_bg`（`inline_spans.rs`，亮暗两套）；**仅样式，无命中区、不交互**。
- **已知限制（shortcut）**：转义 `\#tag` 在导入的 `RichText` 文本中已去反斜杠，L1/L2 暂无法区分并会按标签着色；待后续接源字节映射修正，已登记 roadmap backlog。
- **导出**：Markdown 往返保留 `#tag` 原文；HTML 片段 `<span class="tag">#tag</span>`；可读文本保留 `#tag`。

### 2.4 B2 `[TOC]`

- **识别**：独占段落的 `[TOC]`（trim 后等于 `[TOC]`，大小写不敏感），任意位置；代码块/HTML/公式/frontmatter 内不识别。源码原样保留。
- **L1 归一块族（M1 落地）**：`document/toc.rs::is_toc_text` 识别独占纯文本 `[TOC]` 段落（大小写不敏感、任意位置、无样式/无对象）→ `LayoutFamily::TableOfContents { entries }` / `BlockFamily::TableOfContents`；document 模型保持段落（源原文与往返不变）。
- **排版（M3 落地）**：`document/toc.rs::doc_toc_entries` 从 `RichDoc` 标题递归生成 `TocEntry { depth, text, slug }`（slug 与 `heading_slugs` 同口径）；`semantic::fill_toc_entries` 在整篇投影与块级缓存单块路径填入条目；`typeset/layout_flow.rs::layout_toc` 排大纲列表（缩进 `level - 1`、条目文字与 `Item::Link` 锚点 `#slug`，复用 `colors.link`，无标题则空块零高）；`BlockCacheKey.toc`/`EstimateKey.toc` 含大纲签名 `doc_toc_signature`（标题变化只失效 TOC 块）；双击源码卡沿用通用 `layout_block_source`。编辑页/阅读页同源（同一 `LaidDoc`）。
- **交互（M4 落地 2027-01-01）**：每个条目一个命中区（`HitRegion::Link`，url=`#slug`）；阅读/译文页点击走现有 `resolve_link`→`jump_to_anchor` 滚动，编辑页 Ctrl+单击经 `open_link_at` 的 `OpenTarget::Anchor` 走 `outline_target` 移动编辑光标并滚动到标题。`reading_base/action.rs::click_link` 对 `[[...]]` 显式分流，避免内部的 `#`/`:` 被 URL scheme 判定误判。
- **导出**：Markdown 往返输出原 `[TOC]`；可读文本展开为条目文本；HTML 片段输出 `<nav class="toc">` 链接列表（指向标题 slug）。

### 2.5 CJK 定界符方言（A3 补齐）

- **现状**：A2 已由 Q-241 F2 在 `parse/dialect.rs::split_dialect` 补判（内容含 CJK 且首/尾紧贴 CJK 标点时补判 Strong/Emphasis）。
- **缺口**：A3 的 `**（括号边界）**` 与全角方括号包裹的另一组粗体被标准 flanking 规则合并成一个 `Strong`（标准解析为外层 `Strong` 包住内层 `Strong(与)`；行尾跟正文时标准还会把外层开/闭定界符留成字面文本）。
- **M5 已落地（2027-01-01）**：新增 `parse/cjk_emphasis.rs`（`split_dialect` 完成方言配对后对每层行内子节点调用 `resplit_cjk_emphasis`）：
  - 标准嵌套同型强调：外层 `Strong`/`Emphasis` 的直接同型子节点按源码定界符交替重配为并列组（`**（括号边界）**与**[方括号边界]**` → 两个独立 `Strong` + 中间普通文本「与」；支持 3 组及以上与组内含 `*x*` 等行内节点）；
  - 悬空链：标准未闭合外层（如 `...**[方括号边界]**后文` 留下字面 `**` 在兄弟文本中）按「前文本悬空定界符 + 同型强调子节点 + 后文本闭合定界符」链重配，同规则产出并列组与尾随普通文本；
  - 切分条件与 A2 同一套 `is_cjk_punct` 口径：每个切分点闭合定界符紧贴 CJK 标点、后跟非空白字符；内容段非空、单行、首尾非空白、不含未配对星号；单星 `*`/斜体同规则；英文、空格分隔、标准嵌套（如 `**a **b** c**`）、混合 `*`/`**`、`****` 未配对写法保持标准结果；
  - 回归：新增 `tests/cjk_dialect.rs` 4 条（覆盖原文切片/子节点范围一致）；全量工作区测试 **1612 passed / 0 failed / 1 ignored**（相对 M4 1608 仅 +4，无既有用例回归）；`aimio-markdown` parse 既有 28 条与方言 A2 用例不回归；实验破坏面可接受，落地不改 parse `NodeKind`/document 模型。
- **实验门禁（记录）**：小实验直接落在 L1 后跑全量等价矩阵（M4 基线 1608 测试）+ 新增 A3 用例；无既有用例破坏，结论：落地。

## 3. 源映射、标记显隐与编辑同源

- **SourceMap**：document 文本即源原文（M1 不改模型），既有叶子映射自动覆盖方言文本；WikiLink 显示文字到模型偏移由 `InlineSource::Text` 给出（`tests/phase30_dialect.rs` 锁定）；`[TOC]` 仍是普通段落块，增量重解析自然覆盖。
- **标记显隐（`query::marker_reveal_ranges`）**：WikiLink 的 `[[`、`|别名`、`#锚点`，嵌入的 `![[`、`|300]]`，标签的 `#` 在预览 Hidden 隐藏语法标记、编辑 Smart/光标 reveal 与现有链接/图片标记同口径。**M1 已落地**：光标接触方言整段时返回其源区间（`note_dialect::marker_ranges`）。**M3 已落地**：`typeset/inline_markup.rs` 的 `RevealFlags.markup`/`RunState.markup` 在 Shown/reveal 时按显示文字两侧合成原语法（`[[target#anchor|`/`]]`、`[[#`/`]]` 等；Hidden 只显示别名/目标）；嵌入走既有图片管线（源码卡显原文），标签 `#` 与 `#tag` 文本同显。
- **双击展开源码块**：`[TOC]` 属不可编辑块，沿用双击展开本块源码卡（显示 `[TOC]` 原文与全文行号）；行内 WikiLink/标签所在段落可编辑，跟随 Phase-29 手势。
- **往返/导出**：源文本即真源，未编辑块原字节保留；编辑块序列化（`document/export.rs`、内联序列化）输出原方言语法。**M3 已落地** `document/export_dialect.rs`（由 `export_text.rs` 调用）：可读文本把 WikiLink 展开为显示文字、嵌入输出 target、`[TOC]` 展开为按层级缩进的条目；HTML 片段输出 `<a class="wikilink" href="target.md#anchor">`、`<img src="..." alt="..." width="...">`、`<span class="tag">#tag</span>`、`<nav class="toc"><ul><li class="toc-depth-N"><a href="#slug">…</a></li></ul></nav>`。CLI `export --to html` 简化出口的既有缺口（C3）不在本轮。

## 4. 里程碑落点

| 里程碑 | 交付内容 | 主要落点 |
|---|---|---|
| M1（已落地 2027-01-01） | 矩阵台账行；L1 行内方言归一（WikiLink/图片嵌入/行内标签）、`[TOC]` 块语义识别、方言 marker reveal 区间；`tests/phase30_dialect.rs` 8 条 | `aimio-markdown` semantic/query/typeset；`specs/phase-12/02-syntax-coverage-matrix.md` |
| M2（已落地 2027-01-01） | `resolve_wiki_link`/`resolve_wiki_image`/缺失判定、`toc_entries` 大纲条目；安全拒绝、同名确定性、大小写与同目录优先单测 | `aimio-workspace::links`、`aimio-markdown::parse::outline` |
| M3（已落地 2027-01-01） | L2 token（`link` 沿用、`wiki_missing`、`tag`/`tag_bg`）、L3 排版（嵌入图宽、`[TOC]` 大纲列表块）、L4 场景/命中（`HitRegion::Link`）、Wikilink reveal 标记、文本/HTML/Markdown 导出；`phase30_dialect` 13 条 + `m3_image_pipeline` 1 条 | `aimio-markdown` render/typeset/scene/document |
| M4（已落地 2027-01-01） | App：解析结果表缓存与注入（填 `UiState.wiki`）、Ctrl+单击/链接点击 WikiLink（打开/锚点/缺失提示）、TOC 条目点击滚动、编辑同源、i18n、Harness 测试；修复跨文档锚点打开时新文档回顶清除跳转（跳转优先于回顶、滚动范围量出后启动） | `aimio-app`、`aimio-workspace`、`aimio-markdown::document`、`aimio-i18n` |
| M5（已落地 2027-01-01） | A3 小实验 + 修复（`parse/cjk_emphasis.rs`：标准嵌套/悬空链重切）+ 等价矩阵全量回归（1612/0/1，无既有回归）；`tests/cjk_dialect.rs` 4 条 | `aimio-markdown::parse::{dialect, cjk_emphasis}` |
| M6（已落地 2027-01-01） | 阶段报告 `specs/phase-30/report.md`（A1~A10 通过，所有者实机走查通过）、全量门禁全绿、安装版重建（0.1.5 不升：`dist\aimio-0.1.5-setup.exe`） | — |

> 解析结果表与缓存键在 M3 落地为 `UiState.wiki` 与 `BlockCacheKey.wiki`/`ui_signature` 签名；M4 由 App 用 `aimio-workspace` 批量解析填充。M4 App 测试：`workspace::links::tests` 2 条阅读/译文行为（解析表缺失态 token、缺失点击不跳转不建文件+toast、跨文档锚点打开滚动、同文档锚点与 TOC 点击滚动）+ `richtext::tests_phase30` 2 条编辑页 Ctrl+单击/缺失 toast/TOC 光标跳转；后端 `document::wiki` 2 条 + `links_tests::wiki_href_roundtrip_and_resolution` 1 条。

## 5. 验收对照（方案 §5）

- A1/A2/A3 → M1+M2+M3+M4 的 WikiLink 解析/缺失态/跳转测试与 Harness 行为。
- A4 → M1（parse/L1 归一到 Image）+ M3（宽度/占位）+ M4（走查）。
- A5 → M1 标签边界反例测试（标题/URL/代码/转义/邮箱）+ M3 样式。
- A6 → M1 块识别 + M3 大纲块排版 + M4 点击滚动测试。
- A7 → M1 往返/原字节保留测试 + M3 可读文本/HTML 导出测试。
- A8 → M5 已落地（`tests/cjk_dialect.rs` 4 条）+ 全量等价矩阵回归（1612/0/1，无既有回归）。
- A9 → 每里程碑门禁 + 结构守卫；A10 → M6 走查与安装版。

## 6. 取舍与否决备选

| 取舍 | 结论 | 理由 |
|---|---|---|
| WikiLink 缺失即新建（Obsidian 行为） | 否决 | 扩大写盘边界；本轮只提示不新建 |
| WikiLink 复用 `InlineNode::Link` | 否决 | `Link` 已有 url/title/HTML 语义；独立 `WikiLink` 节点携带 target/alias/anchor 更清晰且零侵入 |
| 方言识别放 L1（不改 parse `NodeKind`/document 模型） | 采用 | document 文本即源原文、往返天然保真；语义归一仍是唯一入口，改面集中在 `semantic` |
| 行内标签用 `TextStyle.tag` 样式位而非新节点 | 采用 | 标签是纯样式、无交互；文本仍是 `#tag` 原文，源映射/选区/往返零改动 |
| `![[文档]]` 文档嵌入 | 否决（本轮） | 复杂度高，留 backlog 顺延 |
| 标签可点击筛选/索引 | 否决 | 仅样式，无后端索引需求，保持最小 |
| `[TOC]` 仅文档开头生效 | 否决 | 独占段落任意位置与 Pandoc `[TOC]` 一致，且实现同一条路径 |
| 缺失态由 App 绘制 | 否决 | 排版/场景保持单一真源；App 只提供解析结果表并消费命中 |
| CJK 方言直接落地 | 否决 | 独立里程碑 + 小实验 + 全量回归，可回退；偏离 CommonMark 风险隔离 |

## 7. 风险

| 风险 | 应对 |
|---|---|
| 新语法与既有语法冲突（表格 `|`、`#` 标题/URL 锚点、`![[` 与图片/链接嵌套） | M1 边界规则 + 反例测试（表格转义、代码内、转义字符） |
| WikiLink 同名文件歧义 | 同目录优先 → 工作区相对路径字典序第一；单测锁定 |
| 路径安全（逃出工作区根、盘符/UNC） | 复用现有拒绝矩阵 + canonicalize 前缀校验；单测覆盖 |
| 渲染缺失态需注入解析表，缓存失效遗漏 | 缓存键含文档 revision + 工作区文件表版本；变更工作区/文件索引时失效 |
| `[TOC]` 大文档标题多 | 块高随标题数；大纲版本进缓存键；200KB 基准复核 |
| CJK 方言破坏等价矩阵 | M5 小实验先行，不可接受回退报所有者 |
| 发布 CI runner 队列阻塞 | 按 v0.1.4 先例 `gh release create` 手动发布 |
