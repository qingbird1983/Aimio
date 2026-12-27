# Phase-12 补充设计：Markdown 后端核心分层与独立 crate

- 状态：已定稿（2026-12-21 所有者 M0 评审通过，分层/分类轴/批次定稿）；M1/M2a/M2b/M2c/M3/M4a/M4b/M4c-1/M4c-2/M4d 已落地（2026-12-21，见 §10/§11；阶段报告 [m4c-report](m4c-report.md) / [m4d-report](m4d-report.md)）
- 日期：2026-12-21
- 关联：[ADR-0015](../../adr/ADR-0015-independent-markdown-core.md) ·
  [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md)（UI 零纯逻辑总原则） ·
  [ADR-0014](../../adr/ADR-0014-unified-markdown-base.md)（部分被取代） ·
  [Phase-12 设计稿](00-unified-markdown-base.md) · [语法覆盖矩阵](02-syntax-coverage-matrix.md) ·
  [app 可独立后端清单](03-app-backend-extraction-inventory.md) ·
  [Phase-12 合同](../../plans/phase-12-unified-markdown-base.md) · [roadmap](../../roadmap/00-roadmap.md) ·
  [CHANGELOG](../../../../CHANGELOG.md)
- 何时读：实施后端核心拆分/迁移、修改渲染或排版入口、新增 Markdown/HTML/图片等语法覆盖、
  修改 UI 出口或覆盖层职责前；先读本稿定位所属层，再到 [覆盖矩阵](02-syntax-coverage-matrix.md) 找到分组。

## 1. 结论与范围

目标链路固定为一条单向流水线，每个语法能力只在一个分类分组和一个层里实现：

```
源 Markdown / 译文行 / 编辑会话 RichDoc
  → aimio-markdown（唯一 Markdown 总后端 crate；内部类：
        parse（原 aimio-md：解析 AST + 原文偏移 + 大纲）
        → document（原 aimio-richtext：RichDoc 源保真 + 编辑事务）
        → L1 语义归一 SemanticDoc → L2 渲染样式 StyledDoc
        → L3 排版几何 LaidDoc → L4 出口场景 Scene）
  → aimio-app 适配器（cpui 文本测量/绘制/媒体像素适配 + 交互覆盖层）
```

- **总后端独立**：`aimio-markdown` 是新的零 UI 逻辑 crate（Markdown 总分组/总后端），不依赖
  `aimio-app`、`cpui`、`preview`、`workspace`/`translate`/`richtext` 等模式层；只依赖纯算法/Unicode
  依赖与自身类。`parse` 承接原 `aimio-md`，`document` 承接原 `aimio-richtext`；不再把解析/模型/排版
  拆成多个顶层 crate（迁移期旧 crate 名作重导出 shim，最终删除；`aimio-translate` 等外部依赖改经
  `aimio-markdown` 的 `parse`/`document` 公共接口）。
- **app 内其它后端域**：`aimio-app` 里还有今日零 UI 的 2,361 行及 3,000~4,500 行可拆分逻辑（工作区/
  文件、源码/富文本编辑器、媒体编码、翻译/探测无头编排、宫格数据/预取、平台 IPC 等），盘点、目标分组
  （`aimio-workspace`、`aimio-editor`、扩展 `aimio-translate`/`aimio-config`/`aimio-update`、`aimio-gallery`/
  `aimio-platform`）、入口草案与优先级见 [03 清单](03-app-backend-extraction-inventory.md)。**硬原则
  （ADR-0016）**：app 零纯逻辑，所有与 UI 无关的能力都必须归后端分组并暴露公开入口；混合文件先拆接缝；
  不在本核心 crate 里硬塞非 Markdown 领域逻辑，也不把纯逻辑留在 app 以目录分组了事。
- **UI 只消费指令**：UI 只收到「在哪个矩形、按什么图元/角色画什么」的场景指令、命中载荷与无障碍
  节点，不解析 Markdown/HTML、不判断图片写法、不自行决定对齐/换行/块间距；覆盖层只做交互与叠加物。
- **分类覆盖**：先归一为有限语义节点（单图/链接/文本样式/表格/公式等）和正交属性轴，再进入唯一
  渲染/排版路径；「徽标」等呈现类别不是独立语法分支。新增覆盖按 [02 覆盖矩阵](02-syntax-coverage-matrix.md)
  的分组登记并补等价测试，任何层都不得为某一语法另开入口。
- 本稿不把 `aimio-md` 解析/`RichDoc` 往返与编辑事务语义、原文只由保存写回、无外部渲染库、不改
  `third_party/cpui`、不复制 Winc 代码等既有红线纳入重议。

## 2. 现状事实与问题归类（2026-12-21 源码）

- `crates/aimio-app/src/md_base/` 名义上「唯一基座」，实际是 app 内模块：`crate::preview::*` 引用
  86 处（`preview::html` 16、`document_theme` 14、`md_image` 13，以及 `math`/`typography`/`highlight`/
  `md_inline`/`mermaid`/`fonts`/`table`/`callout`/`footnote` 等），并有 18 个文件 `use cpui::`；
  输出 `Item` 直接携带 cpui 的 `Rect`/`Color`/`Font` 等类型。
- 同一语义多表示：图片有 `InlineObject::Image`、`ImageRef`、链接 mark 包裹图、`RawHtml` 的 `<img>` 和
  `<a><img></a>`（每标签一个 `OBJECT_CHAR` 占位）、块级 `BlockKind::HtmlBlock` 图片；链接有 mark、
  引用式、HTML `<a>`、自动链接；硬换行有 `<br>` 归一后的段落、`Break` 对象和 HTML `<br>` 块。
- 同一规则多入口：段落内联图片在 `layout_paragraph_with_images`（Markdown 图）、
  `layout_mixed_paragraph`（含 HTML 图的段落）、`layout_html`（HTML 块）、表格单元格图片各自做可见
  文本判断、图片分组、间距与流式排布。徽标修复 `f4aa767` 只覆盖 Markdown 图；`8234d26` 又补原始
  HTML 锚包图与 `<br>` 高度——两次都是入口级补丁，而非语义归一后的统一行为。
- 渲染/排版/策略混合：`layout_*` 内同时解析 HTML 片段、解码/占位图片、取主题色字面值、决定对齐/
  折行、生成绘制项与无障碍；`reading_base` 覆盖层又单独处理图片层、链接/公式/按钮命中与绘制。
  `Item` 是按历史功能逐项长出的 cpui 结构，不是从角色定义的稳定出口契约。
- 根因归类：
  1. **模型/归一不完整**：语法形态泄漏到排版层，迫使每个入口重新识别；
  2. **分层职责不清**：语义、样式、几何、绘制、I/O 混在 app 内模块与布局函数；
  3. **出口不统一**：UI 仍在按块类型/图片类型补绘制与命中的第二套理解；
  4. **覆盖靠案例**：没有分类台账与等价写法归一测试，新增语法只能「哪里显示不对改哪里」。
- 结论：继续在现 `md_base` 上补入口无法根治；需先立本设计/ADR-0015 与覆盖矩阵，再按批次迁移。

## 3. 目标分层与唯一数据流

### 3.1 流水线与各层产物

| 层 | 输入 → 输出 | 唯一拥有 | 明确禁止 |
|---|---|---|---|
| **解析** `aimio-md` | 源 Markdown → AST+原文偏移+大纲 | Markdown 块/行内节点、源范围、引用定义索引底稿 | 不引入 UI 概念；不改现有解析语义 |
| **模型** `aimio-richtext` | AST+源 → `RichDoc`；编辑事务/往返 | 源保真块/run/marks、`BlockId`、定义/脚注元信息、编辑事务/撤销/补全 | 不承载排版几何、不引入 UI |
| **L1 语义归一**（核心） | `RichDoc`+`DocMeta` → `SemanticDoc` | 块族语义、行内语义节点、CSS/HTML 片段语义解析、引用/链接/图片/对齐/换行归一、图片分类（来源/格式/链接/呈现角色）、源范围映射 | 不取颜色字号、不算坐标/折行、不查主题、不写文案、不解码/IO |
| **L2 渲染样式**（核心） | `SemanticDoc`+渲染参数 → `StyledDoc` | 主题令牌→颜色/字重/字体角色、语法着色/高亮、代码卡/表格/callout 等 chrome 样式令牌、占位/标签文案键（本地化经端口）、标记显隐样式 | 不算行盒/折行/宽度/对齐/坐标；不另读源码；不做 I/O |
| **L3 排版几何**（核心） | `StyledDoc`+排版参数+测量/媒体状态 → `LaidDoc` | 唯一 `InlineFlow`（文本/行内盒/图片/断行/对齐/垂直对齐/折行）与唯一 `BlockFlow`（边距/容器/列表/表格/代码/公式/图块）；自有几何；块级缓存/窗口化/局部重排；字符↔模型/源映射；锚点/滚动区；命中/选区/光标查询 | 不解析原始 Markdown/HTML；不解码、不联网、不读主题字面值；不直接读 `aimio-md` AST |
| **L4 出口场景**（核心） | `LaidDoc`+视口+交互状态 → `Scene` | 设备无关的 `DrawOp` 列表（自带自有类型与裁剪）、`HitRegion`（类型化载荷）、`A11yNode`、媒体资源请求/状态、编辑选区/光标几何 | 不创建 cpui 对象；不含任何模式业务状态；不执行 UI 事件 |
| **适配/覆盖** `aimio-app` | `Scene`+事件 → cpui 绘制/状态迁移 | `TextEngine`（cpui 字体测量/度量）、`PaintBackend`（cpui 画布/位图/矢量/路径/图标）、`MediaProvider`（本地/data/远程缓存、解码、SVG/GIF）、覆盖层交互（输入/IME/选择/菜单/工具栏/lightbox/滚动容器/翻译会话/缩略裁切） | 不解析 Markdown/HTML、不判图片类型、不算块高/行盒/列宽/折行/块间距、不另画块外观；只画自己的叠加物与使用核心查询几何 |

### 3.2 统一不变量

1. **单一语义**：任何本应表现相同的语法形式，在 L1 后必须是同一个语义节点（见覆盖矩阵 §3 等价表）；
   L2/L3/L4 与 UI 不得按语法形态分支。`RawHtml`/`OBJECT_CHAR`/`HtmlBlock` 等源形态不得越过 L1
   进入排版或出口。
2. **单一流式排版**：行内内容（文字段、行内代码/公式/上下标盒、图片、链接包裹的图片、断行等）全部
   作为 `InlineFlow` 的原子参与同一套分组/折行/对齐/垂直居中；连续图片、空白/软换行、非图 HTML 标签、
   链接包裹等由语义结构与 inline 属性决定，不再有「段落含 Markdown 图」「段落含 HTML 图」「HTML 块
   图片」的平行分组函数。块级容器/边距/列宽同理只有一套 `BlockFlow`。
3. **样式与几何分离**：L2 决定「长什么样」（颜色、字重、字体角色、chrome 令牌、文案键），L3 决定
   「在哪/多宽/怎么折行对齐」；主题切换、缩略 scale/still、亮暗只通过参数影响 L2/L3，不产生第二条
   代码路径；显示态（隐藏/显示标记、复杂块源码框+预览、代码/表格直接编辑）是显式显示参数。
4. **类目与属性正交**：分类不是把每种语法/格式/场景硬编码成巨型枚举，而是有限语义节点 + 正交属性轴
   （来源形态、链接、媒体格式、媒体状态、宽高约束、对齐、显示态等）+ 由属性组合出的呈现类别策略
   （如独立块图/行内图/徽标链/表格单元图/占位）。新增格式或新语法只需扩展所属轴与策略表（§4）。
5. **单一出口**：`Scene` 是唯一面向 UI 的输出。块外观只由核心的 `DrawOp` 描述；覆盖层不再根据
   `Item::Image`/块种类重画图片层或写第二套布局；图片位图/矢量/GIF 的绘制由适配器统一实现，
   覆盖层只处理点击/lightbox 等交互。
6. **可验证与可缓存**：L1 归一结果按块内容哈希缓存；L3 块缓存键 = 语义/样式/环境/宽度/显示参数/
   媒体版本；离屏块估算占位、图片就绪注入后按块失效重排；性能预算沿用 200KB/1MB 基准不劣化。

## 4. 分类与扩展规则（概要，详表见 02）

语法覆盖分三层登记：

1. **块族**（`Paragraph`/`Heading`/`List`/`ListItem`/`Blockquote`/`Callout`/`CodeBlock`/`MathBlock`/
   `Diagram`/`Table`/`HtmlBlock`（归一出子块）/`Frontmatter`/`FootnoteDef`/`Definition`（隐藏）/
   `ThematicBreak`/`ImageBlock`/`EmptyParagraph`/`RawFallback`）：L1 定义唯一块族与属性；L3 每族只有
   一个块排版入口。
2. **行内语义节点**（`Text` 带样式令牌、`Link` 带目标与子节点、`Image` 带属性、`InlineCode`、
   `Math`、`FootnoteRef`、`Kbd/Sub/Sup` 样式令牌、`Break{hard}`、`UnknownFallback`）：所有 Markdown/
   HTML 写法先归一到这些节点；链接是结构节点/属性，图片携带可选链接，不再靠 mark 或 `RawHtml` 在
   排版层猜。
3. **正交属性轴与策略表**：以图片为例（详表见 02 §4），属性轴为
   - 来源 `origin`：本地相对/绝对、data URL、远程 http(s)、未解析/引用缺失等；
   - 格式 `format`：位图（png/jpeg/webp/…）、SVG 矢量、GIF 动图、未知/失败；
   - 链接 `link`：无 / 有目标（Markdown 链接包图、`<a><img>` 同一语义）；
   - 呈现角色 `presentation`：独占块图（可题注/块级尺寸）、行内图（无题注，参与行内流）、徽标链
     （小尺寸连续行内图 + 链接的流式行）、HTML `picture`（暗亮选源）、表格单元格图、代码/其他上下文图；
   - 尺寸约束：自然尺寸、`width` px、`%`、列宽/行内上限、缩略比例 `still`；
   - 状态：待加载/就绪/失败/缺图/未定义引用（统一占位组件与槽位策略）。
   「徽标」= `presentation=BadgeChain`（由「同一行内流中连续小图/链接包图」上下文产生），因此本地/
   网络/SVG/GIF/链接/失败占位分别在其来源/格式/链接/状态策略中覆盖，不再为徽标单独开解析或排版入口。
4. **扩展流程（硬检查）**：定位/新增覆盖矩阵分组 → 在 L1 归一为语义节点（或扩展属性轴）→ 在 L2 加
   样式/文案键 → 需要几何时只改 L3 唯一引擎/对应块策略 → L4/适配器仅在新增交互或资源类型时增补 →
   补等价写法归一测试 + 几何/布局断言 + 双路径截图/交互测试 → 更新矩阵状态。
   禁止：在 `aimio-app`/覆盖层按语法写分支；新增「按语法命名的 layout 函数」；在 L2/L3 重新解析原始
   HTML/Markdown 或 `OBJECT_CHAR`；同一语义在多个层各判一次可见文本/分组；为新图片写法新增并行渲染。

## 5. `aimio-markdown` 总分组模块落位与依赖方向

新 crate：`crates/aimio-markdown/`（workspace 成员，逻辑层总后端，单文件 ≤600 行，零 UI 依赖）。
Markdown 家族全部收在此 crate 内，按类拆目录（编译边界由模块可见性 + 脚本守卫，不拆碎成多个 crate）：

| 模块/类（建议） | 职责 | 主要输入/输出 |
|---|---|---|
| `lib.rs` | 唯一公共入口门面；导出 `parse`/`document`/语义/渲染/排版/场景/查询与端口 trait | 各层公共 API |
| `parse/` | **承接原 `crates/aimio-md`**：Markdown 解析 AST + 原文偏移 + 大纲（依赖 `markdown` crate） | 源码 → AST/偏移/大纲；供 `document` 与 `aimio-translate` 使用 |
| `document/` | **承接原 `crates/aimio-richtext`**：`RichDoc` 块树/runs/源区间、Markdown 往返保真、编辑事务/撤销、meta/search | AST+源 → `RichDoc`；编辑事务 → 新 `RichDoc` |
| `semantic/` | L1：块族/行内语义节点/属性、HTML 片段解析（从 `preview/html/{parse,build,align}` 纯逻辑迁入）、等价归一、链接/脚注/图片分类 | `RichDoc`+`DocMeta` → `SemanticDoc` |
| `render/` | L2：主题令牌与调色板（自有 Color）、字体/字号/行高角色、语法高亮（从 `preview/highlight` 4,077 行纯逻辑迁入）、代码卡/表格/callout/chrome 样式、占位与无障碍文案键（经 `Localizer` 端口） | `SemanticDoc`+`RenderEnv` → `StyledDoc` |
| `media/` | 媒体分类与状态策略（来源/格式/链接/状态）、图片尺寸/缩放/圆角/槽位策略、媒体需求登记与就绪注入；SVG/GIF/位图解码与缓存纯逻辑（从 `preview/md_image` 迁入，cpui 绘制留适配）；不直接联网 | `ImageSpec`+`MediaStatus`；输出 `MediaRequest` |
| `typeset/` | L3：唯一 `InlineFlow`/`BlockFlow`、各块族排版（段落/列表/表格/代码/公式/图表/HTML 表格/图片等，从 `md_base` 与 `preview/{table,code,math,mermaid}` 迁移并合并入口）、行内盒/图片盒、测量端口调用、缓存/窗口化/降级 | `StyledDoc`+`TypesetEnv` → `LaidDoc` |
| `scene/` | L4：自有几何/颜色/字体角色/绘制原语、裁剪、组层级；由 `LaidDoc`+视口+状态生成 `Scene` | `Scene { ops, hits, a11y, media_requests }` |
| `query/` | 命中、字符↔模型/源位置、选区/光标矩形、行几何、锚点/大纲、滚动定位 | 纯查询函数 |
| `ports.rs` | `TextEngine`、`PaintBackend`（app 实现）、`MediaProvider`/`MediaStore`、`Localizer` | trait 定义 |

依赖方向（硬约束，迁移后由脚本/测试守卫）：

```
aimio-translate ──▶ aimio-markdown（仅 parse/document 公共类）
                          ▲
                          │（语义/渲染/排版/场景/查询/端口）
                      aimio-app（cpui 适配 + 覆盖层）
                          │
                          └── 端口 trait 由 app 实现：TextEngine / MediaProvider / Localizer / PaintBackend
aimio-update / aimio-config / aimio-i18n：逻辑层，经 app 适配或端口注入；网络仍在 update/translate
```

- `aimio-markdown` 禁止依赖：`cpui`、`cpui-*`、`aimio-app`、任何 `crate::preview`/`workspace`/
  `translate`/`richtext` 模式模块；`semantic`~`scene` 禁止直接读 `parse` AST（解析/导入边界只经
  `document`/`RichDoc`）。旧 `aimio-md`/`aimio-richtext` 迁移完成后只保留重导出 shim 或删除，不再作为
  平行后端演化。
- `aimio-app` 只依赖 `aimio-markdown` 的公开场景/查询/端口与模型；不允许它 import 核心内部模块或
  `preview` 旧渲染作为新功能路径（迁移期旧路径冻结，W5 删除）。app 内其它可独立逻辑按
  [03 清单](03-app-backend-extraction-inventory.md) 拆出 `aimio-workspace`/`aimio-editor` 等，不塞回核心。
- 主题/排版规格统一归 `aimio-markdown`（`render`/`typeset` 内的 `Style`/`Theme`/字体角色；颜色用自有
  RGBA 类型，调色板数据直接迁移），app 不再有两套 `document_theme`/`typography` 常量的新改动入口；
  cpui 主题适配在 app 映射。

### 5.1 端口与接口草案（概念签名，非最终 Rust ABI）

```rust
// 单向数据流（每层可独立缓存；L3 支持按块增量）
fn normalize(doc: &RichDoc, meta: &DocMeta) -> SemanticDoc;
fn render(doc: &SemanticDoc, env: &RenderEnv, strings: &dyn Localizer) -> StyledDoc;
fn typeset(doc: &StyledDoc, env: &TypesetEnv, text: &dyn TextEngine,
           media: &MediaState) -> LaidDoc;
fn scene(laid: &LaidDoc, viewport: Rect, state: &UiState) -> Scene;
fn query(laid: &LaidDoc, point: Point) -> Hit; // 选区/光标/锚点/滚动等同类查询

trait TextEngine { // 仅测量与字体度量；字体加载/回退由适配器负责
    fn measure(&self, text: &str, font: &FontSpec) -> f32;
    fn metrics(&self, font: &FontSpec) -> FontMetrics;
}
trait MediaProvider { // 本地/data/远程缓存读取、解码、SVG/GIF 适配；返回就绪资产或状态
    fn resolve(&mut self, request: &MediaRequest) -> MediaStatus; // Ready(AssetRef, size, format) | Pending | Failed(code) | Unresolved
}
```

- **测量一致性**：L3 折行/行宽全部来自 `TextEngine` 的同一套度量；`PaintBackend` 用同一适配器绘制
  文本不重算折行。字体族/字号/字重/斜体/上下标/代码等只以 `FontSpec`/角色传递。
- **媒体异步**：L3 对未就绪/失败项仍按分类策略排占位槽位并发出 `MediaRequest`（含所需像素宽度）；
  app 轮询/下载/解码后经 `MediaStore` 注入 `AssetRef` 并触发受影响块失效重排；`Scene` 的 `DrawOp`
  只携带资产句柄/格式/矩形/圆角/裁剪/状态，绘制统一走 `PaintBackend`。GIF 动画帧推进、lightbox
  高清解码属适配/覆盖层交互，尺寸策略与首帧槽位在核心。
- **本地化**：核心只输出文案键/参数（如加载中、失败原因、图片占位标签）；app 用 `aimio-i18n` 适配。
- **查询与交互状态**：覆盖层把悬停/聚焦/选区/横滚等 `UiState` 传入；核心给出几何与命中区
  （`Link`/`Footnote`/`Task`/`ImageLightbox`/`CodeToggle|Copy`/`TableCopy`/`FrontmatterToggle`/
  `ScrollRegion`/`MediaRetry` 等类型化载荷）；覆盖层只画光标/选区/查找高亮/菜单/工具栏等叠加物并
  转发事件，不判语法。

## 6. UI 出口契约（让 UI「不知道显示的是什么」）

`Scene` 只包含设备无关、可映射到 cpui 的有限原语，组成「位置 + 外观 + 角色」：

| 类别 | 内容 | 适配器/覆盖层职责 |
|---|---|---|
| 绘制原语 `DrawOp` | `Text`（基线/字体角色/颜色/文本片/可 `Span` 映射）、`Rect`/`RoundedRect`/`Border`/`Fill`/`Gradient?`、`Image`（资产句柄/格式/矩形/圆角/裁剪/状态）、`VectorPath`/`Icon`/`ClipGroup`、裁剪矩形与先后次序 | `PaintBackend` 逐原语画到 cpui；不解释块类型/图片语法；覆盖层不二次绘制块外观 |
| 命中区 `HitRegion` | 矩形/区域 + 类型化载荷（URL/脚注/任务/图片源/代码操作/表格网格/横滚轴/折叠按钮等）+ 可选无障碍角色 | 覆盖层转发点击/拖拽/滚轮到对应动作；画 hover/选中态用核心给的角色/几何 |
| 无障碍 `A11yNode` | `Role`（Label/Image/Button/Link/Checkbox/…）+ 名称 + 矩形 + 层级 | 覆盖层映射为 cpui accesskit 节点 |
| 媒体 `MediaRequest`/状态 | 资源分类（来源/格式/目标像素）、待加载/失败/就绪标记 | `MediaProvider` 承担下载/缓存/解码并回报；核心不联网 |
| 编辑/几何查询 | 字符↔模型/源位置、选区/光标/行盒/块矩形/锚点/大纲 | 覆盖层只调用查询并画叠加物/定位滚动 |

- 当前 `Item` 契约中的功能（链接、任务、代码胶囊、公式、Mermaid、表格、frontmatter、图片）在迁移中
  逐项对照迁入 `DrawOp`/`HitRegion`，不是重命名后再在覆盖层补解释；图片/GIF/SVG 绘制统一收进
  `PaintBackend`，不再由阅读覆盖层在图片层自行区分类型绘制。
- UI/覆盖层允许知道的只有：原语类型、矩形/裁剪、颜色/字体角色、交互角色与载荷、无障碍角色、
  核心查询返回的几何；**不得知道** Markdown 标记、HTML 标签、引用式/行内/徽标等语法概念，也不保存
  第二套块高度/几何缓存。

## 7. 迁移批次与门禁（先设计，后分批改码）

现有 W2/W3 行为与双路径门禁作为基线保留；W4 编辑收编在核心边界稳定后继续（不在现 `md_base`
上再扩一套编辑分支）。每批独立交付、可回退（内部开关，不新增用户配置），上批门禁未过不进下批。

| 批次 | 范围 | 主要交付 | 通过门槛 |
|---|---|---|---|
| **M0 设计与台账**（本轮） | ADR-0015、本分层设计、02 覆盖矩阵；不写代码 | 设计/ADR/矩阵/roadmap/CONTEXT/CHANGELOG | 所有者评审确认分层、crate 边界、分类轴与验收清单；旧红线更新为 ADR-0015 |
| **M1 核心骨架 + 语义归一**（✅ 2026-12-21 完成，见 §10） | 新增 `crates/aimio-markdown`（空壳依赖守卫）；建 `parse/`（迁入原 `aimio-md`）与 `document/`（迁入原 `aimio-richtext`）类及重导出 shim；L1 语义节点/块族/等价归一；迁入纯 HTML 片段解析与图片分类/媒体状态模型；端口 trait 与自有几何/颜色/场景类型 | `parse/`、`document/`、`semantic/`、`scene/`、`ports.rs`、等价归一单测；旧运行路径不变（旧 crate 名 shim） | `cargo tree -p aimio-markdown` 无 cpui/aimio-app；原 `aimio-md`/`aimio-richtext` 测试全过；等价表覆盖（图片 6+ 写法、链接、换行、HTML 标签、对齐等）全部归一一致；无用户行为变化 |
| **M2 渲染/排版核心 + app 适配** | L2 主题/样式/高亮迁入；L3 唯一 `InlineFlow`/`BlockFlow` + 各块族从 `md_base`/`preview` 纯逻辑迁入；app `TextEngine`/`MediaProvider`/`PaintBackend`/`Localizer` 适配；`md_base` 改为薄门面调用核心（保留对外接口供 W2/W3 覆盖层先用） | 核心 L2/L3、app 适配器、场景绘制；既有阅读/翻译/缩略图切到核心 | 核心无 `crate::preview`/cpui；现有 W2/W3 双路径截图门禁与行为回归全绿（差异仅既有登记边界）；200KB/1MB 性能不劣化；结构守卫初版 |
| **M3 图片/徽标/分类收口** | 删除 `layout_paragraph_with_images`/`layout_mixed_paragraph`/`layout_html` 图片等多入口；统一行内流与图片管线覆盖全部分类（本地/远程/data/链接/SVG/GIF/引用/徽标/表格单元/占位失败）；补齐缺口并更新矩阵 | 统一图片流/媒体策略；覆盖矩阵逐项状态；新增 ArcMD/cc-haha 真实样例门禁 | 等价写法归一测试 + 几何/布局断言 + 亮暗截图门禁（Markdown 徽标、原始 HTML 徽标、`<br>`、图片分类）全绿；无第二处图片分组逻辑 |
| **M4 W4 编辑收编 + W5 清理** | W4 在核心上接入整页编辑/显示态；W5 删旧 `preview` 排版、app 内 `md_base` 残留、旧主题/工具复制与临时双轨；固化依赖/结构守卫与文档 | 编辑收编、删除清单、守卫脚本、阶段报告 | W4 验收场景；全仓无旧路径；守卫阻断 cpui/app 反向依赖与第二套排版；文档/AGENTS/架构图同步 |

## 8. 验收门槛与结构守卫（最终形态）

1. **依赖守卫**：CI/脚本检查 `cargo tree -p aimio-markdown` 不含 `cpui`/`cpui-*`/`aimio-app`；
   `aimio-markdown` 源码不出现 `crate::preview`/`workspace`/`translate`/`richtext` 模块路径；禁止
   `semantic`~`scene` 直接使用 `parse` AST（解析/导入边界只经 `document`/`RichDoc`）；`aimio-app` 不引用
   核心私有模块。单文件 ≤600 行（check-size）；其它后端分组按 03 清单同样守卫。
2. **等价归一矩阵**：每个行内/块域至少一组「语义等价写法 → 同一 SemanticDoc + 同一布局几何」测试；
   图片覆盖 Markdown/链接包/引用/HTML `<img>`/`<a><img>`/`<picture>`/HTML 表格图/本地/远程/SVG/GIF/
   失败/未解析/徽标链；链接/换行/对齐/代码/公式等按 02 §3 补等价测试。
3. **视觉与行为回归**：沿用 `workspace::reading_base`（四语料亮暗、图片/徽章/HTML 行）、
   `translate_base`、`gallery::thumb` 双路径截图门禁 + 全部 Harness 交互/无障碍测试；差异只允许既有
   登记边界（代码卡阴影、圆角 AA、表格细线等，见各 W 记录），新增可见差异必须修复或所有者确认。
4. **性能与降级**：`md_base`/核心 200KB 稳态与 1MB 基准不劣于 Phase-11/当前基线；窗口化、块缓存、
   离屏估算只保留核心一套；图片加载/主题/宽度变化按块失效，不整篇抖动。
5. **文档闭环**：每次新增覆盖更新 02 矩阵（所属分组、层、状态、测试）；架构/模块地图、ADR INDEX、
   CHANGELOG、CONTEXT 同步；按 [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md) 与
   [03 清单](03-app-backend-extraction-inventory.md)，`aimio-app` 不保留与 UI 无关的纯逻辑（解析/状态机/
   算法/fs·网络·缓存·调度/校验/文档几何/命中/业务数据），全部经后端公开入口调用；混合文件先拆接缝；
   W5 完成后同步 `docs/architecture/02-app-modules.md`、根 `AGENTS.md` 仓库地图与 `.agents/CONTEXT.md`。

## 9. 风险、未决项与不在本轮范围

| 项 | 风险/说明 | 处理 |
|---|---|---|
| 新 crate 抽象成本 | 自有几何/颜色/字体角色/场景原语、端口 trait 与 cpui 类型隔离需一次性设计好；否则 M2 返工 | M1 先用最小垂直切片（文本+图片+徽标+表格/列表/代码代表块）验通端口与场景，再铺全块族 |
| 迁移期双轨 | 旧 `preview` 与新核心并存期间可能出现同功能两处实现 | 旧 `preview` 自 M1 冻结只接受致命修复；M2 以门禁锁行为；M4/W5 删除旧路径；新能力只进核心 |
| 性能 | 引入端口/场景间接层与类型转换 | 块缓存与窗口化保留；文本测量/绘制同适配器；每批跑 perf 基准；避免每帧重建 `SemanticDoc`（按块哈希缓存） |
| 图片/GIF/SVG/远程适配边界 | 现有解码/渲染依赖 cpui 位图/矢量与后台远程下载 | `MediaProvider` 端口定义 `AssetRef`/格式/状态，app 适配现有实现；网络仍归 `aimio-update`；图片分类/状态/槽位在核心 |
| 主题与字体角色 | 旧 `ReadingStyle`/`Typography` 与 cpui 颜色耦合 | 调色板与规格迁核心为自有类型；app 只做 cpui 主题/字体加载映射；截图门禁保视觉一致 |
| 文档数量/粒度 | 覆盖矩阵是活文档，需防遗漏与形式化 | 矩阵按域分组并设状态/门禁；新增语法未登记视为未完成；W5 结构守卫固化检查 |
| 名称/落位未定项 | crate 名定为 `aimio-markdown`（总后端，含 `parse`/`document` 等类）；模块划分可在 M1 微调，分层/依赖方向/出口契约不得变；`aimio-workspace`/`aimio-editor` 等其它后端按 03 清单排期，不预先扩 crate | M0 评审确认后锁定实施；变更走 ADR 修订或新 ADR |

不在本轮范围：不立即改代码、不迁移旧预览、不删除 `md_base`、不改 `aimio-md`/`aimio-richtext` 语义、
不新增 crate 之外的依赖、不改 cpui、不做新编辑功能；本轮只交付可评审、可执行的分层设计与分类台账。

## 10. M1 落地记录（2026-12-21）

- **crate 落地**：新增 `crates/aimio-markdown/`（零 cpui/零 app，只依赖 `markdown`）。`parse/` 承接原
  `aimio-md`（源码 + 单测/doctest 迁入），`document/` 承接原 `aimio-richtext`（全部源码与编辑事务迁入）；
  旧 `crates/aimio-md` / `crates/aimio-richtext` 改为 `pub use aimio_markdown::{parse,document}::*;` 门面，
  集成测试保留并全过；app/translate 未改（无用户行为变化）。
- **L1 `semantic/`**：`normalize(RichDoc, DocMeta) → SemanticDoc`；块族/行内语义节点/对齐/链接/表格/脚注/
  公式/图片分类与媒体状态（`image.rs`）；行内流式 HTML 标签归一（`inline.rs`：`RawHtml` token 化、
  跨片段配对 `<a>/<kbd>/<sub>/<sup>/<code>/格式标签/img/br`、单图链接折叠为 `Image{link}`、未知标签保留
  内容不漏标签字形）；块层归一（`block.rs`：独占单图→`ImageBlock`、连续图片组→`BadgeChain`、
  `HtmlBlock` 拆内部子块、跨块 HTML 对齐状态栈同旧 `preview/html/align.rs` 规则）。
- **HTML 纯解析迁入 `semantic/html/`**：`parse.rs`（原扫描器 + 新增流式 `tokenize`）、`tree.rs`（原
  `build.rs` 纯逻辑）、`attrs.rs`/`table.rs`/`align.rs`；与 app 旧 `preview/html` 并存至 M2/M3 切换（旧路径冻结）。
  M1 版语义差异：标题不预置粗体位、图片/链接保留 `title` 与链接目标、块/单元格对齐保留 `Option`、`<img>` 支持 title。
- **L4/端口骨架**：`scene/mod.rs` 自有 `Point/Size/Rect/Color/FontSpec/FontMetrics/DrawOp/TextOp/RectOp/
  ImageOp/VectorOp/IconOp/Clip/HitRegion/HitPayload/A11yRole/A11yNode/Scene`；`ports.rs` 定义
  `TextEngine/MediaProvider/Localizer/PaintBackend`（场景生成器与 app 适配留 M2）。
- **M1 微调**（不改变分层/依赖方向/出口契约）：① 语义模型不含原文范围/BlockId（保留在 `RichDoc`；M2 查询/
  源映射需要时随 `LaidDoc` 外挂）；② `ImagePresentation` 先落 `Block/Inline/BadgeChain/TableCell`，`<picture>`
  在 M1 无亮暗环境取 `<img>` 源、与同源图片等价，亮暗选源轴值随 L2 环境再扩；③ 图片分类/媒体状态类型放
  `semantic/image.rs`，`media/` 目录待 M2 媒体管线时再建；④ 引用式链接/图片标题沿用既有 `DocMeta` 只存
  URL 的现状（未扩字段）。
- **守卫与证据**：`tests/dependency_guard.rs`（manifest 无 cpui/aimio-app、源码无 `cpui::`/`aimio_app`/
  `crate::preview|workspace|translate`、`semantic`~`scene`/`ports` 无 `crate::parse`、parse/document 单向下行）
  + `cargo tree -p aimio-markdown`（仅 `markdown → unicode-id`）；`tests/semantic_normalize.rs` 22 条等价/
  分类/块族用例；原 `aimio-md`/`aimio-richtext` 全部测试经门面通过；全仓 fmt/clippy/test/check-size/
  check-secrets 门禁通过。

## 11. M2 分批实施计划（2026-12-21）

M2 体量大（md_base 约 6k 行 + 其依赖的 preview 纯逻辑/主题/媒体/公式/图表数万行，且与 cpui 类型/测量深度耦合并要守住双路径截图与性能门禁），按「每批独立可验证、上批门禁未过不进下批」拆三批执行，M2 完成判定合并三批交付：

| 子批 | 范围 | 交付 | 通过门槛 |
|---|---|---|---|
| **M2a L2 样式单一真源**（✅ 2026-12-21 完成，见下） | 阅读偏好 clamp、Typography 规格、DocumentColors/SyntaxColors/DiagramColors/CalloutTone 调色板（自有 Color）、语法高亮词法/语言表迁入 `aimio-markdown::render`；app `preview/{typography,document_theme,diagram_theme,highlight}` 改适配/门面（cpui Color 映射与 `ReadingStyle` 适配留 app） | `render/{reading,typography,colors,diagram,highlight}`；app 不再持有调色板/规格/词法常量与实现，仅映射到 cpui；`CalloutKind` 统一用 `document::callout::CalloutKind` | ✅ 核心零 cpui/aimio-app/preview（`cargo tree -p aimio-markdown` 仍仅 `markdown → unicode-id`）；app 旧路径/双路径截图/行为零变化；fmt/clippy/workspace tests/check-size/check-secrets 全绿 |
| **M2b L3 排版核心**（✅ 2026-12-21 完成，见下） | 唯一 `InlineFlow`/`BlockFlow` 与各块族（段落/标题/列表/表格/代码/公式/图表/HTML/图片/frontmatter/脚注）从 `md_base` 与 `preview` 纯逻辑迁入核心 `typeset/`；`TextEngine`/`MediaProvider` 端口接入（app 实现 cpui FontSystem/图片解码适配）；`md_base` 改调核心并保留对外接口给 W2/W3 覆盖层 | `typeset/`（块流/行内流/折行/表格/代码/公式/图表/图片/HTML）、app 端口适配器；`md_base` 薄门面 | ✅ 核心零 preview/cpui（依赖仅 `markdown` + 纯 Unicode `icu_segmenter`/`unicode-segmentation`）；W2/W3 双路径截图（零可见差异，既有边界不变）与行为回归全绿；200KB/1MB 性能同量级（200KB 1.00ms/0.94ms、1MB 5.50ms/5.92ms）；fmt/clippy/workspace tests/check-size/check-secrets 全绿 |
| **M2c L4 场景/查询出口与覆盖层切换**（✅ 2026-12-21 完成，见下） | `Item → Scene`/`HitRegion`/`A11yNode`、`PaintBackend`/`Localizer` 适配、查询（命中/光标/选区/锚点/滚动）迁核心；app 阅读/翻译/缩略图覆盖层改消费核心场景/查询；结构守卫初版固化 | `scene/` 生成器、`query/`、app 适配器与覆盖层切换 | ✅ 核心零 preview/cpui；现有 W2/W3 双路径截图/行为/性能门禁全绿；结构守卫初版生效 |

- 说明：M2a 只搬 L2 数据与纯逻辑（高亮/规格/调色板/阅读偏好范围），不改 app 运行路径与任何绘制/排版；`ReadingStyle`（含 cpui Color/Align 字段）与 `DocumentColors`/`SyntaxColors`/`DiagramColors` 的 cpui 映射副本暂留 app 作适配层，M2b/M2c 切换场景消费时再收口。

### M2a 落地记录（2026-12-21）

- **核心 `render/`（零 UI/零 cpui）**：
  - `render/reading.rs`：阅读字号/行高常量与 `clamp_reading_font_size`/`clamp_reading_line_height`（原 `aimio-config/reading.rs`；`aimio-config` 改为重导出以保持配置入口与排版推导同一真源，新增依赖 `aimio-config → aimio-markdown`）。
  - `render/typography.rs`：`TextSpec/HeadingSpec/CodeSpec/TableSpec/MathSpec/QuoteSpec/ListSpec/PageSpec/Typography`、`TYPOGRAPHY`、`from_reading`（用核心 clamp）/`scaled`/`heading`/`heading_at`；测试随迁入。
  - `render/colors.rs`：`DocumentColors`、`SyntaxColors`（21 类 `TokenKind` 映射）、`CalloutKind`（重导出 `document::callout::CalloutKind`，删除 app 重复枚举）、`CalloutTone`/`callout_tone`、亮暗调色板常量；`render/diagram.rs`：`DiagramSpec`、`DiagramColors`、`diagram_colors`；颜色统一用 `scene::Color`（补 `Color::hex`/`alpha`，数学口径同 cpui `Color::hex`）。
  - `render/highlight/`：原 app `preview/highlight/**`（语言表/词法/缓存，13 文件 3,830 行）迁入并公开 `Language/LineState/Token/TokenKind/HighlightCache/highlight_source/highlight_line/language_label/resolve_fence`；app `preview/highlight/mod.rs` 仅重导出（含 `#[cfg(test)]` 的 `highlight_source`）。
- **app 适配层**：`preview/typography.rs` 重导出核心规格 + 保留 `ReadingStyle`（cpui Color/Align 上下文，`new`/`with_defaults`）；`preview/document_theme.rs` 删除本地调色板/规格常量与枚举定义，保留 cpui 版 `DocumentColors`/`SyntaxColors`/`CalloutTone` 映射（`to_cpui`）与 `App::{typography,reading_style,reading_style_key}`；`preview/diagram_theme.rs` 保留 cpui 版 `DiagramColors`/`diagram_colors` 映射，`DiagramSpec` 重导出核心。app 调用方路径与类型名不变。
- **证据**：`cargo tree -p aimio-markdown` 仍仅 `markdown → unicode-id`；`aimio-markdown` 单测 41 通过（含迁移高亮/规格/调色板/阅读偏好测试）；`cargo test --workspace --locked` 全过（app lib 442，原高亮 14 测试随实现迁核心计数）；双路径截图门禁 `base_matches_legacy_reading_screenshots` / `base_translation_matches_legacy_screenshots` / `base_thumbnail_matches_legacy_screenshot` 通过（零可见差异，已知边界不变）；`probe_cache_performance_200kb_and_1mb` 200KB steady 1.30ms/滚动 0.93ms、1MB steady 5.98ms/滚动 5.81ms（同量级，无劣化）；fmt/clippy/check-size/check-secrets 全绿。
- **未改/移交**：`md_base` 排版与 `preview/{math,mermaid,md_image,html,table,inline_text}` 等 L3/L4 纯逻辑尚未迁入（M2b/M2c）；`ReadingStyle`/cpui 颜色适配副本属 M2b/M2c 收口项；占位文案键经 `Localizer` 与 L4 Scene 出口同 M2c。

### M2b 实施方案（2026-12-21）

- **核心 `typeset/`（L3，零 UI）**：
  - `types.rs`：`DisplayOptions`/`MarkVisibility`/`BlockUiState`/`UiState`/`ActionKey`/`DisplayKey`/`Item`/`Span`/`LaidLine`/`LaidBlock`/`LaidDoc`/`ModelMap`/`LeafBox`/`ScrollRegion`/`Hit`；几何/颜色/字体改用核心 `scene::{Rect, Color, FontSpec, Align, Corners, IconName}`；媒体项（`Item::{Math,Mermaid,Image}`、`Span.math`）携带不透明 `MediaHandle`（`ports::MediaHandle`，类型擦除 `Rc<dyn Any>`；M2c `Item → Scene` 时收口为 `DrawOp`/`AssetId`）。
  - `style.rs`：`RenderStyle`（核心 `DocumentColors`+`Typography`+`still`/`strike`/`ui_foreground`），app 由 `ReadingStyle` 映射而来。
  - `inline.rs`/`inline_spans.rs`/`inline_html.rs`/`inline_query.rs`/`math_inline.rs`/`math_inline_source.rs`/`wrap.rs`：唯一 `InlineFlow`（富文本 runs/对象 → spans → UAX#14 折行/标点挤压/禁则 → 行盒/绘制项/模型映射）；`wrap_styled` 从 app `preview/inline_text/wrap.rs` 迁入核心（核心新增纯 Unicode 依赖 `icu_segmenter`/`unicode-segmentation`）。
  - `layout.rs`/`blocks.rs`/`blocks_table.rs`/`code.rs`/`html.rs`/`html_table.rs`/`images.rs`/`scroll_clip.rs`：唯一 `BlockFlow` 与各块族（段落/标题/列表/表格/代码/公式/图表/HTML/图片/frontmatter/脚注/引用/callout/源码回退）；`html.rs`/`html_table.rs` 复用核心 `html/` 片段解析树。
  - `html/`：`parse.rs`/`build.rs`（含单测）/`align.rs` 纯解析与布局树从 app `preview/html` 迁入核心；`html_blocks`/`HtmlCache`/`track_align`（返回核心 `Align`）在核心。
  - `cache.rs`/`cache_estimate.rs`：块级缓存/局部重排/窗口化/离屏估算/滚动裁剪（核心 `LayoutCache` 持 `HighlightCache`/`HtmlCache`）。
  - 纯函数归核心并供 app 旧预览重导出（避免漂移）：`table.rs`（`column_weights`/`layout_widths`/`total_width`）、`list.rs`（`ordered_label`）、`callout.rs`（`parse_callout_head`/默认标题键/图标名）、`footnote.rs`（前缀常量/`superscript`）、`quote.rs`（`quoted_head`）、`image.rs`（`resolve_image`/`image_corner_radius`）。
- **端口扩展（`ports.rs`）**：`TextEngine` 仍以 `FontSpec`/`FontMetrics` 表达（`FontSpec` 增 `tabular_nums` 与 `ui`/`mono`/`weight`/`italic`/`tabular_nums` 构造；`FontMetrics` 增 `x_height`/`cap_height`/`cell`）；`MediaProvider` 增 `load_image`/`image_error`（本地/data/远程缓存与解码由 app 承担，远程需求仍经 app 轮询注入）、`layout_math`（TeX 引擎留 app）、`layout_mermaid`（图表引擎留 app，错误文案经 app 本地化）；`Localizer::text(key)` 提供文案键（callout 默认标题/代码胶囊/表格复制）。`LayoutCache::layout` 接受 `LayoutEnv { style, text, media, localizer, width, base_path, scale_factor, options }` + `UiState` + 可选视口。
- **app 适配**：`md_base` 变薄门面（类型/函数重导出核心；`cache.rs` 为 `LayoutCache` 包装 + `CpuiText`/`AppMedia`/`AppLocalizer` 适配器；`paint.rs` 映射核心 Item → cpui 画布；`query.rs` 暂留 app 消费核心 `LaidDoc`，M2c 再迁 `query/`）；W2/W3 覆盖层调用面不变；旧 `preview` 共享纯函数/HTML 构树改为重导出核心。
- **范围边界（M2b 不做）**：TeX 解析/布局与 Mermaid 解析/布局引擎、图片解码/SVG/GIF/远程下载仍留 app 经 `MediaProvider`；`Item → Scene`/`PaintBackend`/查询迁移/覆盖层切场景/结构守卫完整版归 M2c；`query.rs` 的 `cpui::Rect` 返回面在 M2c 收口。

### M2b 落地记录（2026-12-21）

- **核心 `typeset/`（零 UI/零 cpui）**：
  - `types.rs`/`style.rs`：`RenderStyle`（核心 `DocumentColors`+`Typography`+`still`/`strike`/`ui_foreground`）与 `DisplayOptions`/`UiState`/`DisplayKey`/`Item`/`Span`/`LaidDoc` 等；几何/颜色/字体用 `scene::{Rect, Color, FontSpec, Corners, IconName, Align}`（`FontSpec` 增 `tabular_nums` 与 `ui`/`mono`/`weight`/`italic`/`tabular_nums`；`FontMetrics` 增 `x_height`/`cap_height`/`cell`）。
  - `inline.rs`/`inline_spans.rs`/`inline_html.rs`/`inline_query.rs`/`math_inline.rs`/`math_inline_source.rs`/`wrap.rs`：唯一 `InlineFlow`（富文本 runs/对象 → spans → UAX#14 断行/标点挤压/禁则 → 行盒/绘制项/模型映射）；`wrap_styled` 从 app `preview/inline_text/wrap.rs` 迁入核心（核心依赖新增纯 Unicode `icu_segmenter`/`unicode-segmentation`）。
  - `layout.rs`/`blocks.rs`/`blocks_table.rs`/`code.rs`/`html_layout.rs`/`html_table.rs`/`images.rs`/`scroll_clip.rs`/`cache.rs`/`cache_estimate.rs`：唯一 `BlockFlow` 与各块族、块级缓存/局部重排/窗口化/离屏估算/滚动裁剪；核心 `LayoutCache` 持 `HighlightCache`/`HtmlCache`，入口 `LayoutCache::layout(doc, &LayoutEnv, viewport, &UiState)`。
  - `html/`：原 app `preview/html/{parse,build,build_tests,align}` 的解析与布局树迁入核心（`HtmlCache`/`html_blocks`/`track_align` 返回核心 `Align`）；app 旧预览（`preview/html/mod.rs`、`img.rs`、`table.rs`、`preview/md_inline.rs` 等）改重导出/共用同一实现。
  - 纯函数归核心并由 app 旧预览重导出：`table.rs`（`column_weights`/`layout_widths`/`total_width`）、`list.rs`（`ordered_label`）、`callout.rs`（`parse_callout_head`/`default_title_key`/`icon`）、`footnote.rs`（前缀常量/`superscript`）、`quote.rs`（`quoted_head`）、`image.rs`（`resolve_image`/`image_corner_radius`/`html_image_width`）。
- **端口（`ports.rs`）**：`TextEngine` 以 `FontSpec`/`FontMetrics` 表达；`MediaProvider::{load_image, image_error, layout_math, layout_mermaid}`（图片解码/缓存/远程需求、TeX 公式布局、Mermaid 布局与错误文案由 app 适配器承担；媒体内容经 `MediaHandle` 不透明句柄传递，M2c `Item → Scene` 时收口）；`Localizer::text(key)` 提供 callout 默认标题/代码胶囊/表格复制文案键。
- **app 适配/门面**：`md_base` 文件从 22 个缩至 7 个（`mod.rs`/`cache.rs`/`paint.rs`/`query.rs`/`types.rs`/`tests.rs`/`shadow_tests.rs`）；`cache.rs` 为 `LayoutCache` 包装 + `CpuiText`/`Host`（`MediaProvider`）/`Strings`（`Localizer`）适配器；`paint.rs` 映射核心 Item → cpui 画布（媒体句柄 `downcast` 还原 app `MathBox`/`DiagramLayout`/`ImageContent`）；`query.rs` 暂留 app 消费核心 `LaidDoc`（返回 `cpui::Rect`，M2c 再迁 `query/`）；W2/W3 覆盖层仅适配字段名/媒体句柄，调用面与行为不变；`reading_base/overlay.rs` 超 600 行拆出 `image_layer.rs`。
- **证据**：`cargo tree -p aimio-markdown --depth 1` 仅 `icu_segmenter`/`markdown`/`unicode-segmentation`（无 cpui/aimio-app）；`aimio-markdown` 单测 52（含迁入 core 的 html parse/build 11 条测试）+ 集成 `semantic_normalize` 22 + `dependency_guard` 4（`render`/`typeset` 纳入禁读 `parse` AST 守卫）+ 新增 `typeset_flow` 3 条独立端口测试；`cargo test --workspace --locked` 全过（app lib 431，较 M2a 少 11 为 html parse/build 测试随实现迁核心）；三组双路径截图门禁 `base_matches_legacy_reading_screenshots`（0.34s）/`base_translation_matches_legacy_screenshots`（9.04s）/`base_thumbnail_matches_legacy_screenshot`（0.05s）通过、零可见差异；`md_base::shadow_tests::shadow_preview_vs_base_corpus` 0 mismatch；`probe_cache_performance_200kb_and_1mb`（复测）200KB steady 1.00ms/滚动 0.94ms、1MB steady 5.50ms/滚动 5.92ms（同量级）；fmt/clippy `-D warnings`/check-size/check-secrets 全绿。
- **遗留/移交 M2c**：`Item → Scene`/`HitRegion`/`A11yNode`、`PaintBackend`/`Localizer` 场景出口、`query.rs` 迁核心、覆盖层切换、结构守卫完整版；TeX/Mermaid 引擎与图片解码核心化按 M3 媒体管线排期；`ReadingStyle`（cpui 字段）与 app `DocumentColors`/`SyntaxColors`/`DiagramColors` 映射副本留作过渡适配层，M2c 消费核心场景后收口。

### M2c 实施方案（2026-12-21）

- **核心 L4 场景出口（`scene/`）**：
  - `DrawOp` 原语补齐并统一：`Text`/`Rect`（`RectOp { rect, fill, border, corners }`，`inside` 描边几何在生成时换算；`BorderSpec` 增 `round` 表达圆角端帽/连接）/`Circle`/`Vector`/`Icon`（`IconName` + `native` 区分语义矢量与原生图标）/`Image`/`Math`/`Diagram`/`Clip`；`ImageOp`/`MathOp`/`DiagramOp` 仅携带 `AssetId`。
  - `Scene` 增资产表 `assets: Vec<MediaHandle>` 与 `asset(AssetId)`；`MediaHandle` 收口为场景资产表内部载体（`DrawOp`/`HitRegion` 不暴露句柄），M3 媒体管线再以 `MediaStore` 替换。
  - `scene::build(laid, viewport, ui_state, localizer) -> Scene`：按旧绘制口径生成内容坐标 `ops`（含视口裁剪）、`hits: Vec<HitRegion>`（`Link`/`Task`/`Action`/`ImageLightbox`/`ScrollRegion`，交互项经 `a11y: Option<usize>` 关联无障碍节点）、`a11y: Vec<A11yNode>`（叶/标签/公式/图表/图片/控件，Task 与 Action 文案经 `Localizer`）。`HitPayload::Action` 携带 `ActionKind`/`BlockId`/复制载荷；`HitPayload::ScrollRegion` 携带 `BlockId`/`content_w`；`HitPayload::Link` 携带下划线样式；`HitPayload::ImageLightbox` 携带 `AssetId`/`alt`/`source`。
  - `ActionKind` 归 `scene`（`typeset` 重导出保持调用面）。`Localizer` 端口增 `text_with(key, arg)`（任务切换无障碍文案）。
- **核心查询（`query/`）**：命中/光标/选区矩形/选区文本/词与叶范围/链接与任务命中/块定位/交互块悬停/大纲 tops/跳转几何/命中区查询；几何用核心 `scene::{Point, Rect}`，测量经 `TextEngine`；`query` 纳入禁读 `parse` AST 守卫。
- **app 适配与覆盖层切换**：
  - `md_base/paint.rs` 变为 `PaintBackend` 适配器 `CpuiPaint`：按 `Scene.ops` 在 cpui 画布绘制非媒体原语，统一定位并绘制图片/GIF/SVG 元素（含静态缩略首帧、阴影/圆角裁剪；GIF 推进在适配器内），公式/图表经资产句柄还原 `MathBox`/`DiagramLayout` 绘制；`open_image_lightbox` 从场景资产打开 lightbox；不再由阅读覆盖层区分图片类型。
  - `workspace/reading_base` 改消费 `Scene`：覆盖层用 `scene.hits`/`scene.a11y` 声明交互与无障碍控件，选区/拖选/词叶/复制/大纲定位改调核心 `query`；删除 app `md_base/query.rs` 与 `reading_base/image_layer.rs`，移除 app 侧查询/悬停几何实现。
  - `gallery/thumb/base_render.rs` 改消费 `Scene` + `PaintBackend`（静态模式）与 `Scene.a11y`；`translate_base`/`render_document` 调用面保持兼容；`md_base` 仅剩缓存端口适配、场景生成门面与绘制适配器。
- **结构守卫初版**：核心 `dependency_guard` 扩至 `query`；新增 app 侧源码守卫测试：阅读/缩略覆盖层不得再消费 `Item`/`MediaHandle` 或绘制图片，app 非旧预览区不得定义查询/排版几何函数，`md_base/query.rs` 删除。
- **范围边界（M2c 不做）**：TeX/Mermaid 引擎与图片解码核心化、媒体请求登记迁 `Scene` 按 M3 媒体管线排期；旧 `preview` 冻结保留供双路径回退/W5 删除；`ReadingStyle`（cpui 适配）继续服务旧预览兼容。

### M2c 落地记录（2026-12-21）

- **核心 L4 `scene/`**：
  - `DrawOp` 补齐 `Rect`（统一 fill/border/`Corners`；`BorderSpec` 增 `round`，`inside` 描边换算在核心生成时完成）/`Circle`/`Vector`/`Icon`（`IconName`+`native`）/`Image`/`Math`/`Diagram`/`Clip`；`ImageOp`/`MathOp`/`DiagramOp`/`HitPayload::ImageLightbox` 只携带 `AssetId`。
  - `Scene` 增 `assets: Vec<MediaHandle>` 与 `Scene::asset(AssetId)`；`MediaHandle` 实现指针相等 `PartialEq/Eq`，收口为场景资产表内部载体（`DrawOp`/`HitRegion` 不暴露句柄）；`Scene.media_requests` 保留给 M3 媒体管线（远程需求仍由 app `LayoutCache::remote_wanted` 登记）。
  - `scene/build.rs::build(laid, viewport, ui_state, localizer)`：按旧绘制裁剪口径输出内容坐标 `ops`（Text/Rect/Circle/Vector/Icon/Image/Math/Diagram），按 `VIEWPORT_OVERSCAN=240` 输出 `hits`（`Link` 带下划线样式、`Task` 带 scope/checked/start、`Action` 带 `ActionKind`/scope/复制载荷、`ImageLightbox` 带 asset/alt/source、`ScrollRegion` 带 scope/content_w；交互项以 `a11y: Option<usize>` 关联）与 `a11y`（叶/标签/公式/图表/图片 Label/Image、任务 Checkbox 经 `Localizer::text_with("preview-task-toggle", …)`、胶囊 Button 按 `UiState` 选键经 `Localizer::text`）。`ActionKind` 归 `scene`（`typeset::ActionKind` 重导出保持调用面）。
  - `HitPayload` 改类型化载荷（去 `Eq` 以携带颜色/几何）；`Localizer` 增 `text_with(key, arg)` 默认实现。
- **核心 `query/`**：`hit_test`/`caret_rect`/`selection_rects`/`text_selection_rects`/`selection_text`/`block_text`/`link_at`/`task_at`/`word_range`/`word_range_hit`/`leaf_range_hit`/`block_at`/`interactive_block_at`/`outline_tops`/`jump_geometry`/`hit_region_at`/`hit_is_control`；几何 `scene::Point/Rect`，测量经 `TextEngine`；`query` 纳入 `semantic_scene_and_ports_do_not_read_parse_ast` 守卫。
- **app 适配/覆盖层切换**：
  - `md_base/paint.rs` 改为 `PaintBackend` 适配器 `CpuiPaint` + `PaintConfig { width, height, offset, z, shadow, still, passive, gifs }`：`paint` 先在主画布绘制非媒体 `DrawOp`（文本基线/矩形/圆/矢量/图标/公式/图表，媒体经资产表 downcast `MathBox`/`DiagramLayout`），再按 `Scene.ops` 统一声明图片/GIF/SVG 元素（圆角裁剪/阴影/静态首帧/GIF 推进）；`open_image_lightbox` 从场景资产打开 lightbox；`a11y_role` 映射核心角色。删除 `preview/md_image/item_static.rs` 与 `reading_base/image_layer.rs`。
  - `workspace/reading_base`：`render_document` 生成 `Scene` 后经 `CpuiPaint` 绘制；`overlay.rs` 消费 `Scene.hits/a11y` 声明滚动/交互/无障碍控件并转发链接/任务/胶囊/图片点击；选区高亮/拖选/词叶/复制/悬停块/大纲跳转改调核心 `query`；`reading_base/mod.rs` 的 app 查询函数全部移除；`gallery/thumb/base_render.rs` 改消费 `Scene` + `PaintBackend`（`still=true, passive=true`）+ `Scene.a11y`（Label/Image）；`translate_base`/`render_document` 调用面保持兼容；`md_base/query.rs` 删除，`md_base` 仅剩缓存端口适配/场景生成门面/绘制适配/类型重导出。
- **结构守卫初版**：核心 `tests/dependency_guard.rs` AST 守卫加入 `query`；新增 app `tests/structure_guard.rs`（2 条）：`md_base/query.rs` 不得回潮、`md_base` 不得定义查询/排版几何函数、阅读/缩略覆盖层不得出现 `Item::`/`MediaHandle`/`downcast`/`ImageContent`/图片绘制调用与旧查询函数、必须调用 `md_base::scene` 与 `PaintBackend::paint`。
- **测试与证据**：
  - `cargo tree -p aimio-markdown --depth 1` 仍仅 `icu_segmenter`/`markdown`/`unicode-segmentation`（无 cpui/aimio-app）。
  - 新增核心独立测试 `tests/scene_query_flow.rs` 3 条（Scene/DrawOp/HitRegion/A11yNode+资产表+Localizer 文案、模型↔光标/选区/词叶范围、大纲/估算跳转/交互块）；`aimio-markdown` 全量测试（单测+`semantic_normalize` 22+`dependency_guard` 4+`typeset_flow` 3+`scene_query_flow` 3+doctest 1）通过。
  - `cargo test --workspace --locked --offline` 全过（app 库 431 + 新增 `structure_guard` 2；三组双路径截图门禁通过、既有差异边界不变：`base_matches_legacy_reading_screenshots`/`base_translation_matches_legacy_screenshots`/`base_thumbnail_matches_legacy_screenshot`；`base_badge_rows_flow_like_legacy` 与阅读交互/缩略点击测试全过；`shadow_preview_vs_base_corpus` 0 mismatch）。
  - `probe_cache_performance_200kb_and_1mb`（单独复测）200KB steady 1.00ms/滚动 0.96ms；1MB steady 6.30ms/滚动 6.06ms（同量级，排版实现未改）。
  - 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`、`scripts/check-secrets` 全绿。
- **范围边界/移交**：TeX/Mermaid 引擎与图片解码核心化、`MediaRequest` 登记并入 `Scene` 按 M3 媒体管线排期；`ReadingStyle`（cpui 字段）继续服务旧预览回退路径，核心场景/绘制路径已只消费核心 `RenderStyle`/`Scene`；旧 `preview` 与 `richtext` 编辑页待 W5/M4 清理；图片空 alt 的无障碍名沿用 `Scene` 原名（SVG 空 alt 旧为 "SVG" 的差异留 M3 媒体分类统一）。

### M3 实施方案（2026-12-21）

- **L1 投影与 HTML 唯一解析**：`semantic` 保持纯 `SemanticDoc` 等价输出，同时产出带源位置/模型路径的 `LayoutGroup`/`LayoutBlock`/`LayoutFamily`/`LayoutCell` 与 `SourcedInline`/`InlineSource`/`SourcePiece`；`semantic::html` 公开为唯一 HTML 解析/构树/`HtmlCache` 实现，删除 `typeset::html`（重复解析/构树）；app 旧 `preview/html` 只消费 `semantic::html` 类型与缓存。
- **L3 行内/图片/表格单一入口**：`typeset` 消费 `FlatInline`（`inline_flat`）与 `LayoutGroup`，删除 `layout_paragraph_with_images`/`layout_mixed_paragraph`/`layout_html`/`layout_image_flow`/`html_layout`/`html_table`。段落内连续图片（含链接包图/HTML `<img>`/徽标链）与 HTML 展开组图片共用唯一 `layout_image_row`（横向居中/行宽换行/行内垂直居中），可见文字/公式走 `InlineFlow`，段间 6z；块图 `layout_image_block` 保留 alt 题注（Markdown 独立图有题注、HTML `<img>` 无题注沿用旧预览基线）；`LayoutTable{from_html}` 统一 GFM/HTML 表格列宽/行高/单元格图文/复制胶囊（HTML 表头不加粗、保留单元格 width/图片最小宽）。
- **媒体请求与占位统一**：L3 `LaidBlock.media_requests`（`MediaRequest{source,origin,format,target_px_width}`，同源合并取最大目标宽）→ `Scene.media_requests`（可见块合并）；app `LayoutCache::remote_wanted()` 从核心结果派生并过滤 Remote，`Host` 不再旁路登记。占位统一 block/compact 模板 + `image_error` 原因；空 alt 图片无障碍名统一 `image_a11y_name`（alt → 源 URL → `"image"`）。
- **守卫**：核心 `dependency_guard` 新增 `typeset_never_reads_source_forms`（去注释扫描禁 `RawHtml`/`OBJECT_CHAR`/`InlineObject`/`BlockKind`/`HtmlBlock`/`.runs`/`RichText`/`crate::parse`/`typeset::html`）与 `semantic_does_not_depend_on_l3_or_scene`；app `structure_guard` 新增旧布局函数/`typeset::html`/重复解析模块不得回潮断言。

### M3 落地记录（2026-12-21）

- **核心拆分（单文件 ≤600）**：`semantic/{source,html_bridge,inline_atoms,inline_build}.rs`（源位置投影/HTML 展开/行内原子与帧装配）、`typeset/{inline_flat,layout_flow,table_width}.rs`（展平行内/段落与 HTML 分段/统一列宽），`typeset/{layout,blocks_table,images,cache,cache_estimate,inline*,math_inline*}` 改消费 L1 投影；`semantic::html` 公开 `Block/Piece/ImageSpec/HtmlTable/HtmlCache/blocks_of/html_blocks/track_align`；`cache` 命中路径不再归一（保持性能），离屏估算按缓存键缓存；`scene::build` 合并 `media_requests`。
- **app 适配**：`preview/html/{mod,align,img,table,preview_text}.rs` 消费 `semantic::html`（`Align: Option`/`ImageSizing`/`Piece.link_title`）；`md_base/cache.rs` 删除 `Host.remote_wanted` 旁路，`remote_wanted()` 从 `laid.blocks` 派生；`diagrams_images`/`html_table` 等行为保持。
- **测试**：核心新增 `tests/m3_image_pipeline.rs` 6 条（来源/格式/尺寸轴与亮暗 `<picture>`、Markdown/HTML/链接包图等价几何、段落连续图统一流/折行/占位、统一占位与空 alt A11y、表格单元 Px/GFM 图、`Scene.media_requests` 合并与缩放）；app 新增 `tests/readme_badges.rs` 离线夹具（记录来源：ArcMD README 顶部 logo/链接徽标行/`<sub>` + cc-haha cover/下载徽章/HTML 表格图；不联网、不写死本机参考仓路径）；守卫扩至 8+3 条。
- **证据**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline` 全绿（核心 lib 47 + `dependency_guard` 6 + `semantic_normalize` 22 + `typeset_flow` 3 + `scene_query_flow` 3 + `m3_image_pipeline` 6 + doctest 1；app lib 431 + `structure_guard` 3 + `readme_badges` 1 + 既有集成全过）；三组双路径截图门禁通过（既有边界不变）、`shadow_preview_vs_base_corpus` 0 mismatch；perf 200KB steady 981.76µs/滚动 965.22µs、1MB steady 7.97ms/滚动 5.35ms；`scripts/check-size`/`scripts/check-secrets` 全绿。
- **边界/移交**：TeX/Mermaid 引擎、图片解码/SVG/GIF/远程下载仍在 app 经 `MediaProvider`；旧 `preview` 冻结供回退/W5 删除；Markdown 块图题注 vs HTML `<img>` 无题注保留旧预览口径；M4（W4/W5）接编辑页核心化与旧路径清理。

### M4 实施方案（2026-12-21，W4 编辑收编 + W5 清理）

M4 体量大且触及编辑页（`richtext/` 约 1.5 万行：自算 layout/paint/几何 + 交互覆盖层），拆三批独立验证、上批门禁不过不进下批：

| 子批 | 范围 | 交付 | 通过门槛 |
|---|---|---|---|
| **M4a 核心编辑显示态** | `DisplayOptions.editing=true` 下 L1 编辑源码投影（`LayoutBlock.edit_source`）与 L3 源码框 + 预览（Math/HTML/Image/Frontmatter 折叠与展开/Mermaid 代码卡）；`semantic::html::preview_text` 迁核心；app 不改运行路径 | `semantic/source.rs` 编辑源码字段、`typeset/source_box.rs`、`semantic/html/preview_text.rs`；核心独立测试 `tests/m4_edit_display.rs` | 核心编辑态与编辑页现行显示态同规格；阅读态不变；`semantic_normalize` 22 条不变；核心零 cpui/零 app；全仓测试/守卫全绿 |
| **M4b 编辑页切换核心** | `richtext/` 删除自算 layout/paint/几何（`layout*.rs`/`table_layout.rs`/`layout_estimate.rs`/`geometry.rs`/`boxes.rs`/`image.rs` 绘制/`paint*.rs`/`preview.rs`），排版/绘制/查询改消费核心 `LayoutCache`/`LaidDoc`/`Scene`/`query`；编辑显示态参数（源码框/展开态/图片加载）经核心；保留交互覆盖层（输入/IME/撤销/菜单/斜杠/查找/工具栏/面板/chrome/横滚代理）并按核心几何定位；补齐编辑态代码卡按钮策略（复制常显、编辑页无折行切换）与表格/列表/callout/脚注/代码逐项对齐与影子几何对照 | `richtext/` 几何/绘制删改、`md_base` 门面扩展（核心编辑排版入口）、结构守卫扩充 | Phase-10/11 全部编辑交互回归 + 无障碍 + 三组双路径截图 + 编辑页截图/性能门禁（200KB/1MB 不劣于 Phase-11 基线）；锁↔解锁同块对齐（A1）；app 无第二套排版/几何缓存 |
| **M4c 显示标记开关 + W5 清理** | 新增「显示 Markdown 标记」显示参数（默认隐藏 + 设置›外观开关 + i18n）：L1 由 `RichDoc.source` + 块源范围投影标记片段（次要色），隐藏/显示两档参与同一排版缓存键；删旧预览回退路径（`preview::md_view::render_document`、`base_reading.enabled`、未用 `md_base` 残片/旧对齐测试）；结构守卫固化（app 不持几何/状态机，核心分层/禁读 AST，禁止第二套排版）；同步架构/AGENTS/roadmap/阶段报告 | 设置项与文案、L1/L3 标记投影、删除清单、守卫、报告 | W4 验收 A1~A12；全仓仅一套块排版/绘制；fmt/clippy/workspace tests/截图门禁/perf/check-size/check-secrets 全绿；所有者验收 |

M4a 边界：不改 app 编辑页运行路径与用户可见行为；编辑覆盖层切换与交互回归在 M4b；显示标记与旧预览清理在 M4c。`editing` 显示态参数与缓存键沿用 `DisplayOptions/BlockUiState`（`editing`、`frontmatter_open`）。

### M4a 落地记录（2026-12-21）

- **L1**：`semantic/source.rs::LayoutBlock` 增 `edit_source: Option<String>`（编辑显示态源码文本，`SemanticDoc` 等价不变）；`semantic/block.rs` 为 `HtmlBlock`（首块）/`Image` 填源码；`semantic/html/preview_text.rs` 迁入核心（原 app `preview/html/preview_text.rs` 重导出）；`scene::IconName` 增 `ChevronUp`（frontmatter 折叠按钮）。
- **L3**：新增 `typeset/source_box.rs`：`layout_math_source`（公式源码框 + 下方公式预览）、`layout_html_source`（HTML 源码框 + 纯文本预览，预览文本为装饰不写入模型文本）、`layout_image_source`（独占图源码框 + 图片预览/占位/alt 题注，按 card 宽只缩不放、远程不加载）、`layout_frontmatter_source`/`layout_frontmatter_summary_edit`、`layout_mermaid_code`（Mermaid 代码卡 + 预览/错误行）；`typeset/layout.rs` 在 `editing=true` 时按块族分派；`typeset/code.rs` 语言 pill 对 mermaid 显示 "Mermaid"；`typeset/blocks.rs::layout_math` 删除旧编辑分支（唯一源码框路径）。
- **app 适配**：`md_base/cache.rs::Strings` 补 `richtext-image-remote`/`richtext-image-failed`/`preview-image-loading`；`md_base/paint.rs` 映射 `ChevronUp`；`preview/html/preview_text.rs` 改重导出。app 编辑页路径未改、用户可见行为不变。
- **测试/证据**：新增 `tests/m4_edit_display.rs` 6 条（公式/HTML/图片/远程与失败占位/frontmatter 折叠展开/Mermaid 代码卡与错误）；`cargo test -p aimio-markdown --locked --offline` 全过（新增 6 + 既有 64）；`cargo check --workspace --locked --offline` 通过；fmt/clippy/workspace 全量测试/check-size 收尾复验。
- **边界/移交**：M4a 不改 app 编辑页运行路径；M4b 接编辑页切核心（删除 `richtext` 自算 layout/paint/几何 + 编辑态代码卡按钮策略/表格/callout/脚注逐项对齐与 UI 回归）；M4c 接显示标记开关与旧预览清理。

### M4b 落地记录（2026-12-21；历史记录，编辑专用 `edit/` 已由 M4d/ADR-0017 删除）

- **核心新增顶层 `edit/`**（`crates/aimio-markdown/src/edit/`，17 文件均 ≤600 行，零 UI/零 cpui/零 app，测量/媒体/文案只经 `TextEngine`/`MediaProvider`/`Localizer`）：
  - 展示投影：`display.rs`/`display_walk.rs`/`stamp.rs`（`DisplayBlock`/`DisplayKind`/`Marker`/`SourceKind`/`TableCellMeta`/`collect_display`/`callout_meta`/修订戳）。
  - 编辑叶排版与绘制项：`layout.rs`/`cache.rs`/`code.rs`/`items.rs`/`inline.rs`/`inline_query.rs`/`estimate.rs`。`EditLayout { blocks, cache, ys, content_h, tables, callouts, quote_bars, images }` 为整篇编辑排版状态；`EditLayout::ensure(&EditEnv, source_bytes, viewport, copied_code, now_ms, hscroll)` 按叶缓存、列宽/展开态/图片态/复制态失效，大文档 `HEAVY_DOC_BYTES` 离屏估算与滚入重排。
  - 几何与盒：`table.rs`（Gfm/HTML 列宽、行等高、单元格对齐与共享行顶、宽表横滚 offset clamp）、`boxes.rs`（`TableBox`/`CalloutBox`/`QuoteBar`）、`geometry.rs`（`find_display_block`/`doc_pos`/`caret_geom_in_block`/`caret_geom_state`/`task_item_at`/`hit_pos`/`block_selection`/`current_table_cell`）。
  - 图片与场景：`image.rs`（`ImageVisual`/`ImageGeometry`/`LayoutImage`/`resolve_visual`）；`scene.rs`/`scene_items.rs`（`edit::scene::build(&EditLayout, &EditEnv, viewport, selection_color, &overlays) -> Scene`、`BlockOverlays { selection, marks }`、`SearchMark`），按「callout 卡片/引用竖线/表格网格与滚动条 → 每块 `pre_items` → 查找高亮/选区 → `items` 文本/预览/图片/题注 → 媒体资产」输出 `DrawOp` 与 `Scene.assets`；选区与查找高亮始终在正文文本之下。
  - 编辑态对齐：代码卡语言 pill 与复制按钮常显（`copied` 反馈 Check + `code_copied_fill`、过期回 Copy）；行号槽；任务复选框与已删除线；列表标记（bullet/square/ring/number/task）；脚注上标数字/回链头；引用竖线与 callout 卡片头（图标/标题/32z 内边距）；表格网格/裁剪/横滚条；源码框与预览（Math/HTML/Image/Frontmatter/Mermaid 及错误行/远程与失败占位）；分隔线固定 25z。
- **app `richtext/` 切换核心**：
  - 删除 14 个自算模块：`boxes.rs`/`display.rs`/`display_meta.rs`/`display_stamp.rs`/`layout.rs`/`layout_inline.rs`/`layout_code.rs`/`layout_estimate.rs`/`table_layout.rs`/`geometry.rs`（原实现）/`image.rs`/`paint.rs`/`paint_inline.rs`/`paint_code.rs`/`paint_table.rs`（删除约 3,974 行）。
  - `RichEditorState` 内嵌 `layout: EditLayout` 并经 `Deref/DerefMut` 兼容 `blocks/cache/ys/tables/images` 既有访问；`mod.rs` 重导出核心 `boxes/display/estimate/image/inline/layout` 为薄别名；`render()` = `edit::collect_display` → `EditMedia`（公式/Mermaid 经 `PreviewCaches` 缓存）→ `EditLayout::ensure` → app `media::prepare_images`（保留 `ImageCache` 异步解码/视口 near 策略并写 `layout.images`）→ `edit::scene::build` → `md_base::paint_ops` → app `media::overlay`（消费 `DrawOp::Image` 经 `Scene::asset` 还原 `ImageContent`，位图 `custom_area` + `image_paints`、SVG canvas）→ app `overlay::paint_caret`（光标/IME 交互覆盖）。
  - 薄适配：`richtext/geometry.rs` 把 cpui `Font` 测量闭包转核心 `FontSpec` 闭包并转调 `edit::geometry`；`richtext/preview.rs` 只留 `PreviewCaches`（`MathCache`/`MermaidCache`）；`md_base/cache.rs` 增 `localizer()`/`cpui_font` 供 app 编辑层复用核心本地化与字体映射；`richtext/table_scroll.rs` 改消费核心 `TableBox` 几何。
  - 结构守卫：app `tests/structure_guard.rs` 增 1 条（共 4 条）`richtext_consumes_core_edit_layout_and_scene`：旧自算模块文件不存、`richtext/` 生产文件不得再定义 `compute_metrics`/`layout_positions`/`equalize_tables`/`paint_*`/`measure_range`/`wrap_text` 等自算符号；`richtext/mod.rs` 必须经 `EditLayout`/`edit::collect_display`/`edit::scene::build`，`media.rs` 经 `MediaProvider`/`DrawOp`，`geometry.rs` 经核心 `edit::geometry`，核心 `edit` 保持 boxes/layout/geometry/scene 模块。
  - app 其它清理：删除死重导出 `preview/html/preview_text.rs` 与 `preview/inline_text` 的 `wrap_styled` 外露（`layout_preview` 不再被编辑页使用）。
- **测试与证据**：
  - 核心新增 `tests/m4b_edit_layout.rs` 4 条（列表/任务/引用竖线/callout 高度/脚注/分隔线；代码卡 pill/复制按钮/行号与 copied 反馈失效；表格列宽/行等高/共享行顶/对齐/宽表 clamped 偏移；源码框/图片占位↔Ready/Mermaid 预览/选区与查找高亮在文本下/场景资产可还原）。
  - `cargo test --workspace --locked --offline` 全绿（app 库 431 含 `richtext::` 61 条 + `structure_guard` 4 条；三组双路径截图门禁、`shadow_preview_vs_base_corpus` 0 mismatch、`probe_cache_performance_200kb_and_1mb` 同过）；核心 `m4b_edit_layout` 4 条 + 既有核心测试全过。
  - `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`、`scripts/check-secrets` 全绿。
- **边界/移交**：M4b 不改阅读/翻译/缩略图路径；旧 `preview` 回退路径冻结保留；显示标记开关（`MarkVisibility`）与旧预览/W5 清理归 M4c。

### M4c 实施方案（2026-12-21，拆 M4c-1 显示标记开关 / M4c-2 旧预览清理）

M4c 体量大且分属两条独立验证面（显示参数/编辑交互 vs 旧路径删除），拆两批、各自门禁全过后提交：

| 子批 | 范围 | 交付 | 通过门槛 |
|---|---|---|---|
| **M4c-1 显示 Markdown 标记开关** | 配置 `show_markup`（默认 off）+ 设置 › 显示/文档行 + i18n；编辑页 `EditEnv`/`CachedLayout` 接 `MarkVisibility`（`DisplayOptions` 既有参数）；核心 `edit` 增加标记投影（标题前缀与行内样式/链接标记，次要色 `DocumentColors.caption`），展示文本 `BlockLayout.display_text` 独立于模型文本；光标/命中/选区/查找/行查询按模型偏移进出展示文本 | 配置/设置/文案、核心 `edit/markup.rs`、编辑页接线与几何转换、核心/设置/交互回归测试 | 默认隐藏外观不变；打开后标记以次要色显示、光标/选区/删除仍在正确模型位置；关闭恢复无残留移位；阅读/翻译/缩略图固定隐藏；fmt/clippy/workspace tests/截图门禁/check-size/check-secrets 全绿 |
| **M4c-2 旧预览清理（W5）** | 删旧预览回退路径（`preview::md_view::render_document`、`base_reading.enabled`、旧对齐/回退测试与 `md_base` 残片）、结构守卫固化（app 不持几何/状态机、禁止第二套排版）、阶段报告 | 删除清单与守卫、文档/架构/AGENTS/roadmap 同步、M4c 阶段报告 | 全仓仅一套块排版/绘制；全门禁通过；所有者验收 |

M4c-1 首期标记口径（已知边界登记）：编辑页 `mark_visibility=Shown` 时显示标题 `#` 前缀与行内标记（`**`/`*`/`~~`/`==`/反引号、链接 `[text](url)` 目标与引用式 `[text][id]`），颜色取 secondary `caption`；列表/任务/引用竖线/callout 卡片/代码卡（语言 pill+行号）/表格网格/脚注上标/源码框沿用既有图形化显示态，不重复叠加源码符号（`RichDoc.source` 原文写法如 `__` vs `**` 亦不还原，统一规范写法）；阅读/翻译/缩略图不消费该开关（始终 `MarkVisibility::Hidden`）。标记字符 `Synthetic`（无模型位置），不进入 `block.text`/模型偏移，命中/选区/查找模型范围与展示范围在核心 `edit::markup` 映射。

### M4c-1 落地记录（2026-12-21；历史记录：`edit/markup.rs` 已随 M4d 删除，显示标记开关暂停恢复）

- **配置/设置/i18n**：`aimio-config::Config` 增 `show_markup: bool`（默认 false；v7 缺字段按 `#[serde(default)]` 补齐，不升 `FORMAT_VERSION`）；设置 › 外观 › 文档在阅读偏好下方加「显示 Markdown 标记」开关（`settings-show-markup`/`-desc` 中英文），写回配置并落盘；测试覆盖默认关/缺字段/round-trip。
- **核心显示标记（`edit/markup.rs`）**：`DisplayBlock.markup: Vec<MarkupPiece>` 在 `collect_display` 末尾由块类型与行内 `runs` 合成规范标记（标题 `#`×level + 空格；粗体 `**`/斜体 `*`/删除线 `~~`/高亮 `==`/行内代码反引号；链接 `[` + `](url)`/`][id]`；相邻 run 按样式状态 diff 生成最少开闭标记；对象 run/独占图块/代码卡/源码框不叠加）；`MarkVisibility::Shown` 时 `inline_block_layout` 经 `markup::decorate` 把标记以 `DocumentColors.caption` 插入 `BlockLayout.display_text`（标记 span `model` 为空区间、`range` 指向展示标记），模型文本 `DisplayBlock.text` 不变；隐藏态 `display_text == block.text`。`BlockLayout` 增 `display_text`/`markup_shown`；`StyleSpan` 增 `model`（模型字节范围，与展示 `range` 分离）。
- **模型↔展示映射**：`edit/markup` 提供 `display_offset`/`display_range`/`model_offset`（仅 `markup_shown` 时插入标记，隐藏态恒等）；`edit::geometry` 的 `caret_geom_in_block`（改收 `block`）/`caret_geom_state`/`hit_pos` 及新增 `line_model_range`/`line_width_for_offset`/`hit_line_in_block`/`font_at_model` 统一按模型偏移进出；`edit::scene::build` 选区/查找高亮先把模型范围转展示范围再度量，仍在正文文本之下；`CachedLayout` 增 `mark_visibility`（开关切换自动重排；关闭恢复隐藏无残留）。
- **app 接线**：`RichEditorState.show_markup`（每帧从 `app.config.show_markup` 同步）写入 `EditEnv.mark_visibility`；覆盖层改调核心几何适配（`overlay` 光标字体、`navigate` 行首尾/上下行命中、`toolbar` 选区浮条行宽、`chrome`/`chrome_ui` 对象胶囊从 `StyleSpan.model` 取模型位置，矩形用 `display_text`）；阅读/翻译/缩略图仍 `DisplayOptions::default()`（固定 `Hidden`）。
- **测试/证据**：核心新增 `tests/m4c_show_markup.rs` 3 条（隐藏默认 + 展示标记/次要色/模型文本不变；光标/命中/行首尾/选区与查找高亮模型映射；开关切换缓存重排与关闭恢复）；app 新增 `settings::reading::tests::show_markup_switch_updates_config_and_persists` 与 `richtext::tests_m4c` 2 条（设置驱动编辑页标记态/关闭恢复、Shown 下 End/输入/退格仍按模型偏移）；config 新增 `show_markup_defaults_off_and_round_trips`。`cargo test --workspace --locked --offline` 全绿（app 库 434 含 `richtext::` 63 条 + `structure_guard` 4；核心 `m4c_show_markup` 3 + `m4b_edit_layout` 4 + 既有全过；三组双路径截图门禁/shadow/perf 通过）；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`scripts/check-size`、`scripts/check-secrets` 全绿。
- **边界/移交**：首期仅标题前缀与行内样式/链接标记；列表/任务/引用竖线/callout/代码卡/表格网格/脚注上标/源码框沿用既有图形显示态（不重复叠源码符号），不还原原文写法（`__`/`*` 等价形式）；M4c-2 接旧预览回退清理（W5）+ 守卫固化 + 阶段报告。

### M4c-2 落地记录（2026-12-21）

- **回退开关与旧路径删除**：删除 `ReadingBase.enabled`（原 `AIMIO_MD_LEGACY_PREVIEW` 决定）与旧预览渲染分支。阅读 `workspace/panes.rs::reading_body` 无条件 `reading_base::render_document`（删除 `source_doc` 分支与 `block_window`/`code_session`/`math_cache`/`mermaid_cache`/`image_cache` 旧通道）；译文 `translate/translate_view.rs` 只保留 `StreamingBlock`/`estimate_row` 并转交 `translate_base::render`，删除旧 `md_view::render_markdown`/`RowWindow`/`row_docs` 分支；`translate_base.rs` 改取 `App.gifs`；缩略 `gallery/thumb/state.rs` 删除 `ThumbParams.base_enabled`/旧 `render.rs` 调用与 `ThumbStore` 旧会话字段，无条件 `base_render::render_base`；`ThumbDoc` 只留 `doc`/`rich`/`cache`。
- **app 状态清理**：`App` 删除 `block_window`/`translation_window`/`row_docs`/`code_session`/`math_cache`/`mermaid_cache`/`heights_for`，新增 `gifs: GifPlayer`；`translate/mod.rs`、`workspace/document.rs`、`gallery/{mod,snapshot}.rs` 同步。
- **删除清单**：`preview/{md_view.rs,md_view_tests.rs,md_window.rs,md_extra.rs,link_action.rs,md_inline.rs,md_list.rs,table.rs,table_tests.rs,callout.rs,code.rs,html/,inline_text/,math/inline*.rs}`、`gallery/thumb/render.rs`、`md_base/shadow_tests.rs`、`richtext/tests_baseline.rs`。**保留共享支撑**：`preview/{mod,body_width,document_theme,typography,diagram_theme,fonts,footnote,highlight,lightbox,math,md_image,mermaid}`；链接语义 `LinkClick`/`OutlineMap`/`click_link`/`open_in_browser` 迁 `workspace/reading_base/action.rs`；`footnote.rs` 只留 `FootnoteIndex` 与常量。旧渲染死代码同步收口：`ui/buttons.rs` 删 `PillStyle`/`pill_button`，`ReadingStyle` 删 `block_align`/`list_depth`，`md_image/remote.rs` 删旧 `render`（测试改调 `poll`），`md_image/mod.rs` 删旧 `render_image*`/`ImageOptions`/`render_placeholder`，`mermaid/mod.rs` 删旧 `render_block`/`layout_preview`/`paint::draw`，`math/mod.rs` 删旧行内缓存/`has_inline_math`/`render_block`。
- **守卫固化**：app `tests/structure_guard.rs` 更新旧 `preview/html` 门面断言并新增 `legacy_preview_fallback_and_second_layout_stay_deleted`（旧模块文件不得存在；源码禁现回退开关/旧渲染符号；阅读/译文/缩略入口唯一走基座）；结构守卫 5 条。核心 `tests/dependency_guard.rs` 新增 `edit_respects_core_layers_and_lower_layers_never_depend_on_edit`（`edit` 禁读 `crate::parse`；`parse/document/semantic/render/typeset/scene/query/ports` 禁引 `crate::edit`）；依赖守卫 7 条。
- **测试**：退役旧双路径对齐测试（`base_matches_legacy_reading_screenshots`、`base_badge_rows_flow_like_legacy`、`base_translation_matches_legacy_screenshots`、`base_thumbnail_matches_legacy_screenshot`、`shadow_preview_vs_base_corpus`、`richtext::tests_baseline`）；保留/改写阅读、译文、缩略行为回归与 `remote_tests`（改调 `poll`：静态只读不下载、超预算双图常驻、宽度升级、预算淘汰、在飞上限）；`gif` 测试去掉回退开关切换。
- **证据**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、`cargo test --workspace --locked --offline`（app lib 395 passed + `structure_guard` 5 + 全部集成测试；核心 lib 47 + `dependency_guard` 7 + 既有集成全过）、`scripts/check-size`、`scripts/check-secrets` 全绿。阶段报告与删除明细见 [m4c-report.md](m4c-report.md)。
- **边界/移交**：核心 M0~M4 收口完成；所有者实机走查（M4b/M4c-1 编辑页与 M4c-2 阅读/译文/缩略图）待做；安装版待验收后按授权构建；P1~P4 后端域按 [03 清单](03-app-backend-extraction-inventory.md) 排期；TeX/Mermaid/图片引擎仍留 `preview/` 端口适配层（ADR-0015 边界）。

### M4d 修订落地记录：编辑显示层统一基座（2026-12-21）

- **方向修订（ADR-0017）**：所有者指出编辑页不得自造渲染排版——基座显示什么样，编辑页就应一比一；图片/网络图/徽标等所有元素按预览显示，不得隐藏成源码；第一轮只做基础文本类编辑（公式/图表现有源码+渲染同显暂保留），属性块编辑后期重设计。M4b 的编辑专用排版层 `edit/` 判定为方法错误，整体删除。
- **删除**：核心 `src/edit/`（17 文件约 5,300 行：展示投影/叶布局/绘制项/表格/callout/图片/源码框/标记/几何/场景/缓存）与 `lib.rs` 的 `pub mod edit`；核心测试 `m4b_edit_layout.rs`/`m4c_show_markup.rs`；`dependency_guard` 删除 edit 守卫（6 条）。app `richtext/` 删除 `geometry`/`media`/`preview`/`chrome`/`chrome_ui`/`find`/`menu`/`menu_groups`/`slash`/`toolbar`/`table_scroll`/`callout_panel`/`inline_panels`/`link_panel`/`navigate`/`popup` 及旧测试；`preview/md_image/cache.rs` 与 `App.image_cache`；`paint_layer` 编辑位图分支；`settings` 显示标记开关；`ui/menu_system` 未用 `is_open_on`/`custom_item`。
- **基座保留/收窄**：`typeset/source_box.rs` 仅保留 MathBlock/Mermaid 的源码+渲染同显（删除 HTML/Image/frontmatter 源码框；`layout.rs` HTML 编辑源码框分支删除）；图片/HTML/frontmatter/代码/表格/callout/列表/引用/脚注全部按阅读唯一排版。新增 `md_base::paint_media`（仅媒体元素叠加）。`query/caret.rs` 提供可编辑判定/选区范围/点击命中/左右上下/Home/End/光标框（只消费 `RichDoc`/`LaidDoc`，不排版）。公式/Mermaid 源码框仍可经 `RichEditor::edit_source_block` 编辑。
- **app 编辑页**：`richtext/` 收敛为最小交互覆盖层（`mod`/`bridge`/`overlay`/`input`/`input_source`/`clipboard`/`command`/`tests`）：显示走 `LayoutCache`（`editing=true`）→ `scene` → `paint_ops` + `paint_media`，远程图片/图片解码复用基座；选区/光标/IME 覆盖层用 `query::{selection_rects, caret_rect}`；输入/导航/剪贴板/撤销/格式/块转换按基础文本与公式源码框门控；属性块只读。`tests.rs` 6 条、`structure_guard` 5 条（`richtext_uses_base_scene_and_has_no_self_layout` 取代 M4b 守卫）。
- **测试/证据**：核心 `tests/m4_edit_display.rs` 4 条（Math/Mermaid 源码+预览；图片/远程图片/HTML/frontmatter 编辑态与阅读一致；可编辑范围/导航/选区）；app lib 329（含 `richtext::` 6）+ `structure_guard` 5；fmt/clippy `-D warnings`/workspace tests/check-size/check-secrets 全绿；离屏截图对照 `翻译演示.md` 编辑页与预览页布局一致、`排版语法演示.md` 引用/列表/代码卡一致，Mermaid 保留源码+渲染同显（本地 `tmp/shots/m4d/`，不入库）；所有者 2026-12-21 实机验收通过，安装版 `dist/aimio-md-0.1.0-setup.exe` 已构建（0.1.0 未升）。
- **移交 backlog**：属性块编辑重设计（代码/表格/callout/图片/HTML/frontmatter/脚注基于基座 `Scene` 命中 + `query` + 事务）；公式/图表细化；显示 Markdown 标记开关在基座重建后恢复（`Config.show_markup` 字段保留暂不生效）；查找替换/链接面板/右键菜单/斜杠/选区工具栏/表格横滚/悬停按钮/图片 lightbox 等按需恢复；详见 [m4d-report.md](m4d-report.md) 与 roadmap §3。
