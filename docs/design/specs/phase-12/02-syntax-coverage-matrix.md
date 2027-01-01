# Phase-12 语法覆盖矩阵与分类台账（目标口径）

- 状态：活台账（2026-12-21 M0 评审通过定稿；M1 语义归一/等价矩阵、M2a L2 样式、M2b L3 排版核心、M2c L4 场景/查询出口与覆盖层切换、M3 图片/徽标/HTML 混排与媒体请求收口、M4a 核心编辑显示态、M4b 编辑页切换核心 `edit`、M4c-1 显示 Markdown 标记开关、M4c-2 旧预览清理与守卫固化已落地，见 §7；阶段报告 [m4c-report](m4c-report.md)）
- 日期：2026-12-21
- 关联：[ADR-0015](../../adr/ADR-0015-independent-markdown-core.md) · [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md)（UI 零纯逻辑） · [后端分层设计](01-md-backend-layering.md) · [app 可独立后端清单](03-app-backend-extraction-inventory.md) · [Phase-12 设计稿](00-unified-markdown-base.md) · [roadmap](../../roadmap/00-roadmap.md) · [CHANGELOG](../../../../CHANGELOG.md)
- 何时读：**新增/修复任何 Markdown、HTML、图片、链接、表格、代码、公式等显示前**——先在下表定位所属域与分组，在该分组的归一/渲染/排版/出口层实现并补等价测试；找不到分组先加台账行再实现。
- 维护规则：本表是语法覆盖的唯一台账（按域 → 分组 → 语义节点 → 属性/策略 → 状态/证据）。每次实现/修复只能让一个分组从「待迁/未支持/缺口」变为「已覆盖」，并同步来源代码分组与测试证据；禁止在表中无记录的旁路分支。

## 1. 总原则：先归一，再渲染，再排版，一口出

1. **语法形态 ≠ 语义对象**：`**x**` / `__x__` / `<strong>`、Markdown 图 / 链接包图 / 引用图 / HTML `<img>` / `<picture>` / `<a><img>`、GFM 表格 / HTML `<table>` 等都是同一语义对象的多种**写法**，全部在 L1（语义归一）收敛为同一节点与属性。
2. **分类 = 有限语义节点 + 正交属性轴 + 策略表**：不按「语法 × 格式 × 场景」堆巨型枚举；新增一种写法/来源/格式，扩展对应轴与策略，不新增平行渲染/排版函数。
3. **分类分组即扩展锚点**：表的每一行对应「唯一归属层」：归一（L1）、样式（L2）、几何（L3）、出口（L4）或适配端口；以后缺哪块，只在该行对应层补，UI 出口不分散。
4. **每个分组必须有等价写法测试**：至少一组「不同写法 → 相同 `SemanticDoc` 节点/属性」+ 必要时相同几何断言；仅页面看起来「像」不够。
5. **回退是显式类别**：未支持/未知/失败不是例外分支，而是台账中的 `RawFallback` / `UnknownFallback` / `MediaState::Failed|Unresolved` 策略，有统一占位/原文保留/无障碍与测试。

状态图例：`基线已过`（现 W0~W3 路径有截图/单测证据，待迁核心后复验）/ `待迁 M1/M2/M3`（设计内已定目标，按批次实现）/ `未支持`（明确回退策略，出现时立项）/ `顺延`（记录触发条件）。

## 2. 分类轴定义

### 2.1 块族（SemanticBlock）

`Paragraph`、`Heading{level}`、`List{ordered,start}`、`ListItem{checked?}`、`Blockquote`、`Callout{kind}`、
`CodeBlock{lang,source?}`、`MathBlock{tex}`、`Diagram{kind,source,result}`、`Table{source}`、
`HtmlBlock`（经 L1 归一为内部子块/行内，不直接进排版）、`Frontmatter{raw}`、`FootnoteDef{id}`、
`Definition{raw}`（隐藏不显示）、`ThematicBreak`、`ImageBlock`、`EmptyParagraph`、`RawFallback{raw}`、
`TableOfContents{raw}`（`[TOC]` 独占段落，Phase-30）。

块族属性：对齐（`Left/Center/Right` 或继承）、缩进/容器深度、源范围/模型 `BlockId`、显示参数
（标记隐藏/显示、复杂块源码框/预览/直接编辑、缩略首屏预算、still）。

### 2.2 行内语义节点（InlineNode）

`Text`（带样式令牌：粗/斜/删/高亮/下划线?/代码/上下标/颜色角色）、`Link{target,title,children}`、
`Image{spec}`（含 `link` 属性，见 §4）、`InlineCode`、`Math{tex}`、`FootnoteRef{id,label}`、
`Kbd{children}`、`Sub{children}`、`Sup{children}`、`Break{hard:bool}`、`InlineUnknown{raw,fallback_text}`、
`WikiLink{target,alias,anchor}`（Phase-30 独立节点）、`Text`+`TextStyle.tag`（Phase-30 行内标签仅样式位、不交互）。
- **硬规则**：`RawHtml`、`OBJECT_CHAR`、`HtmlBlock.raw`、Markdown 定界符等源形态不得越过 L1 出现在
  L2/L3/L4 或 UI；L1 必须输出语义节点/属性。`HtmlBlock` 在 L1 拆成内部语义子块/行内节点（含 align
  传播、`<img>`→`Image`、`<a href>`→`Link`、`<br>`→`Break`、`<kbd>/<sub>/<sup>`→对应节点/样式）。
- 未知标签/不安全片段：`InlineUnknown`/`RawFallback` 保留可见文本/源码回退展示（按显示参数），不得
  把标签字形泄漏成正文，除非是源码/编辑显示态显式要求。

### 2.3 正交属性轴（按节点选用）

- **来源形态** `syntax`：Markdown 直接、Markdown 引用式、HTML 内联、HTML 块、组件/表格内、源码框等（仅用于溯源/诊断，不参与排版分支）。
- **链接**：无 / 有目标（链接目标的 URL/title/本地锚点分类由 Link 节点统一处理；图片携带 `link`）。
- **媒体属性**：`origin`（本地路径/data/远程/未解析）、`format`（位图/SVG/GIF/未知）、`media_state`
  （待加载/就绪/失败/缺图/未定义引用）、尺寸约束（自然/px/%/列宽/行内上限）、呈现角色（见 §4）。
- **对齐/换行**：块级对齐、行内 `Break{hard}`（软换行由文本/空白折行规则处理；`<br>`/行尾双空格/反斜杠→硬换行）。
- **显示态**：标记显隐、复杂块显示态、缩略 `still`/行数预算、主题亮暗（只作为参数进入 L2/L3 环境，不产生分支分类）。
- **无障碍/交互角色**：链接、脚注、任务、图片放大、代码复制/折行、表格复制、frontmatter 折叠、滚动区、媒体重试（由 L4 生成类型化载荷）。

## 3. 等价写法归一表（必须测试「同一语义节点 + 同一几何」）

| 域 | 不同写法（输入） | 归一目标（L1 语义） | 备注/测试 |
|---|---|---|---|
| 粗体/斜体/删除线/高亮 | `**x**`、`__x__`、`<strong>x</strong>`、`<b>x</b>`；`*x*`/`_x_`/`<em>`；`~~x~~`；`==x==` | `Text` 对应样式令牌；HTML 内联与块内 HTML 同规则 | 合并相邻同样式 run；高亮跨语法同色 |
| 行内代码/键帽/上下标 | `` `x` ``、`<code>x</code>`/`<samp>`；`<kbd>x</kbd>`；`<sub>x</sub>`/`<sup>x</sup>`（Markdown 无原生语法时的 HTML 形式） | `InlineCode` / `Kbd` / `Sub` / `Sup` | 均产出样式节点，不在排版层识别标签字符串 |
| 链接 | `[t](url "title")`、`[t][ref]`、`<url>` 自动链接、`<a href="url">t</a>`；链接包图片 `[![alt](img)](url)`、`<a href><img></a>` | `Link{target, children}`；图片写法归为 `Image{link: Some}` 或包裹结构二者选一，全核心统一 | 点击/无障碍/悬停下划线同一出口；链接内文字与图片都可命中 |
| 图片 | `![alt](url "title")`、`![alt][ref]`、`[![alt](url)](link)`、`<a href><img></a>`、裸 `<img src alt>`、`<picture><source…><img></picture>`、HTML 表格内 `<img>`/`<a><img>` | 统一 `Image{alt,title,source,format,link,presentation}`；`source`/`link` 解析完成 | 同一 URL 这 6+ 写法在块上下文中产出同一语义；见 §4 分类策略 |
| 换行/空白 | 普通换行/软换行、行尾两空格 + 换行、`\` + 换行、`<br>`、`<br/>`、段落间空行/空段 | `Text`+`Break{hard:true}` / 块边界 / `EmptyParagraph` | 空白折叠与硬换行归 L1；`<br>` 独占块旧归一保留新段落语义但按 `Break` 块高排 |
| 对齐 | `<div align="center">`、`<p align="…">`、`<center>`、`text-align` 内联样式；标题/表格列/单元格对齐 | `SemanticBlock.align` / 表格列 `Align` 属性 | L1 一处做 HTML 对齐传播；L3 只按属性对齐 |
| 列表/任务/引用/callout | Markdown 列表/任务/引用/callout 语法、HTML 对应标签嵌套、嵌套容器 | `List`/`ListItem{checked}`/`Blockquote`/`Callout{kind}` 递归结构 | 缩进/标记/任务框只由 L3 容器规则算 |
| 代码/表格/分隔线 | 围栏/缩进/语言标签；GFM 表格、HTML `<table>`；`---`/`<hr>` | `CodeBlock`、`Table`（含表头/对齐/单元格图文/单元格 `<br>`）、`ThematicBreak` | HTML 表格与 GFM 表格共用 L3 列宽/行高策略 |
| 数学/图表 | `$…$`/`\\(…\\)`/HTML?；`$$…$$`；mermaid 围栏 | `Math{inline/block}`、`Diagram` | 排版层只消费布局盒/失败源码回退 |
| 笔记方言（Phase-30） | `[[doc]]`/`[[doc|alias]]`/`[[doc#锚]]`、`![[img.png|300]]`、`#tag`、`[TOC]` 独占段落；`~x~`/`^x^`（与 HTML `<sub>/<sup>` 同义，Q-241 已实现） | `WikiLink` 独立节点 / `Image`（sizing=Px）/ `Tag` / `TableOfContents` 块 / `Sub`/`Sup` | 嵌入仅图片；标签仅样式；`[TOC]` 条目读文档大纲；**M1 已落地（2027-01-01）**：行内三件（`note_dialect.rs` + `tests/phase30_dialect.rs`）；`[TOC]` 块 L1 语义已识别；**M3 已落地**：WikiLink 内部链接/缺失态 token 与命中、标签 token、嵌入图宽、`[TOC]` 大纲列表块、Wikilink reveal 标记、文本/HTML 导出；**M4 已落地（2027-01-01）**：App 解析结果表注入 `UiState.wiki`、编辑/阅读 WikiLink 点击（打开/锚点/缺失提示不新建）、TOC 点击滚动、跨文档锚点打开滚动 |
| 未知/失败 | 未知 HTML 标签、引用未定义/坏图/坏 SVG/远程失败/Mermaid 不支持类型 | `RawFallback`/`InlineUnknown`/`MediaState::{Failed,Unresolved}`/`Diagram::Fallback` | 统一占位与源码保底；不静默丢内容 |

> 归一测试落点：`aimio-markdown::semantic` 模块单测（纯逻辑，构造/解析同源夹具）；额外加一条
> 「同一段同宽同主题，等价写法产出的 `LaidDoc` 几何（块高/行盒/图片矩形）误差 ≤0.01px」断言（M2 起）。
> **M1 证据（2026-12-21）**：`crates/aimio-markdown/tests/semantic_normalize.rs` 已覆盖上表粗/斜/删/高亮、
> 行内代码/键帽/上下标、链接（引用/自动链接/HTML `<a>`/title）、图片 6+ 写法与链接包图、徽标链、硬换行
> （双空格/反斜杠/`<br>`/`<br/>`/独占 `<br>`）、HTML 对齐（`div align`/`center`/`p style`/跨块继承）、标题
> （`#` vs `<h1>`）、GFM/HTML 表格、任务列表、callout、frontmatter、脚注、公式、未知标签/脚本不泄漏；
> 几何断言（`LaidDoc`）随 M2 排版核心落地补。

## 4. 图片域细分（示例：从「补徽标」改成「全覆盖图片类目」）

**先记住：徽标不是单独格式。** 徽标 = 图片节点在上下文中得到 `presentation = BadgeChain`（行内连续
小图/链接包图、无题注、走行内流），再叠加 `origin`（本地/远程/data）、`format`（位图/SVG/GIF）、
`link`（有/无）、`media_state`（加载/失败）等属性；各属性策略补完，徽标自动覆盖全部组合，不再为
「徽标」单独写解析/布局函数。

### 4.1 分类轴

| 轴 | 取值 | 归属/说明 |
|---|---|---|
| 来源 `origin` | 本地相对/绝对路径、data URL、远程 http(s)、未解析/引用缺失 | L1 分类；`MediaProvider` 只按分类取字节 |
| 格式 `format` | 位图（png/jpeg/webp/…）、SVG 矢量、GIF 动图、未知/解码失败 | L1 依据扩展名/头部/解码反馈标记；L3 用固有尺寸 |
| 语法/链接 `syntax`/`link` | Markdown图、链接包图、引用图、HTML `<img>`、HTML `<picture>`、HTML表格图；无链接/有目标 | L1 归一到 `Image{link}`；链接目标命中区由 L4 产出 |
| 呈现角色 `presentation` | `Block`（独占块图，可题注/块级边距）、`Inline`（普通行内图）、`BadgeChain`（连续行内图流）、`Picture`（按亮暗选源）、`TableCell`（单元格图片槽）、`Fallback`（未知源码框） | 由块上下文/连续关系派生，不是解析分支；L3 按角色选唯一策略 |
| 尺寸约束 `sizing` | 自然尺寸、`width` px、`width` %、`style=width`、列宽/行宽上限、`still` 缩略比例 | L1 提取属性；L3 统一 `ImageSizing` 规则（缩放、max-width、百分比的参照容器） |
| 状态 `media_state` | `Pending`（远程/后台解码中）、`Ready`、`Failed(reason)`、`Missing`（无源/解析失败）、`UnresolvedRef` | 核心状态机；统一占位槽位/文案键/无障碍；就绪后失效重排 |

### 4.2 分类分组策略表（每行一组，缺口只补对应行）

| 分组 | 判定（属性组合） | L1 归一/状态 | L2 外观策略 | L3 排版/流策略 | L4 出口/适配 | 状态/证据 |
|---|---|---|---|---|---|---|
| 本地独立块图 | origin=Local，presentation=Block，no link | `ImageBlock` 或独占段落→块图节点；尺寸/alt/title | 圆角/阴影令牌、可选题注样式 | 居中、`min(image_max_width,列宽)` 上限、不放大、块上下间距；题注在下方（按现基线） | `ImageOp` + `ImageLightbox(源)`；适配读文件/解码 | 基线已过（W2 `IMAGE` 截图 / `base_image_lightbox`） |
| 远程独立块图/行内图 | origin=Remote，presentation=Block/Inline/Badge | 记录 `MediaRequest{url,px}`；先 `Pending` 占位 | 占位图标/alt(url)/加载·失败文案键（按角色 compact/block） | 占位按策略占槽；就绪注入真实宽高后按块失效重排 | `PaintBackend` 画位图缓存/占位；覆盖层只转发重试/放大/下载触发 | 基线已过（`remote_image_cache_injection_replaces_placeholder`、`diagrams_images`）；**M3 ✅**：`Scene.media_requests` + `remote_wanted` 派生、占位统一（`pending_media_requests_surface_in_scene_with_max_target_width`） |
| 本地/data 块图与行内图 | origin=Local/Data，presentation=Block/Inline/Badge | data URL 直接分类；本地路径解析 base_path；无源→`Missing` | 同图圆角/阴影；行内无题注 | 独占→`Block` 居中；段落内→`InlineFlow` 原子盒，垂直居中，无题注 | `ImageOp`/`ImageLightbox`（源可选）；解码像素按 `px` 缓存 | 基线已过（W2/W3 双路径截图、`IMAGE` 语料、解码测试） |
| 带链接图片 | 任意 origin/format + `link=Some(url)` | `Image.link` 属性；links 索引解析 URL/锚点 | 图片外观与无链接同源；悬停/聚焦下划线或外框由核心 Link 状态给 | 与普通块图/行内图共用同一布局，不因 `link` 分叉 | `HitRegion::Link` 覆盖图片矩形；`A11yNode::Link`+图片名；点击由覆盖层转发 | 基线已过（链接悬停/下划线 W3、标题图点击）；**M3 ✅** 统一 `Image.link` 等价/几何（`markdown_and_html_image_spellings_share_layout_geometry`） |
| 链接包图/行内徽标链 | presentation=BadgeChain（段落内连续图/链接包图/裸 `<img>`，中间仅空白/软换行/非图标签） | 连续 `Image` 节点保留语义顺序；非图 HTML 标签不再产生可见文本占位 | 无题注；徽标小图圆角封顶（按短边比例既有策略）；链接态共用 | **唯一 `InlineFlow`**：连续图片原子盒同一行横向排、行宽换行、行内垂直居中、整行居中（对齐继承块对齐），非空可见文字/公式才打断 | 每个图 `ImageOp`+可选 `HitRegion::Link`+`A11yNode::Image/Link`；无单独图片层 | 基线已过（`consecutive_inline_images_flow_and_wrap`、`raw_html_anchor_images_flow_without_text_splits`、`base_badge_rows_flow_like_legacy`）；M1 归一等价已过（`consecutive_inline_images_derive_badge_chain_presentation`）；**M3 ✅** 并入唯一 `layout_image_row`/`split_paragraph_segments`（`paragraph_mixed_images_share_single_wrapping_flow` + `readme_badges`） |
| 引用式/定义式图片 | `![alt][ref]` / 引用定义；定义缺失 | L1 查 `DocMeta.definitions`；命中原图属性；缺失→`UnresolvedRef` | 缺失走统一占位/回退链接文案 | 占位尺寸按呈现角色；不输出第二套「未知图」排版 | `A11yNode` 标注未解析；可重试/源码保留 | 基线已过（W2 引用图解析）；M1 已补引用图等价（`block_image_spellings_normalize_to_same_semantic`）与模型层未解析引用占位测试（`missing_image_reference_is_unresolved_slot`；CommonMark 未定义引用在解析期退化为字面文本，不产生 ImageReference 节点，见 P-047） |
| SVG 图（本地/远程/data） | format=SvgVector | 矢量资源分类；保持固有 viewBox/尺寸；不按位图像素上限粗缩放 | 矢量/圆角裁剪令牌同图角色 | 尺寸按同一 `ImageSizing`；行内/块/徽标同流规则 | 适配器光栅化/矢量绘制到 `ImageOp`（`PaintBackend` 内部）；lightbox 可重绘 | 基线已过（Q-165 SVG 子集、emoji/shields 徽标、圆角）；M2/M3 迁入端口与测试；**M3 ✅** 统一 `ImageSizing`/占位/媒体请求（`image_semantics_cover_origin_format_sizing_and_picture_dark`） |
| GIF 动图 | format=GifAnimation | 首帧尺寸作固有尺寸；标注动画资源；`still` 参数 | 缩略/静态只取首帧；圆角同图 | 首帧尺寸参与排版；动画帧变化不重排 | 阅读适配器帧推进绘制；缩略/静帧不播；lightbox 可播 | 基线已过（Q-165 GIF 解码、缩略静态）；**M3 ✅** 归入媒体状态/请求契约（同上分类轴测试） |
| HTML `<picture>/<source>` | HTML `<picture>` 选源（亮暗/媒体） | L1 选有效 `<source srcset>`/`<img>` 归为 `Image`（格式/链接/尺寸同表） | 与同源图片同 | 与同源图片同流/块策略 | 同 `ImageOp` | 基线已过（W2/W4 `picture` 支持测试）；M1 无亮暗环境取 `<img>` 源、与裸 `<img>` 等价已测（`block_image_spellings_normalize_to_same_semantic`）；**M3 ✅** 亮暗选源几何（`markdown_and_html_image_spellings_share_layout_geometry`） |
| HTML 表格单元格图 | presentation=TableCell；位于 `<td>/<th>` 图片 | 单元格 `images` 与文本同节点；宽度 px/% 属性保留 | 无题注；圆角同图角色 | 表格列宽/行高由表格布局统一：单元格图片在文字前竖直排，宽按列宽/百分比计算，撑高该行 | `ImageOp` 在表格裁剪/滚动区内；lightbox 可选 | 基线已过（`html_table` 单测 / W5 表格图）；**M3 ✅** `LayoutTable{from_html}` 统一（`table_cell_images_use_declared_sizing_and_unified_table` + `readme_badges`） |
| 未知/失败/缺图占位 | 任意 origin/format + `Failed`/`Missing`/`Unresolved` | L1/L3 产出统一 `MediaState` 与原因码（坏 SVG/解码失败/无文件/未定义引用/远程错误） | 统一占位组件族：`BadgeChain/Inline` 紧凑占位 vs `Block` 卡片占位；文案键+alt(url)+原因 | 占位仍作为流/块内一个原子槽位，参与换行/居中/撑高，不产生空行或散落 alt 文本 | `DrawOp` 占位 + `HitRegion::MediaRetry?` + `A11yNode`；不因失败另起排版 | 基线部分（`remote_image_cache` 占位、坏 SVG 文案）；M1 状态模型已备（`MediaState::{Pending,Ready,Failed,Missing,UnresolvedRef}`，`empty_image_source_is_missing_slot`）；**M3 ✅** 统一 compact/block 占位与 `image_a11y_name`（`block_placeholder_and_empty_alt_a11y_names_are_unified`） |
| Obsidian 图片嵌入（Phase-30） | `![[img.png]]` / `![[img.png\|300]]`（表格内 `\|` 转义），目标扩展名属图片格式表 | 归 `Image`：origin=Local、presentation=Inline/Block（按段落上下文）、sizing=Px(w)/Natural、alt=文件名；非图片目标保留字面 | 同图圆角令牌 | 同 `InlineFlow`/块图策略；宽 300px 按 `ImageSizing` 上限 | 同 `ImageOp`/`ImageLightbox` | **M1 已归一** `Image`+`Px`（`tests/phase30_dialect.rs`）；渲染/占位沿既有图片管线；**M3 已验**宽几何（`obsidian_image_embed_px_width_controls_layout_geometry`：120px→显示 120×60，Natural 200×100） |
| 未知/非图片语法中的图 | 不在本表组合内（如未知 HTML 内嵌图） | 归 `RawFallback`/`InlineUnknown`，保留可读文本/源码；能识别为 `img` 的按对应 origin/presentation 归一 | 显式 fallback 样式 | 源码框/占位按显示参数（编辑态） | 源码保留/无障碍文本 | 待迁 M1/M3：先归一再评估是否新增轴，不直接写分支 |

### 4.3 图片域统一实现要求

- L1 一个函数/模块 `image::normalize`（由 `semantic` 调用）完成 `origin/format/link/sizing/presentation`
  与媒体需求；L2 一个 `image_style(role)`；L3 一个 `image_box` + `InlineFlow`/`BlockFlow`/`TableCell`
  调用策略；L4 一个 `ImageOp`/`ImageLightbox`/`MediaRequest`；适配器一个 `MediaProvider` 管线。
- 禁止再出现按入口命名的函数（如 `layout_paragraph_with_images`、`layout_mixed_paragraph`、HTML
  图片分组拷贝、表格单元图片单独布局分支）；删除前用等价归一测试证明新路径覆盖旧行为。
- 新增图片格式/来源/呈现类别 → 在 §2.3/§4.2 加轴值或行，补对应端口与测试；不在 app 各视图各写一份。

## 5. 其它域分组（同一逻辑；实施时逐行补状态与证据）

| 域 | 分组（子类目） | L1 归一（语义节点/属性） | L2 渲染策略 | L3 排版/流策略 | L4 出口/适配 | 当前状态/缺口 |
|---|---|---|---|---|---|---|
| **行内文本与样式** | 正文、粗/斜/删/高亮、行内代码、上下标/键帽、Unicode 断行/Emoji/组合字符、空白折叠 | `Text`+style tokens + `InlineCode/Kbd/Sub/Sup`；分段 run 合并；源位置映射 | 主题调色板/字体角色/字重/代码背景/高亮色 | 唯一 `InlineFlow` 行盒/折行/基线/对齐/可选字符映射；Unicode 断行策略唯一 | `TextOp` + `Span`/编辑源映射 + `A11y` | 基线已过（W2 四语料/W3 缩略/编辑字体对齐）；M1 归一/等价已过（`semantic_normalize.rs` 样式/代码/键帽/上下标）；M2a L2 调色板/规格已入 `aimio-markdown::render` 单一真源（app 仅 cpui 映射）；**M2b** 唯一 `InlineFlow`/spans/UAX#14 折行/行盒/模型映射已迁 `aimio-markdown::typeset`（`wrap_styled` 单一实现，旧预览重导出；`typeset_flow` 独立端口测试） |
| **链接与锚点** | 行内链接/引用式/自动链接/HTML `<a>`、文档内锚点、可打开协议、悬停下划线/焦点、链接包图片 | `Link{url,title,label,range}` 唯一节点/属性；引用解析在 L1；锚点归一 | 链接颜色/下划线/焦点态令牌 | L3 只算文字/内联盒几何与命中矩形（含图片命中） | `HitRegion::Link`+`A11yNode::Link`；覆盖层转发打开动作并画悬停态（几何由核心给） | 基线已过（W2 链接点击/脚注、W3 hover 下划线）；补 HTML `<a>` 与 Markdown 等价归一；**M2c** 链接命中/下划线样式由 `scene::build` 输出 `HitRegion::Link`（带 `LinkUnderline`）+ `A11yNode::Link`，覆盖层只转发点击/画悬停；查询迁核心 `query` |
| **段落/对齐/换行** | 段落、空段/空行、软/硬换行、HTML align 传播（含跨块）、块间距 | `Paragraph`+`align`；`Break{hard}`；空段规范化语义 | 文字/段落样式令牌 | 唯一 `InlineFlow` 对齐/折行/行高；块间距统一规则（相邻合并） | `TextOp`/块盒；无 UI 对齐计算 | 基线已过（W2 对齐/空行/`<br>` 修复）；M1 归一等价已过（`hard_break_spellings_normalize_to_same_node`、`html_align_spellings_normalize_to_same_align`）；**M2c** 文本/选区/光标/词叶查询迁核心 `query`，阅读/译文/缩略图消费 `Scene`+`PaintBackend` |
| **列表/任务/引用/Callout** | 无序/有序/嵌套/起始号、任务框（未/已/锁定只读）、引用嵌套、GitHub callout 四类+标题折叠、HTML 列表/引用 | `List`/`ListItem{checked}`/`Blockquote`/`Callout{kind}` 递归语义；任务范围/源偏移 | 标记/序号/任务框/callout 图标/边框与头样式令牌 | 容器缩进/标记对齐/列表项间距/callout 卡片内边距与嵌套排版唯一 | 任务 `HitRegion::Task`、callout 头按钮 `Action`、无障碍角色；不重画卡片 | 基线已过（W2 列表/任务/callout/嵌套、W3 按钮 hover）；**M2c** 任务 Checkbox 无障碍名经 `Localizer::text_with("preview-task-toggle")` 输出，勾选框绘制为 `DrawOp::Rect/Vector`，覆盖层按 `HitRegion::Task` 切换 |
| **代码块/行内代码** | 围栏/缩进/语言标识、语法高亮、软折行/不折行+行号、横滚区、复制/折行胶囊、缩略行数预算 | `CodeBlock{lang}` 语义；高亮 token 化（语言表在 L2 子域），不可高亮回退纯文本 | 代码卡头/背景/边框/行号/胶囊/高亮主题令牌 | L3 行号列/折行/横滚 `ScrollRegion`/裁剪/复制按钮几何/缩略预算 | `TextOp`/`RectOp`/`HitRegion::CodeToggle|Copy`+`ScrollRegion`；覆盖层只转发/画悬停 | 基线已过（W2/W3 代码卡双路径、W3 横滚/胶囊）；M2a 词法/语言表与语法色已迁 `aimio-markdown::render::highlight`（app 仅门面）；**M2b** 代码块排版（行号/语言胶囊/复制折行按钮/`ScrollRegion`/缩略行数预算）已迁 `aimio-markdown::typeset::code`；**M2c** 代码/表格胶囊经 `DrawOp::Icon/Rect/Text` + `HitRegion::Action{CodeWrap, CodeCopy, TableCopy, FrontmatterToggle}`（按 `UiState` 本地化按钮名）+ `ScrollRegion{scope, content_w}` 输出，覆盖层只转发 |
| **公式** | 行内公式/块公式、TeX 子集/失败回退、公式盒基线/撑高/表格内公式 | `InlineMath{tex}`/`MathBlock{tex}`；解析/布局归 L1/L3 子模块 | TeX 颜色/字号/字体角色令牌（KaTeX 字形/资产） | 公式盒固有宽高、行内基线对齐、失败源码回退占位、表格撑高 | `DrawOp::Vector/Text` 或公式盒路径 + `A11yNode::Image("formula:…")`；不交由 UI 排 TeX | 基线已过（W2/W3 公式双路径、W4 表格公式）；**M2b** 公式块族/行内公式混排/失败回退源码卡片与 A11y 已在 `typeset`，TeX 引擎经 `MediaProvider::layout_math` 留在 app（M3 评估核心化）；**M2c** 公式以 `DrawOp::Math{asset, x, baseline, rect}` + `A11yNode::Image("formula:…")` 输出，`PaintBackend` 经场景资产表还原 `MathBox` 绘制 |
| **图表/Mermaid** | Mermaid 各图类型（flowchart/class/state/er/sequence…）、图布局与失败回退、主题亮暗 | `Diagram{kind,source}`；不支持类型→`Fallback`（源码框） | 图表调色板/线宽/圆角/文字样式令牌 | 图布局自有坐标/路径/裁剪/宽高撑高；失败回退源码块 | `DrawOp::VectorPath`/外部布局缓存 + `A11yNode::Image("mermaid:…")`；覆盖层只显示/缩放 | 基线已过（W2/W3 图表截图）；**M2b** 图表块族/居中/失败回退在 `typeset`，Mermaid 解析/布局引擎经 `MediaProvider::layout_mermaid` 留在 app（M3 评估核心化）；**M2c** 图表以 `DrawOp::Diagram{asset, rect}` + `A11yNode::Image("mermaid:…")` 输出，`PaintBackend` 还原 `DiagramLayout` 绘制 |
| **表格** | GFM 表格（列对齐、列宽权重/铺满/横滚）、HTML `<table>`（thead/th/td、width px/%/样式、单元格图文/`<br>`/kbd/公式）、宽表横滚、复制 | `Table{rows,cells,align,width,images}` 统一节点；HTML/GFM 同语义 | 表头/线/底色/边框/复制按钮样式令牌 | 唯一列宽算法/行高/单元格对齐/单元格内图文/横向 `ScrollRegion`/裁剪 | `TextOp`/`ImageOp`/`RectOp`/`HitRegion::TableCopy`/`ScrollRegion`+`A11yNode` | 基线已过（W2 表格截图、W3 对照、W4/W5 宽表/HTML 表）；**M2b** GFM/HTML 表格排版、列宽算法、横滚与复制按钮几何已迁 `aimio-markdown::typeset`（`table.rs` 纯函数单一真源）；**M2c** 表格复制/滚区经 `HitRegion::Action{TableCopy}/ScrollRegion` 输出，滚动代理只消费场景命中 |
| **HTML 块/内联** | 块级/内联 HTML 子集（div/p/center 对齐、a、img/picture、br、kbd/sub/sup、table、hr、b/strong/em/code）、未知标签/注释/脚本样式过滤 | 同一 HTML 解析器在 L1 输出语义块/行内节点与 align/link/image 属性；`script/style` 丢弃；未知标签保留内容不漏字形；不再保留 `HtmlBlock.raw` 到 L2 | 沿用语义节点样式（不再有独立 HTML 样式表） | 同语义节点共用 L3 InlineFlow/BlockFlow/表格/图片策略；`<br>`/对齐按等价表 | 同语义节点出口（无 HTML 特判 UI 绘制） | 基线已过（W2 HTML 表格/图片混排、ArcMD/cc-haha 徽标）；M1 已把 `preview/html` 纯解析迁入 `semantic/html/` 并完成归一（`html_table_cell_image_...`、`unknown_tags_and_scripts_...`、`block_image_spellings_...`）；**M2b** `preview/html` 解析/布局树与 `typeset` HTML 块/表格/混排排版共用同一核心实现（旧预览重导出）；**M2c** HTML 输出项同样走 `DrawOp`/`HitRegion`/`A11yNode` 出口；**M3 ✅** 删除 `typeset/html` 与独立 `layout_*` 分组，`semantic::html` 唯一解析/缓存（`m3_image_pipeline` + `readme_badges`） |
| **Frontmatter** | YAML frontmatter 摘要/折叠/展开键值、缩略略读、编辑态源码框 | `Frontmatter{raw, fields}` 语义；解析/摘要归一 | 键/值/标签样式、折叠图标/按钮令牌 | 折叠摘要行高/展开卡片/缩略 `still` 摘要行高（`ceil(ascent+descent)`） | `DrawOp` 卡片/文本、`HitRegion::FrontmatterToggle`+`A11y` | 基线已过（W2/W3 frontmatter 双路径、`still` 修正）；**M2b** 折叠摘要行/展开键值卡片/`still` 行高已迁 `typeset`（按钮图标色经 `RenderStyle::ui_foreground` 端口注入）；**M2c** 折叠按钮经 `HitRegion::Action{FrontmatterToggle}` + `Localizer` 文案键（`richtext-frontmatter-expand/fold`）输出 |
| **脚注/定义** | 脚注引用上标、脚注定义块（编号+回链）、引用/图片定义隐藏、跳转/回链 | `FootnoteRef`/`FootnoteDef{id}`/`Definition`（不显示）；编号/回链/定义表 L1 归一 | 上标样式/回链图标/分隔令牌 | 上标宽度/基线、定义块编号缩进、跳转目标/锚点几何；回链命中 | `HitRegion::Footnote` + 锚点；覆盖层跳转/高亮 | 基线已过（W2 脚注跳转/双路径、W3 翻译/缩略）；M1 编号/索引迁核心；**M2b** 脚注定义块排版/回链链接几何与 `superscript`/前缀常量迁 `typeset`；**M2c** 大纲 tops/跳转几何经核心 `query::{outline_tops, jump_geometry}`，脚注/锚点链接仍经 `HitRegion::Link` 转发 |
| **编辑显示态** | 编辑页显示与预览一比一（图片/网络图/徽标/代码/表格/callout/列表/引用/HTML/frontmatter/脚注全部基座预览渲染）；仅公式/Mermaid 保留源码+渲染同显（后期细化）；第一轮基础文本类编辑 + 公式/Mermaid 源码框可编辑，属性块只读后期重设计（[ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md)） | `RichDoc` 模型投影；`query::caret` 可编辑判定；公式/Mermaid `edit_source` 源映射 | 沿用预览样式令牌；源码框取 Code 样式令牌 | 唯一 L3 排版（`editing=true` 仅 MathBlock/Mermaid 走 `source_box.rs`）；公式/Mermaid 源码框连续模型映射 | 编辑页共用 `Scene`/`DrawOp`/`HitRegion`；编辑覆盖层只画选区/光标/IME | **M4d ✅ 2026-12-21**：删除编辑专用 `edit/` 与 app 自造排版/绘制/几何/场景；图片/HTML/frontmatter 改走阅读渲染（不再源码框）；核心 `query/caret.rs`；`tests/m4_edit_display.rs` 4 条 + app `richtext::tests` 6 条；显示 Markdown 标记开关随 `edit/markup.rs` 暂移除（待基座实现后恢复）；详见 [M4d 报告](m4d-report.md) |
| **无障碍与交互区** | 所有叶/块/控件的 Role、名称、矩形；链接/脚注/任务/图片放大/代码 pill/表格复制/横滚/frontmatter/媒体重试；悬停/聚焦/复制状态 | L4 从语义节点、类型化 `HitRegion` 与查询几何统一生成；角色枚举来自核心 | 控件外观/状态色/图标令牌（L2/L3） | 命中矩形/裁剪/滚动偏移/按钮几何随 L3 输出 | `A11yNode`/`HitRegion` 适配到 cpui/accesskit；覆盖层转发事件并画悬停/焦点（用核心几何） | 基线已过（W2/W3 无障碍/交互回归）；**M2c** `scene::build` 统一输出 `HitRegion`（`Link`/`Task`/`Action`/`ImageLightbox`/`ScrollRegion`，交互项经 `a11y` 索引关联 `A11yNode`）与 `A11yNode`（叶/标签/公式/图表/图片/控件，本地化经 `Localizer`）；阅读/缩略覆盖层改消费 `Scene`/`query`，app 结构守卫初版固化；W4 编辑页仍待 M4 接入 |
| **笔记方言（Phase-30）** | WikiLink `[[…]]`（别名/锚点）、Obsidian 图片嵌入 `![[…]]`、行内标签 `#tag`、`[TOC]` 目录块、CJK 定界符 A3 补齐 | `InlineNode::WikiLink`、`Text`+`TextStyle.tag`、`Image`（sizing=Px）、`BlockFamily::TableOfContents{entries}`；`note_dialect.rs`/`document/toc.rs` | 内部链接沿用 `link` / 缺失态 `wiki_missing` / 标签 `tag`+`tag_bg` / 大纲块复用 `link` | 复用 `InlineFlow`/块流，新块仅 `[TOC]` 大纲条目高度；缺失态由 `UiState.wiki` 注入（缓存键 `BlockCacheKey.wiki` + `ui_signature`） | `HitRegion::Link`（url=`[[target#anchor]]` / `#slug`）、`A11yNode::Link`；导出 Markdown/文本/HTML | **进行中（M1/M2/M3 已落地 2027-01-01）**：M1 L1 归一 + `[TOC]` 块语义 + reveal 区间；M2 `resolve_wiki_link`/`resolve_wiki_image` + `toc_entries`；M3 L2 token、`[TOC]` 大纲列表块、嵌入图宽几何、Wikilink reveal 合成、文本/HTML 导出（`phase30_dialect` 13 条 + `m3_image_pipeline` 1 条）；**M4 已落地（2027-01-01）**：`document::collect_wiki_links`、`workspace::links` 的 `parse_wiki_href`/`is_wiki_href`/`resolve_wiki_href`、App `workspace/wiki.rs` 解析表注入与点击路由、TOC 点击滚动、i18n 缺失提示、Harness 4 条（阅读 2 + 编辑 2）；**M5 已落地（2027-01-01）**：`parse/cjk_emphasis.rs` A3 标准嵌套/悬空链重切（`**（括号边界）**与**[方括号边界]**` → 两组独立 Strong；斜体同规则；标准/英文/空格/未配对保持），`tests/cjk_dialect.rs` 4 条；全量等价矩阵 1612/0/1 无既有回归 |
| **未知/兜底/错误** | 未支持语法、未知 HTML、坏 SVG/图、远程失败、坏 Mermaid/公式、坏代码语言、空/坏文档 | `RawFallback`/`UnknownFallback`/`Fallback`/`MediaState` 统一原因码；保留原文/可读文本与源范围 | 统一错误/占位/源码样式令牌 | 统一占位槽/源码框/回退段落几何；不丢块高与可访问名 | 统一 `DrawOp` 占位/源码 + `A11y` + 可选重试/复制 | 基线部分（各块各自 fallback）；M1 块族 `RawFallback`/`EmptyParagraph`/`InlineUnknown` 与 `MediaState` 已入语义模型；M2~M4 收口为显式 fallback 类别并补测试 |

## 6. 新增/修复覆盖的标准流程（防「改一个漏三个」）

1. **定位**：在 §3（写法归一）/§4（图片分组）/§5（域分组）找行；没有则先在台账新增一行（写清语义节点、属性轴、归属层、现状/触发）。
2. **L1 归一**：在 `semantic` 把新写法归到已有语义节点或扩属性轴；补进 §3 等价表；输出源范围/属性，**不放进 `RawHtml` 字符串判断或 `OBJECT_CHAR` 占位**；多写法等价。
3. **L2 渲染**：只加/改主题令牌、样式策略、文案键；不写几何/折行/align 计算。
4. **L3 排版**：若涉及几何，只改该块族/行内流引擎对应策略；复用唯一 `InlineFlow`/`BlockFlow`/表格/图片盒；禁止按语法名新增 layout 入口；缓存键包含新属性。
5. **L4/适配**：需要新绘制原语/交互角色/媒体资源类型才加 `DrawOp/HitRegion/A11y`/端口；UI 适配器只映射类型，不解析语法。
6. **测试与证据**：
   - 等价归一测试（至少所有等价写法 → 同一 `SemanticDoc` 节点/属性）；
   - 几何/布局断言（固定宽/样式下块高、行盒、图片矩形、流式换行；必要处双路径截图门禁/Harness 交互/无障碍）；
   - 失败/加载/占位/未知回退路径各一例（按分组适用）；
   - 性能相关改动跑 200KB/1MB 基准；
   - 台账状态与证据列更新。
7. **禁止清单（评审必卡）**：
   - 在 `aimio-app` 或覆盖层出现 Markdown/HTML/图片写法判断或 raw 字符串解析；
   - 在 L2/L3 直接读取 `RichDoc` 的 `RawHtml`/`HtmlBlock.raw`/`OBJECT_CHAR`/`aimio-md` AST；
   - 同一语义再写第二套分组/流式/对齐/图片布局函数（如新增 `layout_*_with_images`）；
   - 覆盖层保存块高/行盒/列宽/块间距/图片尺寸缓存或自行画块外观；
   - 新能力先落 UI 分支后补核心（门外先上车）；
   - 新增能力没有矩阵行/没有等价或回归测试就声明覆盖完成。

## 7. 当前迁移状态与优先批次

| 批次 | 本表相关交付 | 完成判定 |
|---|---|---|
| M1 ✅ 2026-12-21 | 语义节点/块族/属性轴落地；§3 等价表测试；§4 图片分类/媒体状态/需求端口；HTML 纯解析迁 L1 | 已达成：`crates/aimio-markdown` 依赖守卫通过（`tests/dependency_guard.rs` + `cargo tree` 无 cpui/aimio-app）；`tests/semantic_normalize.rs` 22 条全覆盖 §3 各行；旧 crate 测试经门面全过、app/translate 未改（零行为变化）；记录见 [01 §10](01-md-backend-layering.md)。待 M2 补：`LaidDoc` 几何断言、源位置映射、亮暗 `<picture>` 源轴 |
| M2（分批，见 [01 §11](01-md-backend-layering.md)） | L2 渲染/L3 统一 `InlineFlow`/`BlockFlow`/表格/图片/代码/公式/图表/列表/frontmatter 迁核心；app 端口适配；`md_base` 变薄门面；L4 场景/查询出口与覆盖层切换 | **M2a ✅ 2026-12-21**：L2 阅读偏好/排版规格/调色板/语法高亮单一真源迁 `render/`，app 仅 cpui 映射/门面，双路径截图/行为/性能门禁通过、核心零 cpui；**M2b ✅ 2026-12-21**：L3 唯一 `InlineFlow`/`BlockFlow`/各块族/缓存/窗口化迁 `typeset/`，`TextEngine`/`MediaProvider`/`Localizer` 端口适配，`md_base` 变薄门面（7 文件），旧 `preview` 共享纯函数/HTML 构树重导出核心；核心依赖仅 `markdown`+`icu_segmenter`+`unicode-segmentation`，双路径截图零可见差异、shadow 0 mismatch、性能同量级；**M2c ✅ 2026-12-21**：L4 `scene::build`（`DrawOp`/`HitRegion`/`A11yNode`+资产表 `AssetId`）与 `query/` 迁核心，app `PaintBackend` 统一绘制（含图片/GIF/SVG）与阅读/缩略/译文覆盖层切换，`md_base/query.rs`/`image_layer.rs`/`item_static.rs` 删除，app `structure_guard` 固化；核心依赖不变，三组双路径截图/交互/shadow 0 mismatch 全过（记录见 [01 §11](01-md-backend-layering.md)） |
| **M3 ✅ 2026-12-21** | 图片/徽标/HTML 混排入口收口（§4 全表）；删除 `layout_paragraph_with_images`/`layout_mixed_paragraph`/`layout_html` 独立分组；占位统一；补齐 §4/§5 标注缺口的等价与截图测试（含真实 ArcMD/cc-haha README） | **已达成**：`typeset` 消费 L1 `FlatInline`/`LayoutGroup`，唯一 `layout_image_row`/`layout_image_block`/`LayoutTable{from_html}`；`LaidBlock.media_requests → Scene.media_requests`、app `remote_wanted` 派生；核心 `m3_image_pipeline` 6 条 + app `readme_badges` 1 条 + 守卫 8+3 条；三组截图门禁/shadow 0 mismatch/perf/check-size/check-secrets 全绿（记录见 [01 §11](01-md-backend-layering.md)） |
| M4（W4/W5） | 显示态/编辑接入核心；删旧 `preview`/`md_base` 残片与临时双轨；结构守卫固化本表禁止清单；更新架构/AGENTS/roadmap | **M4a ✅ 2026-12-21**：核心编辑显示态源码框+预览（Math/HTML/Image/Frontmatter 折叠/展开/Mermaid 代码卡）、`LayoutBlock.edit_source`、`semantic::html::preview_text`、`scene::IconName::ChevronUp`、`tests/m4_edit_display.rs` 6 条；app 运行路径不变。**M4b ✅ 2026-12-21**：核心 `edit/`（展示投影/叶布局/几何/表格/图片/场景 `scene::build`）+ app `richtext/` 切核心（删 14 个自算模块，只留交互覆盖层/媒体适配/`geometry` 薄适配）、app 结构守卫扩至 4 条、`tests/m4b_edit_layout.rs` 4 条 + `richtext::` 61 条 + 全量门禁全绿；**M4c-1 ✅ 2026-12-21**：显示 Markdown 标记开关（配置/设置/文案 + 核心 `edit::markup` 规范标记投影与展示/模型映射 + `tests/m4c_show_markup.rs` 3 条 + app 设置/编辑端 3 条）；**M4c-2 ✅ 2026-12-21**：旧预览回退清理（删 `base_reading.enabled`/旧 `preview/{md_view,md_window,md_extra,md_inline,md_list,table,callout,code,html,inline_text}` 与旧 `math/inline*`/`shadow_tests`/`tests_baseline`，`preview/` 只留共享支撑；app `structure_guard` 5 条 + 核心 `dependency_guard` 7 条；全量门禁全绿，[阶段报告](m4c-report.md)） |
