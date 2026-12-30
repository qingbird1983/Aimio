# 44-Markdown 语法覆盖盘点(自测总档实测,2026-12-30,Q-239 之后)

- 状态:定稿(盘点 + 规划,未改代码)
- 日期:2026-12-30
- 关联:[Phase-12 语法覆盖矩阵(活台账)](../specs/phase-12/02-syntax-coverage-matrix.md) · [roadmap 看板](../roadmap/00-roadmap.md) · [research/43](43-ponytail-audit-2026-12-30.md)
- 何时读:认领 Q-240 修复批时;裁决「笔记方言批」「CJK 定界符方言」时;下一轮语法覆盖回归时
- 输入:所有者提供的全语法自测档 `briefs/testdata/markdown-full-self-test.md`(约 60+ 语法点,本地输入区,不入库)
- 方法:无头实测 + 源码精读交叉验证——①`aimio-core parse/document/layout/scene/export` 对整篇文档跑类型分布(126 段落 / 56 标题 / 39 列表 / 75 列表项 / 16 分割线 / 15 引用 / 3 表格 / 13 代码块 / 4 数学块 / 24 行内 HTML / 106 行内代码等);②对 55 个可疑语法点建最小片段逐一跑 parse + export;③export `--to html` 是 CLI 简化出口(引用链接 href 不解析、HTML 注释不过滤),凡涉及引用解析的判定一律以 `layout`(media_requests)与 semantic 源码/既有测试为准;④剩余疑点逐个读源码坐实(`parse_head`、`frontmatter_summary`、highlight 语言表、`semantic/html`、`links.rs` 等)。
- 证据:单点片段实测输出(research 轮临时产物,未入库)+ 源码行号引用;1420 测试基线(等价写法矩阵)作旁证。

## 结论一览

文档约 60 个语法点:**约 45 点已覆盖**(含全部 CommonMark+GFM 主体、公式环境、Mermaid、图片 6+ 写法、锚点跳转等),缺口 **15 点**,分三级:

| 级别 | 数量 | 内容 |
|---|---|---|
| A 行为错误(bug) | 3 | 行内公式 `$` 误吞正文;CJK 标点紧贴粗体不解析;CJK 标点紧贴粗体跨组合并 |
| B 语法缺失(字面/回退) | 9 | 可折叠 Callout、`[TOC]`、定义列表、WikiLink、Obsidian 嵌入、行内标签、原生上下标、Emoji 短码、diff 高亮 |
| C 显示质量(识别但显示不全) | 3 | frontmatter 嵌套/列表失真、行内 HTML 颜色不生效、CLI export html 简化出口 |

## A. 行为错误(建议优先修)

### A1. 行内公式 `$` 起止边界宽松,误吞中文正文
- 实测:`午饭花了 $10 ,晚饭花了 $20 ,不应变斜体。` → `$10 ,晚饭花了 $20` 被解析为行内公式(export 输出 `<span class="math">10 ,晚饭花了 </span>`,中间中文吞进公式)。
- 对照:自测档 §2.5 明确以此为防误判压测点;KaTeX auto-render 类实现默认要求闭合边界非空白。
- 修复方向:行内 `$…$` 起止边界规则(开 `$` 后非空白、闭 `$` 前非空白;可再加内容含 CJK 时要求更严格边界的裁决项)。落点在行内公式归一(semantic/inline 公式入口)。
- 顺带确认:`\$10` 转义安全写法 ✓ 正常。

### A2. 中文标点紧贴粗体/斜体不生效(规范行为,中文场景高频)
- 实测:`**《女人啊》**MV 拉片总档` → 字面输出;`*“中文引号紧贴斜体”*测试` → 字面输出。
- 分析:CommonMark 左右定界符规则下,`》` `”` 是 Unicode 标点,闭定界符后跟字母即不满足 right-flanking——**GitHub 亦如此**,属规范行为而非实现 bug。但中文写作高频(Typora/VS Code 均做了宽容),自测档列为「重点检查 CommonMark 歧义」。
- 裁决点:是否引入「CJK 友好定界符」方言(把 CJK 标点按非标点参与 flanking 判定)——**偏离 CommonMark,需所有者拍板**;若做,落点在 L1 行内定界符归一,须全量跑等价矩阵评估破坏面。

### A3. 粗体跨组合并(CJK 括号边界,与 A2 同族、方向相反)
- 实测:`**（括号边界）**与**【方括号边界】**` → 单个 `<strong>` 包住「（括号边界）与【方括号边界】」全部(中间「与」被加粗,两组独立粗体合并)。
- 分析:同为 CJK 标点参与 flanking 判定的歧义;A2 是「该生效不生效」,A3 是「不该合并却合并」。按 CommonMark 规则手推应为两组,与实测不符,以对照参考实现(dingus/cmark-gfm)为准后归入同族裁决。
- 与 A2 一并裁决;若引入 CJK 方言,两条用同一套边界规则收口。

## B. 语法缺失(明确不支持,当前字面输出或回退)

| # | 语法 | 实测表现 | 证据 | 备注 |
|---|---|---|---|---|
| B1 | **可折叠 Callout** `> [!NOTE]-` / `> [!TIP]+` | fold 标记不识别,`-`/`+` 字面留在标题;五种标准 Callout 本身 ✓ | `document/callout.rs:46 parse_head` 只解析 `[!KIND] 标题` | Obsidian/常见方言;需扩 fold 属性 + 交互态(标题栏点击) |
| B2 | `[TOC]` 目录标记 | 字面段落 | 片段实测 | 渲染为文档大纲块的方言;需设计(与大纲面板/锚点关系) |
| B3 | **定义列表** `术语` 换行 `: 定义` | 合并进普通段落 | 片段实测 | Pandoc/PHP Markdown Extra 方言;矩阵台账无此行,先加行再实现 |
| B4 | **WikiLink** `[[README]]` / `[[README|别名]]` / `[[README#锚]]` | 字面输出 | 片段实测 | 笔记双链方言;涉及链接模型与工作区解析,建议与 B5/B6 成批裁决 |
| B5 | **Obsidian 嵌入** `![[file.png|300]]` / `![[README]]` | 字面输出 | 片段实测 | 依赖 WikiLink 解析与嵌入卡片/尺寸参数 |
| B6 | **行内标签** `#markdown` `#自测/交互` `#2026-Q4` | 字面输出 | 片段实测 | Obsidian/笔记方言;需定样式与可点击语义 |
| B7 | **原生上下标** `mc^2^`(Pandoc 上标) | 字面输出 | 片段实测;上下标现仅 HTML `<sup>/<sub>` ✓ | `H~2~O` 当前按 GFM 单波浪删除线处理(实测 `<del>2</del>`,GitHub 同)——Pandoc 下标与 GFM 删除线冲突,需裁决 |
| B8 | **Emoji 短码** `:rocket:` `:tada:` | 字面输出 | 片段实测 | 低优先;需短码表资产 |
| B9 | **diff 语法高亮** ```` ```diff ```` | 代码块识别 ✓ 但无高亮,纯文本 | `render/highlight/lexer/mod.rs:226`(diff_lines 分支未启用) | 语言表 21 类无 diff;补 diff 词法 |

## C. 显示质量(识别但显示不全)

| # | 现象 | 实测/证据 | 修复方向 |
|---|---|---|---|
| C1 | **frontmatter 嵌套/列表失真**:展开键值卡按行 `split_once(':')` 扁平拆——`tags:` 下 `- markdown` 列表项整行丢弃(无 `:` 被过滤)、`author:` 嵌套缩进层级丢失 | `document/meta.rs:123 frontmatter_summary` 只取 title 行;`typeset/blocks.rs:236` 逐行 split_once | 摘要与展开卡走真 YAML 解析(嵌套键合并显示 `author.name`、列表项逐行);注意零新依赖(手写轻量 YAML 子集或复用现有解析) |
| C2 | **行内 HTML `<span style="color:…">` 颜色不生效**(文本保留无色);`<mark>`/`<kbd>`/`<u>`/`<sup>/<sub>` ✓ 正常 | `semantic/html/` 无 color→样式令牌处理(grep 无 color) | L1 归一:span style color → `Text` 颜色角色令牌(矩阵 §2.3 已有「颜色角色」轴,补 HTML style 入口) |
| C3 | **CLI `export --to html` 简化出口**:引用式链接 href 输出 `#ref-…` 占位、引用式图片字面输出、HTML 注释泄漏(注释在 UI 已过滤,`semantic/html/parse.rs:511` 有测试) | 片段实测 + layout 对照(引用图片 layout 正确产出 media_requests) | CLI 导出走完整引用解析;低优先(UI 渲染不受影响,仅 CLI/Agent 消费者受影响) |

## 已覆盖确认(实测 ✓,与矩阵台账一致)

标题 H1–H6/Setext/混排标题;段落/软换行/硬换行(两空格 + 反斜杠);无序 `-`/`*`/`+`、5 层嵌套、有序(非 1 起始/`)` 分隔)、任务列表(嵌套/行内样式)、松散列表嵌套(段落/引用/代码/表格/4 层混合);引用 3 层嵌套;Callout 五种;围栏 ``` / `~~~`、缩进代码块、rust/ts/python/json 高亮、超长单行横滚;Mermaid flowchart/sequence;GFM 表格(三向对齐/`<br>`/`\|`/公式单元格/8 列宽横滚);数学块(aligned/cases/bmatrix/dcases/align/split 等环境,`tex/parser/command.rs:304-359`)+ 坏 LaTeX 容错回退 + 行内公式;分割线三种;脚注(单行/多段落);HTML details/summary、div align/center、`<img width>`、kbd/mark/sup/sub/u、行内 `<br>`、实体解码;粗/斜/粗斜体 4 写法、嵌套强调、删除线、`==高亮==`、行内代码(双反引号/空格保留/标识符下划线不误判);链接(title/引用式/自动链接/裸 URL/邮箱)、页内锚点(GitHub slug,`workspace/links.rs follow_document_link → heading_slugs`)、图片 6+ 写法(本地/引用式/链接包/HTML width/base64/裂图占位);`\$` 转义、反斜杠转义、Emoji/ZWJ 组合字符、frontmatter 基础键值。

另:自测档「三、互动手感压测区」8 项(IME/撤销/复制粘贴/帧率等)属编辑器交互而非语法覆盖,未纳入本轮盘点(另有既有 backlog 条目覆盖其中大部分)。

## 建议分批(规划)

1. **Q-240 语法覆盖修复批(建议下一轮直接实施)**:A1 `$` 误吞 + B1 可折叠 Callout + B9 diff 高亮 + C1 frontmatter 嵌套/列表 + C2 span color。边界清晰、修法明确、不动架构。
2. **CJK 定界符方言(A2/A3)**:⏳ 待所有者裁决「是否偏离 CommonMark 做中文宽容」;裁决通过则先行小实验(L1 边界规则 + 等价矩阵全量回归)再立项。
3. **笔记方言批(B2–B6)**:⏳ 待所有者裁决范围与深度(WikiLink 是否接工作区解析、`[TOC]` 是否渲染大纲块、定义列表是否做);裁决后按「先加矩阵台账行再实现」推进。
4. **B7 上下标 / B8 Emoji 短码**:低优先,随批二裁决或后续按需。
5. **C3 CLI export 出口**:低优先,登记 backlog。
