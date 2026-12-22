# 调研 30：plinth 当前版本的 Markdown 链路——自研范围、依赖选择与可借鉴思路

- 状态：定稿（调研账本，事实冻结；2026-12-23）
- 日期：2026-12-23
- 关联：[调研 29](29-core-boundary-dependency-audit.md) ·
  [Phase-18 设计 01](../specs/phase-18/01-self-built-engines-and-deps.md) ·
  [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md) ·
  [standards/03](../standards/03-security.md)
- 何时读：规划自研引擎/依赖取舍、需要参考 plinth 的 Markdown 分层与图表/公式/高亮设计思路前。
- **边界**：只学习架构、算法思路与取舍；**禁止复制、翻译或结构性照搬 plinth 源码/注释/数据表**。

## 1. 结论摘要

1. **"改 3.0"指许可证改为 GPL-3.0-or-later，不是产品版本 3.0**：当前本机仓库 `VERSION` 为 `0.1.1`
   （commit `c191d835`，2026-12-22），自 `0.1.0`（2026-12-20，commit `dbed7fdd`）起
   `license = "GPL-3.0-or-later"`；`NOTICE` 明确 **v0.0.8 及更早仍为 Apache-2.0**。今后只读思路，
   不得复制/翻译/结构性照搬；本仓现有 plinth 适配来自 2026-12-15 的旧 Apache-2.0 快照，Phase-19
   仍按 ADR-0020 clean-room 重写并清理。
2. **plinth 的策略是"标准化解析/底层能力用成熟依赖，Markdown 产品逻辑与衍生引擎全自研"**：
   - 依赖很集中：`pulldown-cmark 0.13.6` 做 CommonMark/GFM 事件解析；`serde_yaml 0.9` 做 YAML；
     `harfrust`+`skrifa`（字体整形/解析）、`zeno`（2D 矢量光栅化）、`roxmltree`（XML）、
     `unicode-*` 系列、图片编解码 `png/zune-jpeg/gif/image-webp`、`fluent-*` i18n；PDF 预览走
     系统 API（macOS CoreGraphics / Windows `Windows.Data.Pdf`）。
   - 自研体量很大：`plinth-markdown` 28,699 行（77 文件）、`plinth-typeset` 21,924 行（47 文件）、
     `plinth-syntax` 8,179 行（17 文件）、`plinth-preview` 21,585 行（60 文件），合计约 8.0 万行；
     覆盖增量解析/实时编辑规则、Mermaid 16 类解析+布局、TeX 子集解析+排版、68 种语言词法高亮、
     SVG 子集渲染、表格/代码/行内/块排版、属性面板、导入导出（docx/epub/xlsx/pdf/html/markdown）等。
3. **plinth 没有自研 Markdown 语法解析器本身**（仍用 `pulldown-cmark`），也没有自研 YAML、字体整形、
   Unicode 算法、2D 光栅器、位图编解码、XML 解析与 Fluent；他们自研的是**依赖之上的一切领域逻辑**。
   这对本仓 Phase-19 "是否自研 CommonMark 解析器"是重要参照（见 §9 更新）。
4. **图表是 plinth 自研占比最高的亮点**：解析 3,379 行（15 文件，16 种图）；布局 6,322 行（21 文件），
   流程图/状态图/类图/ER/C4 共用一套分层图布局与直角路由，另有序列/思维导图/甘特/Git/桑基/XY/四象限/
   时间轴/看板/雷达/饼图/数据包专用布局；嵌套子图用"边框点 + 局部坐标"处理。全部走自研 `Item`
   排版输出，不依赖 Mermaid JS/渲染库。

## 2. 链路分层与体量（本机扫描口径）

| crate | 行数 / 文件 | 职责 | 直接外部依赖（非工作区 crate） |
|---|---|---|---|
| `plinth-markdown` | 28,699 / 77 | CommonMark/GFM 事件 → 自有块/行内模型 + SourceMap；增量重解析；实时编辑规则（回车/格式/表格单元格/显隐标记/块操作/剪贴板/缩放）；属性 YAML；Obsidian Bases 表达式/查询；Mermaid 解析；TeX 解析；wiki 链接；HTML 转换 | `pulldown-cmark`、`serde_yaml`、`memchr` |
| `plinth-typeset` | 21,924 / 47 | 排版：块/行内/表格/代码/公式/Mermaid 布局、属性面板与 Bases 嵌入、超大块原位修补（patch）、缓存/memo、源码抽屉 | 仅工作区 crate + `unicode-segmentation`、`unicode-bidi` |
| `plinth-syntax` | 8,179 / 17 | 逐行词法高亮：静态语言规则表 + 通用词法器 + 行首状态缓存；**68 种语言/格式**（含 Markdown/Mermaid/LaTeX/SVG/HTML/CSS 等，含别名/围栏解析与嵌入语言） | 仅 `plinth-core`、`ropey` |
| `plinth-preview` | 21,585 / 60 | 图片解码/缩放、SVG 子集解析+光栅化、docx/xlsx/epub/PDF/zip 解析、纯数据导入（Notion/飞书/Word/HTML/EPUB）与导出（HTML/Markdown/富 HTML/PDF 封装）；PDF 预览走系统渲染 API | `png`、`zune-jpeg`、`gif`、`image-webp`、`roxmltree`、`zeno`、`miniz_oxide`、`pulldown-cmark`、`serde`/`serde_json` |
| `plinth-render` | 20,368 / 51 | 文本整形（harfrust）+ 字体解析（skrifa）+ 矢量/字形光栅（zeno）+ CPU 合成；含 `unicode-*` 9 个 crate | `harfrust`、`skrifa`、`zeno`、`unicode-*`、平台窗口/呈现 |
| `plinth-i18n` | 1,151 / 9 | Fluent 文案装载/格式化 | `fluent-bundle`、`unic-langid`、`sys-locale`、`fluent-syntax` |
| `plinth-app` | 225,847 / 609 | 应用/UI/编辑器/预览绘制/设置/导出 UI 等（体量最大；细节不在本次深查范围） | 工作区 + 平台/窗口依赖 |

> 口径：2026-12-23 静态扫描本机 plinth 仓库；行数含测试与空行（`Get-Content` 行数）。`src` 内
> `#[test]` 计数：markdown 90、typeset 36、syntax 27、preview 44（未计集成测试目录）。

### 2.1 `plinth-markdown` 内部划分（自研 28.7k 行 vs 依赖）

- **依赖承担**：`pulldown-cmark`（20 个文件引用）产出事件流 + 源码范围，启用 GFM 表格/脚注/删除线/
  任务列表/GFM 提示块/YAML frontmatter/math/wikilinks；`serde_yaml` 仅 4 个文件（属性头与 `.base`）；
  `memchr` 做表格/块扫描。**没有自研 CommonMark/GFM 解析器**。
- **自研领域逻辑**（约 16.6k 行核心 + 专项）：
  - 自有文档模型/块与行内类型/源码映射/行号/空行表/引用定义：`lib.rs` 1,395、`types.rs` 547、
    `source_map.rs` 593、`paragraph.rs` 480、`blocks.rs` 816、`html.rs` 624、`from_html.rs` 782（剪贴板
    HTML→Markdown）、`autolink.rs` 198、`note_links*` 624。
  - 实时编辑与增量：`incremental.rs` 927（只重解析受影响局部块并精确拼接；YAML/脚注/引用定义/围栏/
    HTML 块/标题变化等安全回退全文）；`reveal.rs` 1,021（光标接触才显标记）；`format.rs` 868（选区
    加/去粗体、斜体、代码、删除线、高亮，含 CJK/嵌套拆分）；`enter.rs` 857 + `numbering.rs`（回车/退格/
    列表缩进/围栏补全，不依赖后台解析结果）；`cells.rs` 902（表格单元格切分/增删行列/对齐，独立于
    解析结果）；`clipboard.rs` 290、`blocks/guard.rs` 306、`list_numbering.rs` 119、`resize.rs` 581
    （图片尺寸解析/写回）、`emphasis.rs` 319、`delims.rs` 304、`mark.rs` 176、`scripts.rs` 149。
  - **Mermaid 解析** 3,379 行 / 15 文件：模块 `mermaid.rs` 1,103 + `mermaid/{class,er,gantt,git,c4,
    mindmap,kanban,packet,quadrant,radar,sankey,timeline,xychart,tests}`。支持 16 种图：
    flowchart/graph（含 subgraph）、stateDiagram、sequenceDiagram、pie、classDiagram、erDiagram、
    mindmap、gitGraph、gantt、C4Context、kanban、packet-beta、quadrantChart、radar-beta、sankey-beta、
    timeline、xychart-beta（文件头文字只列了 10 种，`Diagram` 枚举已含全部 16 种并保留 `Unsupported`）；
    样式设置与 click 事件忽略。
  - **TeX 解析** 1,948 行 / 4 文件：`math.rs` 1,100 + `math/table.rs` 272（命令表）+ `math_source.rs`
    489（在 Markdown 中保护/提取公式源）+ tests。支持上下标、分式、根号、大运算符及上下限、
    `\left/\right`、字体、重音、矩阵/`aligned` 环境、颜色；支持全局自定义宏（轮数/字节上限防膨胀）；
    识别不了的命令原样显示为红色文字（不整块回退）。
  - **YAML 属性** 3,090 行 / 5 文件：`properties.rs` 1,273 + `properties/{path,panel,control,tests}`；
    `serde_yaml` 仅做校验/读写，编辑只改选中字段不整体序列化；支持嵌套列表/对象、属性面板控件。
  - **Obsidian Bases** 3,672 行 / 6 文件：`base.rs` + `base/{expr,write,parse,query,tests}`，自研表达式
    求值、frontmatter 查询、YAML 视图配置读写。

### 2.2 `plinth-typeset` 内部划分

- **图表布局 6,322 行 / 21 文件**（详见 §3）：`diagram.rs` 1,312（分发/共享绘制/箭头/虚线/调色）；
  `diagram/rank.rs` 917（分层布局：去环→最长路径分层→虚节点插层→按邻居均值排序→对齐横坐标）；
  `diagram/square.rs` 417（直角走线，轨道间距 0.6 倍字号）；`diagram/compound.rs` 369（独立方向/被连线
  引用的子图由内向外布局、保留成员局部坐标区）；`sequence.rs` 475；`class.rs` 433（类/ER 复用分层
  布局 + 分栏节点 + UML/鸦脚端点）；`mindmap.rs` 248；`gantt.rs` 233；`git.rs` 212；`timeline.rs` 165；
  `quadrant.rs` 159；`radar.rs` 153；`pie.rs` 106；`packet.rs` 103；`kanban.rs` 90；`c4.rs` 83；
  `sankey.rs` 290；`xychart.rs` 306；另有 rank/square/compound 测试。
- **公式排版 1,204 行 / 2 文件**：`math.rs` 1,000 + `math/support.rs` 204。按 TeX 规则简化：原子类别
  （普通/运算/关系…）间距、数学轴定上下标、按墨迹高度放大括号/根号、矩阵/表格对齐；数学字体用
  `FontKind::Math`（系统提供），单字母转 Unicode 数学斜体。
- **其余自研排版**：`inline.rs` 1,709（逐字测宽/折行/样式合成，图片/行内公式/代码为不可分单位）、
  `block.rs` 1,481、`table.rs` 651、`code.rs` 342、`raw.rs` 1,048（光标块源码排版）、`patch.rs` 886
  （超大代码块/列表/表格原位修补，单处改动平移其余项）、`properties.rs` 2,601（属性卡片/树/表）、
  `base_embed.rs` 1,138、`source_drawer.rs` 557、`memo.rs` 321、`out.rs` 180、`item.rs` 152、
  `inline/{paragraph,note}.rs`、`inline` 注释/脚注等。
- 依赖仅 `unicode-segmentation`/`unicode-bidi` + 工作区 crate；**不依赖 GUI/cpui/应用层**。

### 2.3 `plinth-syntax`、`plinth-preview` 与周边

- **高亮（自研，8,179 行）**：语言规则是静态数据表（`lang.rs` + `lang/{code,script,data,config}`），
  通用词法器（`lexer.rs` + `lexer/{strings,markdown,markup,style,shell,log,data}`），行首状态缓存与
  按编辑行失效；支持 68 个语言/格式名（含 Markdown、Mermaid、LaTeX、HTML/CSS/Vue/Svelte、SQL、
  YAML/TOML/JSON、diff/log/CSV/TSV 等）；有围栏别名与 HTML `<script>/<style>` 嵌入语言；接口注释说明
  以后可换 tree-sitter 而调用方不变。除 `plinth-core`（行/上限工具）与 `ropey` 外无依赖。
- **SVG（自研 6,816 行 / 18 文件）**：`svg.rs` 1,207 + `svg/{syntax,css,style,shapes,paint,render,
  filter/*,masking,bitmap,text,text/foreign,dtd,tests}`；用 `roxmltree` 读 XML、`zeno` 光栅化，自研
  路径/形状/变换/渐变/图案/裁剪/蒙版/常用滤镜/CSS/文本等子集；不支持项记 `missing` 供状态栏提示。
- **位图与预览（自研编排 + 依赖编解码）**：`raster.rs` 1,067 + `image.rs` 365；PNG/JPEG/GIF/WebP 用
  `png/zune-jpeg/gif/image-webp` 解码为 RGBA8，BMP/ICO 自研；后台线程解码、长边超过 2560 先缩、限总像素；
  PNG 边解码边缩、macOS 缩小 JPEG 走 ImageIO。
- **格式导入导出（自研）**：`docx.rs` 1,202 + `docxml.rs` 1,187 + `xml.rs` 192（自研流式 XML 读取）；
  `epub.rs` 306 + `epub/xhtml.rs` 620；`table/xlsx.rs` 541（`miniz_oxide` 解 deflate）；`pdf/{objects,
  outline}.rs`（书签自解析，页面渲染用系统 PDF API）；`export/{html,markdown,rich_html,pdf}`；`import/*`
  （Notion/飞书/generic/资源本地化/安全校验）；`pulldown-cmark` 仅导出 HTML/富 HTML 时二次消费事件。

## 3. 图表专项（plinth 自研最充分的部分）

- **解析 16 种**（见 §2.1）；样式与点击忽略，不支持类型返回 `Unsupported`。
- **布局模块分工**：通用图（flowchart/state/class/er/C4）→ `rank.rs` + `square.rs` + `compound.rs`；
  序列 → `sequence.rs`；其余每种图一个专用布局文件。所有坐标/间距以字号比例推导，文本宽度来自
  `plinth-render` 的测量结果；配色由背景色与正文色按比例混合（`Look`），不依赖固定主题表。
- **可借鉴算法要点（只学思路）**：
  - 分层：DFS 去环 → 最长路径分层 → 跨层边插虚节点（连线标签占一个虚节点）→ 每层按邻居平均位置
    排序减交叉 → 按邻居对齐定横坐标。
  - 子图/嵌套：成员在每层排在一起；子图跨越的每层左右各插"边框点"并把边框点对齐成竖线，防止框
    盖住其它节点；有独立方向或被连线引用的子图先由内向外布局并保留局部坐标，外图一次分配整框空间，
    使指向成员的连线能穿过框抵达真实节点（近期提交还专门修了"指向嵌套子图边框 vs 内部节点"的区分）。
  - 边路由：正交折线，轨道间距 = 0.6×字号（并排线可分辨的调参）；所有方向最后统一换到屏幕坐标。
  - 类图/ER：复用分层布局，节点为分栏方框，端点绘制 UML（继承空心三角/组合实心菱形/聚合空心菱形/
    依赖虚线）或基数鸦脚。
  - 序列图：参与者按标题测宽定列距，列距由跨过的消息/旁注文本宽度撑开；消息/注释/框逐行排；
    激活条、自消息回环、块嵌套矩形。
  - 其它：思维导图按子树高度把一级分支分左右两侧；甘特时间轴刻度按图宽与刻度文本宽自动选；
    Git 图先按"时间×泳道"布局再转屏幕方向、拐角圆角；桑基按 DAG 分层+重心排序+贝塞尔条带；
    XY 自动刻度/横向柱/多序列；四象限/雷达/时间轴/看板/数据包各有小布局。
- **测试**：解析 `mermaid/tests.rs` 160 行；布局有 `rank/square/compound/tests` 与各图专用断言；
  0.1.1 修了长文滚动、子图连线等实际问题。说明"自研图表"的可行路径是**共享图布局内核 + 每图专用
  布局 + 系统性回归测试**，而不是每种图各写一套从零算法。

## 4. 依赖取舍对照（plinth 的选择 → 对本仓的启示）

| 能力 | plinth 选择 | 说明/启示 |
|---|---|---|
| CommonMark/GFM 解析 | **依赖 `pulldown-cmark`**（事件流 + 范围），上层模型/编辑全自研 | 成熟产品仍把语法解析器交给成熟库；这印证"解析器与领域模型解耦"是关键边界（见 §8 决策点） |
| YAML frontmatter/`.base` | 依赖 `serde_yaml` 校验/读写，字段级补丁自研 | 与我们的"保留 serde/serde_json、别自研通用序列化"原则一致 |
| 语法高亮 | **全自研**（静态规则表 + 通用词法器 + 行状态），仅用 ropey | 与我们的 Phase-19 W1 方向一致；可学其"声明式语言表 + 行状态 + 围栏别名 + 嵌入语言 + 68 语言" |
| 公式 | **自研解析 + 排版**（约 3.2k 行），字体测量走 render | 与我们的 W2 方向一致；可学"未知命令原地红字"/宏表/原子类间距/数学轴；plinth 用系统数学字体，我们用 KaTeX 字体（度量更准） |
| Mermaid | **全自研**（解析 3.4k + 布局 6.3k，16 类） | 与我们的 W3 方向一致且能力面更广；可学其共享图内核与子图/正交路由思路 |
| SVG | **自研解析/渲染**（6.8k）但 XML 用 `roxmltree`、光栅用 `zeno` | 我们计划自研 XML 去 `roxmltree`；plinth 说明真正昂贵的是 SVG 语义子集而非 XML；需权衡去依赖成本 |
| 图片编解码 | **依赖** `png/zune-jpeg/gif/image-webp`，自研编排/缩放/BMP/ICO/内存上限 | 与我们的自研 GIF 计划不同；图片格式解码是通用基础设施，plinth 选择依赖（并做安全/内存上限） |
| Unicode / 字体整形 | 依赖 `unicode-*`、`harfrust`、`skrifa`；排版/断行策略自研封装 | 与我们的"保留 `icu_segmenter`"一致：Unicode/整形是标准算法，不自研 |
| i18n | 依赖 `fluent-bundle`/`unic-langid`/`sys-locale` | 与我们的 Phase-19 W4 计划（自研 `.ftl` 子集）不同；plinth 仍选 Fluent 标准实现——若我们自研需做好复数/回退对照 |
| 2D 矢量光栅 | 依赖 `zeno` | 我们的绘图走 cpui Painter/Path；如后端自持矢量输出，暂不需要自研光栅器 |
| PDF 预览 | **系统 API**（CoreGraphics / Windows.Data.Pdf）；书签/对象自研 | 平台不可移植能力走系统接口是合理边界（类似我们的 `rfd`/cpui） |
| XML（docx/xlsx） | SVG 用 `roxmltree`，大批 XML 另写流式 `xml.rs` | 大规模文档流式读取避免建树内存；小文件建树可接受 |

## 5. 近期演进线索（0.1.0 → 0.1.1；2026-12-20 ~ 12-22）

- 0.1.0 重新开源（GPL-3.0-or-later）；加入静态 `.html` 预览、分栏拖拽、Windows/Linux ARM64。
- 0.1.1：macOS Finder Quick Look 只读 Markdown 渲染；单文件窗口侧栏同目录浏览；长文滚动性能；
  远程图默认不加载（opt-in）、失败可重试；段落间距/空段落/光标位置修复；**Mermaid 嵌套子图连线与
  箭头区分**、同两行多连线+标签修复（更早 beta.5）等。
- 权威详单见其 `docs/changelog/zh-CN.md`；最近提交集中在段落布局、空段落、实时编辑光标、Mermaid
  子图连线与远程图片——说明其投入重点在"实时编辑体验 + 图表布局质量"。

## 6. 可学习的设计思路（只学思路，不复制代码）

1. **解析/排版/渲染三层严格分离**：parser 只出内容模型 + 源码映射；typeset 只出带坐标的绘制项
   （不自绘、不读应用状态）；preview 只做纯字节/文本转换（解码/SVG/导入导出）；app 只调 render。
   与本仓 Phase-18 的 `aimio-markdown`（parse/document/semantic/render/typeset/scene/query + media）
   目标同构，可作为架构合理性佐证。
2. **共享图布局内核**：把"去环/分层/虚节点/减交叉/坐标/正交路由/子图边框点/局部坐标"抽成通用核，
   各图只负责解析、节点尺寸与专用装饰（类/ER 端点、C4 角色色等）；新图类型成本低——这正是本仓
   `media::diagram` 应写的结构（设计 01 已提 Sugiyama，可补入子图边框点/复合容器/0.6 字号轨道间距）。
3. **序列图/图表由文本宽度反推列距**：消息/注释跨越的列被自身文本撑开；刻度/布局参数都按字号比例。
4. **TeX 子集的实用取舍**：识别常用命令集、未知命令"原地可见错误"而非整块失败；宏展开有轮数/
   字节上限防爆炸；原子类间距/数学轴/墨迹高度按 TeX 规则简化（设计 01 已覆盖，可借鉴其错误呈现与
   宏表思路）。
5. **高亮**：静态语言规则表 + 通用行状态词法器 + 编辑行失效；识别围栏别名（golang/pwsh/console…）
   与 HTML 内嵌 JS/CSS/Markdown 语言；覆盖 68 种可按表扩展——比我们当前 21 种更可扩展（可按需扩表）。
6. **实时编辑与解析解耦**：回车/表格/格式规则直接扫原文不依赖后台解析结果；局部块增量重解析 +
   精确拼接，风险场景安全回退全文；超大单块用原位修补索引（`patch`）。我们自研解析器时值得保留
   这些性能/一致性分层。
7. **真实语料 + 极端结构防崩溃测试**：`corpus.rs` 用真实样本与极端嵌套/超长结构做无 panic/无错解析
   验证；这是自研解析器最值钱的护栏之一（建议加入 Phase-19 W3/W5 验收）。
8. **图片内存纪律**：解码后长边上限（2560）先缩、限总像素、后台线程/按需解码；PNG 边解边缩。
9. **许可证与代码来源治理**：GPL-3.0-or-later 后扩大行为边界；仅思路参考、文档中不粘贴其代码片段，
   实现由本仓从公开规范/标准独立编写。

## 7. 对本仓规划的校准建议（不改既定决策，供所有者/实施定夺）

1. **Markdown 解析自研（Phase-19 W5）是"超出 plinth"的投入**：plinth 成熟度已到 0.1.1 仍保留
   `pulldown-cmark`，把自研预算投向排版/编辑/图表/公式/高亮。建议在 Phase-19 保留一个**开工前/开工后
   决策闸门**：若目标偏"减少依赖/全栈自持"，按既定 W5 自研并配规范样例+差分；若优先交付图表/编辑
   质量，可考虑把 CommonMark/GFM 解析列为"必须的成熟库"保留（但那样 ADR-0020 的清单需同步修订）。
   两条路都不影响 Phase-18 下沉与其余引擎自研。
2. **图表范围与质量**：设计 01 的 W3 已规划 6 类与分层布局；可直接吸收 plinth 的工程思路（不改代码）：
   把共享图内核抽好（含子图边框点/嵌套局部坐标/正交通道），预留通用辅助（轴/刻度/图例/调色板），
   为后续扩展更多图类型降成本；若所有者希望扩大覆盖，可按"常用优先"追加思维导图/甘特/时间轴等，
   但不建议一次照 16 类平铺。
3. **高亮语言表**：从 21 种扩到 68 种是低成本增量（声明式规则表），可在 W1 后按常用语言分批加。
4. **测试护栏**：在 W1/W2/W3/W5 验收中新增"真实文档语料 + 极端结构无 panic/性能退化"测试项
   （对应设计 01 各节测试，补一条语料库）。
5. **依赖取舍表述更新**：ADR-0020/设计 01 需补记"plinth 当前为 GPL-3.0-or-later，只学思路禁止复制；
   v0.0.8 及更早的历史 Apache-2.0 快照不影响本仓已有适配的既有许可，但 Phase-19 仍按 clean-room 重写"。
   另外若坚持自研 `.ftl`/GIF/XML/SHA-256，要知悉 plinth 在这些点上选择依赖——不是不能自研，而是
   要接受相应的对照测试与维护成本。
6. **YAML 处理**：plinth 用 `serde_yaml` 校验 + 字段级补丁（不整表序列化）的思路值得借鉴到我们的
   frontmatter/配置编辑（若现有实现未做到字段级保留，可作为后续改进点观察，不属本轮范围）。

## 9. 更新（2026-12-23 所有者最终口径，取代 §7 建议与上一轮修订）

- 所有者最终确认：**现状依赖保留，plinth 旧快照适配代码保留并继续在其上完善，可下沉纯逻辑必须全量
  下沉，核心不挑 UI 栈且 CLI 化为后续 Agent 接入铺垫**。据此：
  - **依赖保持现状**：继续 `markdown 1.0`（markdown-rs），不评估换 `pulldown-cmark`；`gif`/`roxmltree`/
    `fluent-*`/`sha2`/`trash`/`unicode-segmentation` 等必要依赖全部保留；不设依赖数量最少目标。
  - **旧 Apache-2.0 快照适配代码保留**：本仓 2026-12-15 适配的高亮/公式/Mermaid 代码来自 v0.0.8 及更早
    Apache-2.0 快照，可合法保留并在本地文件上改进，按 Apache-2.0 保留 `licenses/plinth`/文件头/NOTICE。
  - **当前 GPL-3.0-or-later 上游只学思路**：不复制/翻译/结构性照搬新代码或补丁；后续改进写在本仓
    Apache-2.0 适配文件或独立自研文件。
  - **取消**前期"clean-room 重写三引擎/换解析库/去依赖"计划；自研聚焦与评估不再是本轮目标。
  - **Phase-18 强制交付**：全量下沉 + UI 无关核心/最小端口 + 核心 CLI 化与 Agent 铺垫（设计 02）；
    Phase-19 改为后续在现有适配代码上改进覆盖/观感及扩 CLI 域命令（顺延，非本轮强制）。
  已同步修订 [ADR-0020](../adr/ADR-0020-self-built-first-minimal-deps.md)、
  [ADR-0019](../adr/ADR-0019-backend-core-portability.md)、
  [设计 01](../specs/phase-18/01-self-built-engines-and-deps.md)、
  [设计 02](../specs/phase-18/02-core-cli-and-agent-groundwork.md)、
  [Phase-18 合同](../plans/phase-18-backend-core-portability.md) 与
  [Phase-19 合同](../plans/phase-19-self-built-engines.md)。

## 10. 限制与未做

- 仅静态阅读仓库的 Markdown 相关 crate 源码头、Cargo.toml/Cargo.lock、changelog 与 git 记录；**未编译、
  未运行 plinth、未逐行审完 225k 行 app crate**。行数含测试，仅用于量级对照。
- 未复制任何代码/注释/数据表；本调研所有算法描述均为高层架构/公开规范层面的归纳。
- 当前仓库为 GPL-3.0-or-later，后续如需深入了解，只读公开文档与高层思路，不把源码片段带入本仓。
