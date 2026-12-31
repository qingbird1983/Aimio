# Phase-29 设计稿 00：源码单一真源与统一编辑坐标

- 状态：草稿
- 日期：2026-12-31
- 关联：[Phase-29 方案](../../plans/phase-29-unified-source-truth.md) · [ADR-0023](../../adr/ADR-0023-single-live-document-preview-baseline.md)（本稿修订其"唯一活文档"的落位）· [ADR-0016](../../adr/ADR-0016-ui-only-app-backend-core.md) · [ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md) · [research/46](../../research/46-winc-unified-editor-refactor-evaluation.md) · [research/24](../../research/24-wysiwyg-editor-references.md) · [standards/11](../../standards/11-backend-first.md)
- 何时读：实现/评审 Phase-29 任一米尔石（源码真源、`SourceMap`、统一选区、文本编辑内核、`editing` 分支清理、分栏选区同步）之前。

## 背景

当前用户可见症状都出自底层同一组分裂（详见 [research/46](../../research/46-winc-unified-editor-refactor-evaluation.md) §事实与数据）：

| 症状 | 底层事实 |
|---|---|
| 源码编辑器光标/点击落点压文字、不准 | 源码视图自算宽度（ASCII 按固定 `cell`、非 ASCII 逐字 `measure` 之和，`aimio-editor/src/layout.rs`），绘制却按分段 shaping 画（`editor/view/paint.rs`）；位置与磁盘字形不是同一测量 |
| 所见即所得与预览对不上 | `semantic/block.rs` 14 处、`typeset/*` 十余处 `editing` 分支改变块内容/块高（公式/Mermaid 源码同显、源码卡、frontmatter 展开、表格编辑态等）；ADR-0023 只统一了 `RichDoc` + `LayoutCache`，没统一"编辑态几何" |
| 源码框不是源码编辑器那一块 | 源码框走 `richtext/input_source.rs` → `RichEditor::edit_source_block`（RichDoc 块字段事务）+ `typeset/source_box.rs` 排版；源码编辑器是另一套 `EditorState` + `App.editor`；两者输入、选区、撤销、排版各一套 |
| 切换/分栏光标乱跳、分栏右栏不能落光标 | 两套编辑状态（`RichDoc` 活文档 + `App.editor` 字符串）、两套光标坐标（`DocPos` 与源字节）、两套选区/历史；切换靠 `from_source` 重导入；分栏右栏是只读阅读页且只有简化 `(BlockId, usize)` 选区 |

已尝试的补丁（映射交接、统一视口、`editing` 收口）都只在分裂之上做桥；本设计的目标是**拆掉桥，收敛地基**。

## 目标

本设计覆盖（M1~M4，见方案）：

1. **单一可变真源**：Markdown 源码文本；`RichDoc` 降为可从源码重建的派生解析/渲染视图（无编辑事务、无第二份历史）。
2. **单一规范坐标**：源字节偏移；光标/选区/查找/撤销锚点/滚动锚点/命中/分栏同步/源码框范围全用 `SourceSelection`（anchor/caret 源字节）。
3. **单一文本编辑内核**：`aimio-editor` 的文本模型 + 编辑事务 + 历史 + 选区 + IME；所有文本输入（源码页、所见即所得正文/表格/块、源码框）走同一内核与同一撤销栈。
4. **单一几何与测量源**：所有页面共享预览几何，`editing` 不影响 `LaidDoc`；源码视图与预览共用 `TextEngine` 测量，光标/选区/命中矩形与绘制字形同源。
5. **自然结果（不再单独做功能）**：所见即所得↔源码切换保持同一选区不跳；源码框就是源码视图的对应源区间；分栏右栏点击/拖选落光标同步到左栏源码视图；长文档局部重解析保持性能。
6. **终极形态（所有者方向，2026-12-31，D6）**：所见即所得编辑页是同一源码模型的可编辑投影——**任意块都可以在块下方展开本块源码**，且**语法标记可以按块/按元素/按源码区间自由选择显示或隐藏**（光标接触 reveal + 手动固定/取消）；展开哪些、显示哪些都由显示状态决定，经同一布局/坐标/渲染路径，不做"补丁式匹配对齐"。最终开放哪些块类的展开入口由配置/清单决定，核心几何与编辑内核不为块类写特例。

不覆盖：Markdown 解析语义与 GFM 覆盖范围、视觉基线/主题/排版规格、翻译投影算法、文件/宫格/设置等其它域。所见即所得交互以本设计 D5/D6 的"源码展开层 + 标记显隐 + 统一源码框"为唯一新增/替换形态，除此之外不重做交互设计。

## 方案

### 总数据流（目标形态）

```
TextDoc（唯一可变真源：源码文本 + 历史 + 选区/IME）
   │ 同步/后台增量解析（按顶层块重解析；结构变化回退全篇）
   vi
ParsedDoc { RichDoc（派生视图） + SourceMap }  ──→  LayoutCache → LaidDoc → Scene / 预览 / WYSIWYG 显示
   ^                                                          │
   └──────────── SourceSelection（源字节 anchor/caret，唯一选区） ←── 命中（query）经 SourceMap 换算
```

编辑操作（源码页输入、WYSIWYG 格式/块/表格/源码框）都是**纯规划器**：读 `ParsedDoc` + `SourceSelection` → 产出 `TextEdit { range, insert, selection_after, kind }` → `TextDoc::apply` 提交（一步撤销）→ 受影响块同步重解析 → 布局缓存只失效变化块。

### 决策

**D1 唯一可变真源是源码文本。**
`TextDoc` 持有当前 Markdown 文本（`String` + `LineIndex` + revision）、撤销/重做栈、唯一 `SourceSelection` 与 IME 预编辑状态（预编辑不写文档、不入撤销）。`RichDoc` 由解析产生，可随时从 `TextDoc` 重建；不再持有可变编辑事务、历史、导出回写。保存时直接写 `TextDoc::text()`；dirty 与 `saved_text` 比较；翻译单元/大纲/脚注从 `ParsedDoc` 派生。
*依据*：Winc 的 `Document`（rope + selection）唯一真源模型（只读思路）；当前双真源是切换/同步补丁的根源。

**D2 唯一规范坐标是源字节偏移。**
`SourceSelection { anchor: usize, caret: usize }`，均指向 `TextDoc.text()` 的 UTF-8 字节边界（越界/非边界向字符边界吸附，优先左）。任何视图不持有自己的选区状态（拖选中的按下点/IME 预编辑为瞬态，在交互结束即换算回规范坐标）。`DocPos`、`LaidDoc` 行内偏移、屏幕像素都只是某一视图的局部坐标，只存在于"命中→源字节"或"源字节→绘制矩形"的一次换算内部，不跨页面存储或传递。
*取舍*：放弃 `DocPos` 作为会话级坐标（现 `RichEditor.selection` 与 `ReadingBase.selection` 都存它）；统一到字节后，各页面不需要同步逻辑。

**D3 显示文本与源码的对应由解析器生成的 `SourceMap` 提供。**
`SourceMap` 是 `ParsedDoc` 的一部分，随解析（import/增量重解析）生成，不由编辑事务手工维护。它记录每个叶子文本（段落/标题/代码/单元格/公式等）的两类锚：
- **逐字节段**：显示文本（去标记、归一后）字节区间与源码字节区间等长对应；
- **对应点**（`len = 0`）：生成文字（软折行换成的空格、emoji、脚注编号、渲染插字）对应源码位置，使光标落在生成文字上也能吸附回源位置。
查询 `doc_to_source(pos)` / `source_to_doc(byte)` 只经此表；无法精确落位时按规则吸附（见下）。

**D4 测量只有一个来源。**
`TextEngine::measure(text, font)`（现有端口）是文字宽度的唯一来源。`typeset` 排版与源码视图行布局都用它；源码视图行布局按语法 token 切分显示段，每段用 `measure(整段 slice, font)` 得到宽度并缓存，绘制直接按同一段的 x/宽度放字，不再用"ASCII 一格 + 非 ASCII 逐字求和"估算；折行也按整段/前缀 `measure` 判定。光标 `caret_x`、命中 `hit`、选区矩形、高亮背景都调用同一函数。这样"理论位置"与"实际字形"同源，消除压字/偏移。
*取舍*：源码视图不再假设等宽字体的 ASCII 宽 = `cell`；改用真实测量（字体仍是等宽 `FontSpec::mono`，只是宽度数据来自 `TextEngine`）。

**D5 几何唯一：`editing` 不再是几何输入，显示状态才是。**
`editing` 布尔值不再是 `semantic`/`typeset` 的几何输入（全部 `editing` 几何分支删除）；几何只由文档 + **共享显示状态 `SourceDisplay`**（块源码展开、标记固定显隐等，见 D6）+ 宽度/主题决定。同一文档、同一宽度/主题、同一 `SourceDisplay` 下，预览、所见即所得、分栏右栏、缩略共用同一套布局规则与 `LaidDoc` 结果——包括展开的源码行与显示出来的语法标记。编辑态瞬态辅助（光标、选区、IME、工具条、手柄、拖拽指示、查找高亮、光标接触 reveal）属于**视图瞬态层**：不改文档语义，但光标接触 reveal 的标记显隐必须作为同一布局函数的输入参与重排（与预览共享同一标记渲染/折行代码），不得在编辑页另算一套位置或宽度。缩略图忽略瞬态层，但保留共享 `SourceDisplay` 的显隐结果或按缩略约定不展开（统一规则由基座决定）。
*取舍*：放弃"编辑态几何 = 预览态几何"的布尔开关式约定，改为"同一显示状态下几何唯一"；预览/编辑对不上属于布局输入不一致或页面私有补丁，由守卫禁止。

**D6 统一源码展开层：每块可在下方展开本块源码，语法标记可按源码区间自由显隐。**
- **块内源码展开**：任意块的源码范围由 `SourceMap` 给出（`BlockId → Range<usize>`）。展开时在块渲染结果**下方**接一段该范围的源码行（用 D4 的统一文本行布局与同一 `aimio-editor` 内核绘制），占用正文流里的高度并由同一布局函数同时作用于预览/编辑页；收起即移除。这是**显示状态**（`SourceDisplay.expanded: Option<BlockId>`——**编辑页同一时刻至多展开一个源码块**），不是 `editing` 分支、不是另一套源码框排版、不是浮层补丁。核心对任意块/任意源区间提供同一能力；UI 按块类/入口暴露展开入口（最终开发哪些块类的入口由配置/清单决定，未开放不影响内核能力）。编辑、选区、撤销直接绑定 `TextDoc` 上该源区间（钳制在范围内），与源码页编辑同一段逐字节等价——即"点击展开的源码框就是源码编辑器里的那一块"。
- **展开单元与范围**：展开单位为**顶层块**（含容器块整体）；嵌套块/表格单元格等随所属顶层块一并展开（双击表格会展开整张表的 Markdown 源码，双击列表项展开整个顶层列表块）；空块（空段落，源码范围长度 0）展开为一个绑定在块 `source.start` 锚点的空源码行，输入即在该锚点插入源文本。`SourceMap::block_range` 对任意顶层块给出完整范围；后续要做嵌套块独立展开时复用同一接口，不改变本设计的单开与布局规则。
- **单开与收叠**：编辑页任意时刻至多一个源码块展开。双击另一块的渲染区域 → 当前源码块自动收起、新块在其下方展开（切换）；再次双击当前已展开块的渲染区域 → 收起；**在已展开源码块以外的任意区域单击 → 收起当前源码块**，然后按该区域正常处理单击（可编辑区落光标、不可编辑区仅选中、链接按 Ctrl+单击规则）。单击已展开源码编辑区内部 = 源码编辑器落光标，不收起。
- **源码行号与源码页一致**：展开的源码块前方带行号栏，行号是**整篇源码的真实行号**（与源码页相同字节位置的行号逐一相同），不是块内从 1 重新编号。行号由 `TextDoc` 的行索引（`LineIndex`）按源字节换算出，与源码页共用同一行号口径：块内多行连续显示各自真实行号；软折行只在该源码行首行显示行号（同源码页）；块上方编辑导致行号整体平移时，两侧同步变化。源码块内输入/删除引起增删行后行号实时刷新。
- **展开的布局/滚动与状态生命周期**：展开源码行参与共享布局与缓存键（块级缓存键包含该块的展开状态/展开行的源范围，或展开行作为独立 laid 条目，二者选一但同一实现服务全部页面）；展开/收起/切换块时以当前源码字节锚点保持视口位置不乱跳（被切换块顶部尽量留在原位，源码卡只向下增高/收叠，上方内容静止，不触发光标跟随滚动到源码卡），大纲 tops 与滚动高度按新几何更新；**展开/收叠动效**统一走 `motion::fold`（≈0.2s，`reduce_motion` 直接到终态）：动画进度只作为每块视图状态帧 `BlockUiState.source_fold: Option<u16>`（0..=1000；`None` 时按 `SourceDisplay.expanded` 直接完全开合），由 `source_box`/`layout_source_card` 按进度裁卡高与可见文本（动画帧不产编辑映射/命中/文本行，头部按钮仅在卡高足够时出现）；`SourceDisplay.expanded` 仍是唯一展开态（动画进度不是第二展开态）；块级缓存键按块记录展开布尔（`BlockCacheKey.expanded`），跨块 `view_hash` 不含展开态，展开/收起只重排该块；`SourceDisplay`（展开块、标记固定显隐）是文档会话内 UI 状态，不写入配置/不参与撤销，切文档清空；编辑导致源字节平移时 `marker_pins` 同选区一起按偏移调整，范围失效则丢弃，展开块被删除/合并则 `expanded = None`。翻译页不显示展开源码与编辑标记（按译文投影显示），切回预览/编辑恢复原显示状态；缩略图不展开源码行。
- **既有能力不受影响**：文件读写的编码/BOM/CRLF 保真、外部修改 mtime 检测、原子保存、脏标记与切文档未保存确认、长文档渐进加载骨架、只读查看器路径均沿用现实现，只是内容来源改为 `TextDoc`；无障碍值（aria）从 `TextDoc`/派生视图刷新，不回归；源码页/只读预览的链接与选词行为不在所见即所得手势总表改动范围。
- **公式/Mermaid 等浮层面板统一**：现有公式类、图表类（Mermaid 等）的专用浮层源码编辑面板一律删除其"独立模式"，统一走本节的块下方源码展开层（同一 `SourceDisplay.expanded`、同一 `TextDoc` 源区间、同一布局/选区/撤销）；单击其渲染体按不可编辑区域仅选中，双击展开源码块。仅非源码编辑类浮层（如选区工具栏、链接面板）保留原职责。
- **统一操作流程（所有者方向 2026-12-31 定稿，手势总表见下）**：在所见即所得编辑页，**双击任意块的渲染区域**即切换该块源码的展开/收起（在块下方展开本块源码）；**任何块类一视同仁，包括代码块**。双击判定在块级统一路由：`hit → BlockId → 块类是否在允许清单 → 切换 SourceDisplay.expanded`，不得为单个块类各写一套入口/布局。展开后的源码编辑区是 `TextDoc` 的源区间编辑器：**双击源码编辑区内部 = 源码编辑器正常的选词**，不再折叠。不在允许清单（设置页关闭）的块类，双击不展开源码、也**不再回退旧行为**（无附加动作）。**设置页**（General/编辑分组，新建「双击展开源码的块类型」设置项）用于选择哪些块类开放双击展开、哪些不开放；配置持久化，修改即时生效（仅影响后续双击判定，不自动收起已展开的块）。
- **语法标记显隐**：标记是源码文本的一部分，渲染层经 `SourceMap` 从源码区间生成显示文本；`MarkerVisibility` 以源码区间为粒度声明"显示/隐藏"（行内强调定界符、链接括号与 URL、`` ` ``、标题 `#`、引用/列表前缀、围栏等按块族定义可显隐范围；公式/Mermaid/HTML/frontmatter 的整块源码即其展开范围）。显隐只有一条实现路径：同一渲染器按可见集合产出显示段并参与折行/命中/坐标；不做字符串查找替换、不做两套排版拼接。显隐来源有二：① 共享显隐状态（手动固定/取消，存 `SourceDisplay.marker_pins`，预览与编辑都生效）；② 编辑态瞬态策略（光标接触的元素自动显示标记，`reveal` 同族），作为布局函数的瞬态输入，与①走同一渲染路径。
- **结果**：不管是"每块展开源码"，还是"光标到哪里显示哪里的标记"还是"手动固定某段标记常显"，都只是同一显示状态的不同输入，不存在补丁式对齐；切换页面/模式/分栏时显示状态与选区一起保持。
*取舍*：删除 `richtext/input_source.rs` 的 `SourceContext`/`edit_source_block`、`typeset/source_box.rs` 的编辑专用源码框排版链；`typeset` 中"编辑态源码同显"分支改由共享展开/显隐状态驱动；预览随共享 `SourceDisplay` 显示同样的展开与固定标记。

**D7 解析视图可滞后，但交互读取不滞后。**
源码页直接编辑 `TextDoc`，不需要等解析；切到预览/编辑页或点击预览命中时，必须保证受影响块已解析（必要时同步局部解析该块）。编辑提交后按"受影响顶层块"同步重解析（规则见接口节），后台可继续全篇解析；结构敏感编辑（跨块分隔、围栏、脚注/链接引用定义、HTML 分组、TOC 占位）回退全篇解析。解析滞后期间用 revision + 偏移（`Drift` 同族思路）把旧 `ParsedDoc` 的源位置换算到当前文本；超范围/不可换算则按块首吸附或等待局部解析完成。
*取舍*：不让"输入快于解析"成为正确性前提（沿用 Winc/plinth 经验，不抄代码）。

**D8 迁移单向收敛，每个里程碑删旧机制。**
M1 统一坐标/测量/几何（删比例滚动换算与 `editing` 几何分支）；M2 统一文本内核并让源码框共用（删源码框专用事务与独立源码框排版）；M3 WYSIWYG 编辑迁到源码事务、`RichDoc` 降为派生视图（删 `RichEditor` 文档/历史/同步/导出回写）；M4 分栏右栏选区同步与收尾（加结构守卫防回潮）。每个里程碑单独可交付、可回退到上一里程碑，但不得长期并存两套机制。
**M1/M2 过渡期边界（避免双真源回潮）**：M1 移除 `editing` 几何分支时，公式/Mermaid 等既有源码编辑入口暂以旧覆盖层保留可用，直到 M2 统一源码展开层替换（M1+M2 可作为同一发布门槛，不带着"无法编辑公式"单独发布）。**M2 起 `TextDoc` 就是唯一可变真源**：源码页、展开源码块输入直接写 `TextDoc`；`RichEditor` 在 M2 只降为过渡期编辑规划器（读 `ParsedDoc` → 生成模型/`TextEdit` → 经 `TextDoc::apply` 提交，不持有对外第二真源/独立历史入口），WYSIWYG 正文编辑也落 `TextDoc`；M3 把它彻底改成纯规划器并删除文档/历史/回写代码。M2 完成后不得再出现"RichEditor 导出覆盖 TextDoc"的路径。

### 所见即所得编辑页交互手势总表（所有者 2026-12-31 定稿）

范围：**仅所见即所得编辑页**（锁定的阅读页/分栏右栏/源码页沿用各自既有交互，除分栏右栏选区同步按 D2）。本表为唯一口径，**现有实现中与此冲突的一律按本表改写/删除**：

| 手势 | 目标 | 行为 |
|---|---|---|
| 单击 | 可编辑区域（文本、表格单元格文本等） | 落光标，直接所见即所得编辑（沿用现有拖选/输入/IME/撤销） |
| 单击 | 不可编辑区域/对象（图片、公式/Mermaid 渲染体、HTML/frontmatter 等非文本对象，或其空白区） | **无附加动作**（不设选中态、不画整块焦点环、不放大、不弹层、不展开、不跳转；媒体/代码自身悬停蓝色焦点环保持各自既有行为） |
| 双击 | 任意块的**渲染区域**（可编辑文本、代码块、表格、公式/Mermaid、图片、HTML、frontmatter…一视同仁） | 在块下方展开该块源码；若已有其它块源码展开，**当前源码块自动收起**；再次双击同一已展开块的渲染区域则收起（受设置允许清单控制；已展开源码的编辑区除外） |
| 双击 | 块类不在设置允许清单的块渲染区域 | 无附加动作（不展开、不回退选词/媒体放大） |
| 双击 | 展开后的源码编辑区内部 | 源码编辑器正常选词（不折叠） |
| 双击 | 源码页 | 源码编辑器正常选词 |
| 单击 | 已展开源码块以外的任意区域（含其它块、空白、不可编辑对象） | 收起当前源码块，然后按该区域规则处理单击（可编辑区落光标 / 不可编辑区仅选中 / 链接需 Ctrl+单击） |
| 单击 | 已展开源码编辑区内部 | 源码编辑器落光标/选字，不收起 |
| Ctrl+单击 | 链接（行内链接、图片链接、引用链接） | 打开/跳转链接 |
| 单击 | 链接 | 不跳转；按所在可编辑区域照常落光标/按不可编辑区域仅选中（若该源码块已展开且点击在源码块外，同时收起源码块） |
| 拖动 | 可编辑文本 | 选区（沿用现有） |
| 其它未列手势 | — | 沿用现有，但不得与上表冲突；冲突即按上表处理 |

- 可编辑区域判定沿用核心 `query::caret` 可编辑范围；块命中/块归属由 `query` 提供，app 不自行判定块类。
- ~~不可编辑对象单击选中态的视觉~~ **已取消（2027-01-01 所有者定）**：不再给不可编辑块画整块 1px `accent` 选中环（媒体/代码自身已有悬停蓝色焦点环，整块环会与其错位重叠且构件口径不同，难看）；单击不可编辑对象无任何附加视觉/动作，删除 `selected_block` 状态与 `paint_selected_ring` 覆盖层绘制。
- 冲突清理（M2 内完成）：所见即所得页双击选词、图片/媒体单击放大或动作、链接单击跳转等与上表冲突的路径全部改走上表；只读预览与源码页的链接行为不在本表范围（保持各自现状）。

### 选区与焦点（D2 的交互规则）

- 会话只有一个 `SourceSelection`，归属"文档会话"；界面另有 `focus: FocusSurface`（源码页 / 编辑页 / 分栏）说明键盘与 IME 由谁接收。
- 锁定阅读页/分栏右栏（只读预览）：单击落点、拖动/双击/三击选字、Ctrl+A 都经 `hit → 源字节` 写会话选区；**只读预览只画选区高亮**（以及折叠选区的只读光标标记），不接收输入。
- 分栏：右栏点选/拖选写入会话选区后，左栏源码编辑器显示同一选区并把光标行滚入视口（`reveal_caret`），焦点归左栏；左栏移动光标/选区时右栏高亮跟随（同一坐标，无反向映射）。滚动同步改为"选区/视口顶源字节 ↔ 块锚点"（替换现有比例估算）。
- 所见即所得编辑页：光标/选区仍由覆盖层绘制，但读写的是会话 `SourceSelection`（经 `SourceMap` 转 `DocPos` 画矩形），编辑事务 `selection_after` 也是源字节；锁定/解锁、切源码/分栏、切译文都不改选区值。
- 源码页：光标/选区直接是 `SourceSelection`；`EditorState` 的光标由会话选区驱动，不再各存一份。

### 映射吸附规则（D3 实现口径）

1. 源字节落在字符中间 → 吸附到该字符起点。
2. 显示偏移落在生成文字（无源位的 emoji/脚注编号/补空格）→ 吸附到其对应点。
3. 光标落在语法标记内（`**`、链接 URL、围栏行、引用 `>` 前缀）→ 源码→文档取该标记后的首个可落位文本位置；文档→源码取紧邻标记的文本端点（选前一个可编辑偏移）。
4. 空段落/空块（源码无内容）：源字节取块 `source.start` 锚点；反查落在该锚点时取该块的空段落位置；若块被删除，吸附到相邻块的边界。
5. 表格/HTML/列表/引用/callout/脚注：按 `PlacePath` 定位到叶文本，再套用该叶 `LeafMap`；找不到对应叶时吸附到块首/块尾。
6. 所有换算在 `aimio-markdown` 纯函数内完成、有单测；app 不得自行吸附。

## 数据与接口定义

### 1. `aimio-markdown::document` 新增/变更

```rust
/// 叶文本映射；source 是该叶文本在整篇源码中的字节范围（含标记）。
pub struct LeafMap {
    pub source: Range<usize>,
    anchors: Vec<SourceAnchor>, // display 相对叶文本，source 相对 LeafMap.source
}
struct SourceAnchor { display: u32, source: u32, len: u32 } // len=0 为对应点

/// 随解析生成，挂在 RichDoc 上；不手工 patch。
pub struct SourceMap { /* block id + PlacePath -> LeafMap */ }

impl SourceMap {
    /// DocPos（块 id + PlacePath + 叶内显示字节）→ 整篇源字节（吸附规则 §映射 1~5）。
    pub fn to_source(&self, doc: &RichDoc, pos: &DocPos) -> usize;
    /// 整篇源字节 → 最近的 DocPos（吸附规则 §映射 1~5）。
    pub fn from_source(&self, doc: &RichDoc, byte: usize) -> DocPos;
    /// 源字节所在顶层块的源码范围（用于源码框/分栏定位）。
    pub fn block_at_source(&self, doc: &RichDoc, byte: usize) -> Option<(BlockId, Range<usize>)>;
    /// 顶层块的完整源码范围（展开源码块用；空块返回空范围锚点）。
    pub fn block_range(&self, doc: &RichDoc, id: BlockId) -> Option<Range<usize>>;
}
```

- `RichDoc` 保存 `SourceMap`（私有字段 + `pub fn source_map(&self)`）；`import`/`import_document`/增量重解析生成它，源位置来自 `parse` AST 节点 `range()`（**不新增解析器**）。
- `parse::Node::range()` 已提供原文字节范围；`document::import` 递归转换时记录每个叶文本源区间（表格单元格/HTML 表格/公式/图片/代码/HTML/纯文本 HTML 源码框等按现有块族覆盖），生成 `LeafMap`。生成文字的对应点在导入归一（软折行、脚注编号、emoji）时写入。
- 新增纯函数入口（经 `document` 重导出）：
  - `pub fn doc_to_source(doc: &RichDoc, pos: &DocPos) -> usize`
  - `pub fn source_to_doc(doc: &RichDoc, byte: usize) -> DocPos`
  - `pub fn source_range_of_block(doc: &RichDoc, id: BlockId) -> Option<Range<usize>>`

### 2. `aimio-markdown::document` 解析视图与编辑规划

```rust
/// 从源码构建派生视图；导入/重解析唯一入口（替换 import 的单一返回值由会话持有）。
pub struct ParsedDoc { pub doc: RichDoc, pub revision: u64 }
pub fn parse_view(source: &str) -> Result<ParsedDoc, ParseError>;

/// 对 source 的一次纯文本编辑；规划器只产出它，不直接改模型。
pub struct TextEdit {
    pub range: Range<usize>,      // 整篇源字节
    pub insert: String,
    pub selection_after: SourceSelection,
    pub kind: EditKind,           // 复用现有 EditKind（Typing/Deleting/Structure/...，供撤销分组）
}
```
实现位置（M3-2 已落）：`TextEdit` 与 `diff_bounds` 定义在 `aimio-markdown::document`（`document/text_edit.rs`），`aimio-editor` 重导出，避免 markdown 反向依赖 editor。

编辑规划（按现有能力逐块迁移，输出 `TextEdit`，签名统一形如）：
- 行内输入辅助/格式/选区包裹/链接/转换/块移动/块转换/删除块/复制块 Markdown/表格单元格导航与输入/列出缩进/粘贴剪贴板解析；
- 现有 `document::{edit, mutation, convert, block_ops, inline_rules, paste, sync, history}` 中的"直接改 `RichDoc` 并回写 source"逻辑逐步改写为纯规划函数（读 `ParsedDoc` + `SourceSelection` → `TextEdit`）；`history` 与回写机制随 M3 删除，由 `aimio-editor` 的文本历史取代。
- 规划函数只依赖 `ParsedDoc`（不依赖待被删除的 `RichEditor` 可变状态）；需要临时解析时用 `parse_view`/块切片 `import_block` 的纯函数。

增量重解析（M3 起）：
```rust
pub struct ReparsePlan {
    pub changed: Range<usize>, // 编辑后新源中替换出的区间
    pub full: bool,
    pub block: Option<usize>,  // 受影响的旧顶层块下标（full 时 None）
    pub old_range: Range<usize>,
}
pub fn plan_reparse(doc: &RichDoc, old_range: Range<usize>, insert: &str) -> ReparsePlan;
pub fn reparse_blocks(old: &RichDoc, source: &str, plan: &ReparsePlan) -> Result<RichDoc, ParseError>;
```
- 单纯块内文本编辑：只重解析该顶层块（当前覆盖段落/标题/代码块；段落/标题增删换行直接整篇），局部结果由 `reparse_blocks` 校验（单块覆盖全文且同块类/同语言），不成立自动回退整篇；块外字节平移更新后续块 `source` 与 `SourceMap` 绝对偏移（`source_map::splice_incremental`）；
- 结构敏感（编辑跨块分隔、块前缀/标记、围栏起始/结束、链接/脚注定义、HTML 分组、TOC）：`full = true` 全篇重解析（`reparse_preserving_ids` 走单次 `import` + 块 id/SourceMap 重映射，不再二次解析）；
- 未变块复用旧块与原字节切片（保留 `BlockId`；当前按值克隆，标注 `shortcut:` 待结构共享）；变化块沿用旧 `BlockId`（保持选区/交互态稳定），新增块分配新 id；不得让重复内容块共享别名（沿用现有 `invariant` 测试）。
- 待删除项（M3 完成后）：`document::{edit, history, sync, export 回写链路}`、`RichEditor::from_source/reload/export/apply` 等文档会话接口；`aimio-markdown` 不再依赖 `Document::dirty`/写回语义。
  - M3-3 进展：`document/history` 已改为 `document/planner`，旧 `RichEditor` 会话/`History` 已删除，规划器为 `EditPlanner`（`new`/`from_markdown` + 只读 `source()`，不持历史）；markdown 测试已迁到规划器 + `TextEdit` 口径。`EditPlan` 仍由规划函数构造 `doc_after`（落位时转成 `TextEdit` 入队列），`document::{edit, ...}` 纯规划签名后续如需要再进一步净化。

### 3. `aimio-editor` 统一文本内核

```rust
/// 规范选区/光标（源字节；anchor/caret 顺序即方向；越界与字符中途由 apply/构造钳制）。
pub struct SourceSelection { pub anchor: usize, pub caret: usize }

pub struct TextDoc {
    /* text: String, line_index: LineIndex, revision: u64, saved_baseline, selection, history */
}
impl TextDoc {
    pub fn text(&self) -> &str;
    pub fn revision(&self) -> u64;
    pub fn selection(&self) -> SourceSelection;
    pub fn set_selection(&mut self, selection: SourceSelection);
    /// 原子提交：替换字节范围、合并撤销组（按 EditKind/时间/相邻性）、更新选区，返回是否改变。
    pub fn apply(&mut self, edit: TextEdit) -> bool;
    pub fn undo(&mut self) -> Option<SourceSelection>;
    pub fn redo(&mut self) -> Option<SourceSelection>;
    pub fn is_dirty_vs(&self, baseline: &str) -> bool;
}
```

- 文本模型与行索引复用 `aimio-editor::{model, layout}`；撤销栈从 `document/history` 迁入 `TextDoc`（按文本补丁逆操作，保留光标/选区恢复与分组）。
- IME 预编辑（`preedit: Option<String>` + 光标处显示）留在会话瞬态，不写 `TextDoc`、不入撤销；提交时生成一个 `TextEdit`。
- 行布局接口改为真实测量：
```rust
pub fn build_layout(text: &str, index: &LineIndex, font: &FontSpec,
                    measure: &dyn Fn(&str) -> f32, width: f32, line_h: f32, rev: u64,
                    tokens: &[Token]) -> Layout;
pub fn caret_x(layout: &Layout, rev: u64, byte: usize) -> (f32, usize);
```
  内部按语法 token 求显示段，缓存每段 `measure(slice)` 宽与视觉行断点；绘制代码只读 `layout` 给出的段 x/宽，不再重新计算宽度。`Layout` 标记 `text_rev`，与 `TextDoc.revision` 不一致时重建。
- 源码编辑视图（`app/editor/view`）与块源码展开层共用此布局/绘制/输入路由；删除 `richtext/input_source.rs` 的块字段事务与 `aimio-editor::source_box` 中依赖 `SourceContext` 的解析式上下文，改为按源区间参数化（`range_in_block`）。

### 4. 会话与页面接口（`aimio-app` 仅编排）

`App` 持有（逻辑对象在 backend，app 只转发）：
```rust
pub(crate) text: aimio_editor::TextDoc,
pub(crate) parsed: Option<ParsedDoc>,     // 派生，异步/同步重解析
pub(crate) selection: SourceSelection,    // 唯一选区（与 text.selection 同一值，由会话方法同步）
pub(crate) display: SourceDisplay,        // 共享显示状态（跨页面/模式保持）
// 页面瞬态仅保留：拖选起点、IME 预编辑、悬停、光标接触 reveal、滚动偏移
```

共享显示状态（纯逻辑，归 `aimio-markdown`/`aimio-editor` 后端；app 只改字段）：
```rust
/// 同一文档在预览/编辑/分栏右栏间共享的显示状态；参与布局、不依赖 editing 布尔。
pub struct SourceDisplay {
    /// 当前展开源码的块（块下方显示该块源码范围）；编辑页单开：至多一个，切换块时替换旧值。
    pub expanded: Option<BlockId>,
    /// 手动固定常显的标记源码区间（整篇源字节）；隐藏集合同理或由显隐策略定义。
    pub marker_pins: Vec<Range<usize>>,
}
/// 视图瞬态（如光标接触 reveal）：只影响当前视图布局，但必须与固定显隐走同一渲染路径。
pub struct MarkerTransient { pub reveal_ranges: Vec<Range<usize>> }
```
布局入口统一为 `LayoutEnv { doc, display: &SourceDisplay, transient: &MarkerTransient, width, theme, .. }`；`semantic`/`typeset` 从中读展开与显隐，不再读 `editing`。块展开/标记显隐的渲染与源码视图共用 `aimio-editor` 文本行布局/D4 测量与源坐标（`SourceMap`），源码行内容直接取 `TextDoc::text()[range]`。
页面查询/绘制统一经核心：
```rust
// aimio-markdown::query
pub fn hit_source(doc: &RichDoc, laid: &LaidDoc, engine: &dyn TextEngine, point: Point) -> Option<usize>;
pub fn caret_rect_for_source(doc: &RichDoc, laid: &LaidDoc, engine: &dyn TextEngine, byte: usize) -> Option<Rect>;
pub fn selection_rects_for_source(doc: &RichDoc, laid: &LaidDoc, engine: &dyn TextEngine, sel: SourceSelection) -> Vec<Rect>;
pub fn selection_text_source(doc: &RichDoc, laid: &LaidDoc, sel: SourceSelection) -> String;
```
- 删除各页面自持的选区字段：`ReadingBase.selection`、`RichEditor.selection`（`RichEditor` 随 M3 删除）、源码框上下文、各页 `pending_anchor` 的像素/块偏移交接；`SourceSelection` 是唯一真值。
  - M4 进展（2027-01-01）：`ReadingBase` 不再持选区；`panes::reading_body` 以 `TextDoc.selection` 作为阅读选区输入，帧末变化写回 `TextDoc` 并同步 `EditPlanner.selection`；分栏右栏选区变化触发左栏源码编辑器 `refocus` + `follow`（焦点归左栏、光标行 reveal）；左栏移动光标/选区右栏高亮每帧读取同一 `TextDoc.selection` 跟随。只读预览只画选区高亮，不画折叠光标标记（P3 定稿：所有者验收后明确取消折叠光标）。
  - M4 验收后修复（2027-01-01，所有者要求）：双击展开/收叠源码卡保持视口锚点且清 `follow`（只向下展开，上方内容静止，不滚到源码卡起点）；展开/收叠加统一 `motion::fold` 动效（编辑页/阅读页各自以每块键驱动 `source_fold` 进 `UiState`，核心按进度裁卡高；`SourceDisplay.expanded` 仍唯一展开态）；块级缓存键改为按块 `expanded`，展开/收起只重排该块且不使其它块估算失效。测试：`richtext::tests_phase29::{source_card_expand_and_collapse_animate_without_scrolling_viewport, double_click_expand_near_viewport_bottom_keeps_upper_content_still}`、`reading_base::tests_source::base_media_source_toggle_expands_with_fold_animation`、核心 `audit36_markdown::source_card_fold_frames_clip_height_and_only_invalidate_expanded_block`。
- 滚动锚点：`DocViewport.anchor` 改为 `source_byte: usize` + 视口内比例（或由 `SourceMap`/`LaidDoc` 即时换算），分栏/切页传同一源字节；删除 `scroll_sync::{byte_to_anchor, anchor_to_byte}` 的比例估算。
- 块源码展开层（M2）：`SourceDisplay.expanded` 中的块在块下方追加源码行（范围由 `SourceMap::block_range` 提供，内容取 `TextDoc`）；展开/收起的源码行是统一布局流程的一部分，同一 `SourceDisplay` 下预览/编辑/分栏几何一致；块内输入/选区/撤销绑定同一 `TextDoc` 的该源区间。UI 是否响应某块类的双击展开由设置项 `editor_expand_kinds` 决定（见下），核心不按块类写几何特例。
- 源码行号（M2，`aimio-editor` 行索引统一提供）：
```rust
impl TextDoc {
    /// 源字节所在的逻辑行号（1 起，整篇口径；源码页与展开源码块共用）。
    pub fn line_of(&self, byte: usize) -> usize;
}
impl Layout { /* 视觉行表改为携带 logical 行号（复用现有 VisualLine.logical），行号栏仅该源码行首个视觉行绘制 */ }
```
  展开源码块渲染行号栏时直接取 `line_of(range.start)` 起与源码页同一套行号；禁止在展开块内从 1 局部编号，禁止另建行索引。

**双击展开与设置（纯逻辑接口）**：
```rust
// aimio-config：默认全开；设置页按块类勾选；serde 小写名持久化。
pub enum SourceExpandKind { ParagraphHeading, List, QuoteCallout, Code, Table, MathDiagram, Image, Html, Frontmatter, Footnote }
pub struct Config { /* 现有字段… */ pub editor_expand_kinds: Vec<SourceExpandKind> } // 缺省 = 全部

// aimio-markdown::query：统一双击路由（后端纯逻辑，app 只调用）
pub fn double_click_expand_target(doc: &RichDoc, laid: &LaidDoc, engine: &dyn TextEngine,
                                  point: Point, allowed: &[SourceExpandKind]) -> Option<BlockId>;
```
- app 路由（严格按手势总表）：
  - 单击：命中已展开源码编辑区 → 交源码编辑器落光标/选字，不收起；否则若当前有展开源码块，先收起（`expanded = None`），再按命中处理——可编辑块区域用 `query::caret` 落光标进入所见即所得编辑；不可编辑块/对象区域 → 无附加动作/无选中态焦点环；链接仅在按住 Ctrl 时打开，否则按上述可编辑/不可编辑规则处理。
  - 双击：命中已展开源码编辑区 → 交源码编辑器选词；否则 `double_click_expand_target` → `Some(block)`：若 `expanded == Some(block)` 则收起为 `None`，否则设为 `Some(block)`（原展开的其它块自动收起，只保留一个源码块）；`None` → 编辑页**无附加动作**（不回退选词/放大）。
  - `SourceExpandKind` 由块 `BlockKind` 映射（段落/标题、列表/任务、引用/callout、代码块、表格、公式/Mermaid、图片、HTML、frontmatter、脚注定义等由核心统一映射，未列出的块类归最近族）。
- 设置页新增这一组多选（i18n 新增键），改配置后即时生效；关闭某块类不改变已展开块的显示，仅后续双击不再展开该块类（关闭后的双击同样无附加动作）。
- 源码编辑区（含展开的源码行）保持源码编辑器交互：双击选词、拖选、Tab/IME；不触发折叠。源码页双击同样选词。
- 冲突清理：删除所见即所得页的"双击选词"回退路径、不可编辑对象单击触发的放大/动作反馈（相关动作如仍需要，改由对象上的显式按钮/右键菜单提供，不占单击）、链接单击直接跳转（改为 Ctrl+单击）；删除公式/Mermaid 专用浮层源码编辑面板及其独立开关，统一并入 `SourceDisplay.expanded` 单开源码块（`expanded` 类型为 `Option<BlockId>`，任何时刻至多一个）。
- 语法标记显隐（M2 起逐块族补齐）：`MarkerVisibility` 以源码区间为粒度，固定显隐进 `SourceDisplay`，光标接触 reveal 进 `MarkerTransient`；两者都由同一渲染器产出显示段、参与同一折行/命中/坐标。预览只吃共享 `SourceDisplay`，所见即所得再加瞬态 reveal；因此"固定显示某段标记"在预览与编辑一致。
- 手动固定/取消标记入口（2026-12-31 所有者定）：编辑页渲染区可编辑文字处右键菜单「固定显示标记 / 取消固定标记」；候选区间 = 光标处 `query::marker_reveal_ranges`（元素正文与块级前缀）；已有固定与候选相交时显示取消（`SourceDisplay::unpin_reveal_ranges`），否则显示固定（`pin_reveal_ranges`）；不可编辑对象/空白处不显示该项。预览与编辑共用 `SourceDisplay.marker_pins`。

### 5. 删除清单（按里程碑，防回潮由守卫固定）

| 里程碑 | 删除/替换 |
|---|---|
| M1 | `DisplayOptions.editing` 在 `semantic`/`typeset` 的几何分支（源码同显等改由共享 `SourceDisplay` 驱动）；`scroll_sync` 比例映射；页面级 `pending_anchor` 恢复；源码视图 ASCII/逐字求和宽度（改 `TextEngine` 整段测量） |
| M2 | `richtext/input_source.rs` 的 `SourceContext` 事务接入、`edit_source_block`；`typeset/source_box.rs` 的独立源码框排版；`source_open`/`source_media` 等编辑页私有源码框状态（改 `SourceDisplay.expanded: Option<BlockId>` 单开）；公式/Mermaid 等专用浮层源码编辑面板与独立开关（统一为块下方源码展开层）；块类各自的双击入口/私有开关（统一走 `double_click_expand_target` + 设置清单）；源码框自持光标/历史 |
| M3 | `RichEditor` 文档/历史/事务/`from_source`/`export` 写回链路；`document::{edit, history, sync, convert, mutation, block_ops, inline_rules, paste, clipboard}` 的"改模型再回写 source"形态（保留或改写为规划器）；`sync_rich_to_app`/`ensure_rich_session`；`App.editor` 独立字符串副本 |
| M4 | 分栏右栏只读选区写回（改为统一选区）、旧选区字段与守卫白名单残留 |

### 6. 结构守卫（新增）

- 后端守卫（`aimio-markdown/tests/dependency_guard.rs` 增项或新 `phase29_guard.rs`）：`semantic`/`typeset` 禁读 `editing`（`DisplayOptions.editing` 不得进入几何计算）；`aimio-markdown` 不出现 `RichEditor` 兼容导出/第二份文档历史；块源码展开/标记显隐只能经 `SourceDisplay`/`MarkerTransient` 与基座布局。
- app 守卫（`aimio-app/tests/structure_guard.rs` 或 `phase29_guard.rs`）：禁止 `ReadingBase`/页面持有选区、禁止 `from_source`/`sync_rich_to_app`/`ensure_rich_session` 回潮、禁止非 `aimio-editor` 的文本编辑模型、禁止源码视图按字符求和算宽、禁止 `scroll_sync` 比例估算、禁止页面私有源码展开/标记显隐布局或字符串匹配对齐、禁止多块同时展开的状态表示（`expanded` 必须是单值 `Option<BlockId>` 或等价单开不变量）、禁止公式/Mermaid 专用浮层源码编辑面板回潮、禁止展开源码块行号局部重编号或自建行索引（必须取 `TextDoc`/`LineIndex` 整篇行号）。

## 验收

对应方案验收场景 A1~A11；设计层自验点：

- **坐标/映射**：§映射规则 1~5 的吸附矩阵单测（段落/标题/粗斜体/链接/行内代码/转义/代码块/表格单元格/列表/引用/callout/脚注/HTML/公式/图片/空段落，含 CJK/emoji/CRLF）；`to_source(from_source(b))` 与 `from_source(to_source(p))` 往返；重复内容块/表格无错位。
- **测量**：源码视图光标/命中/选区矩形与绘制字形同源（测试只经 `TextEngine` 测量；混合中英文、emoji、Tab、软折行）；无 ASCII 固定宽假设。
- **几何**：同一文档/宽度/主题/同一 `SourceDisplay` 下，预览/编辑/分栏 `LaidDoc` 块数/id/高/tops 逐项相等（含展开源码行、标记固定显隐、公式/Mermaid/HTML/frontmatter）；页面瞬态层（光标/选区/工具条）不改布局；缩略按统一约定不展开。
- **块源码展开层**：任意块（核心不分块类特例）可在下方展开该块源码，内容/行布局与源码页同区间一致；展开/收起可逆且基线几何还原；展开/收叠有统一 `motion::fold` 动效且只向下展开、保持视口锚点（上方内容不跳，不滚动跟随到源码卡）；开放哪些块类入口由设置项 `editor_expand_kinds` 决定且不影响内核；块内输入与源码页对同区间逐字节一致、撤销连续；**编辑页单开**——任何时刻至多一个源码块展开，双击其它块自动收起当前块；单击已展开源码块以外任意区域收起当前块后按原规则处理该次单击；公式/Mermaid 等不再有独立浮层源码面板，统一走本展开层；**展开源码块前方行号 = 源码页同一字节位置的真实行号**（整篇口径、不局部重编号；多行连续、软折行仅首行标号、上方编辑致行号平移与源码页一致、块内增删行实时刷新）。
- **手势总表与双击设置**：所见即所得页单击可编辑区域落光标可编辑；单击不可编辑区域（图片/公式/Mermaid 渲染体等）无附加动作/无整块选中环（媒体自身悬停环不受影响）；双击任意允许块类的渲染区域（含代码块/图片/表格/公式/Mermaid）在块下方展开本块源码（双击另一块自动切换、单开）；不允许的块类双击无附加动作；单击源码块以外收起当前源码块；展开源码编辑区内单击落光标/双击选词不折叠；Ctrl+单击链接打开、单击链接不跳转；设置页开关切换允许块类、落盘并在下次启动保持；双击判定统一经 `double_click_expand_target`，无块类私有分支；所有旧冲突路径已按手势总表清理；行号由 `TextDoc::line_of`/`LineIndex` 统一给出，展开块显示的行号与源码页对应位置逐一相等，无局部重编号。
- **语法标记显隐**：按源码区间固定显示/隐藏标记在预览与编辑同 `SourceDisplay` 下结果一致；光标接触 reveal 只影响编辑态瞬态、走同一渲染/折行/坐标路径；无字符串匹配式对齐补丁。
- **选区/分栏**：同一 `SourceSelection` 在预览/编辑/源码/分栏点选后一致；分栏右栏点击/拖选 → 左栏源码光标落在同一源字节并可见；切换不丢选区/不跳；只读预览不产生本地选区残留。
- **编辑内核**：正文/表格单元格/展开源码输入都经 `TextDoc::apply`；一次撤销一步回退；IME 预编辑不入撤销。
- **增量解析**：块内编辑只重解析一块（测试断言未变块 `BlockId`/缓存不重建）；结构敏感编辑回退全篇；与全篇重解析结果一致（随机编辑矩阵）；1MB 长文档编辑/输入预算不退化。
- **守卫**：上述禁止项由结构守卫拦截。

## 风险

- **迁移面大**：`RichEditor`/`richtext` 承载 Phase-10~22 已验收交互；按 M1~M3 分批迁并冻结新交互，每批跑全量行为回归；必要时 M2 只替换块源码展开层与内核接线，不一次改全部规划器。
- **M1 能力空窗**：先删 `editing` 几何但源码展开层未接时会失去公式/Mermaid 源码编辑；过渡期必须保留旧入口覆盖层，且 M1+M2 合并发布验收。
- **M2 过渡期双写**：`TextDoc` 成为真源而 `RichEditor` 仍参与正文编辑时，必须走"规划器 → `TextEdit` → `TextDoc::apply`"单入口，禁止保留导出回写/第二历史；用守卫/测试卡住。
- **任意块展开源码 / 任意区间显隐标记的范围**：核心先提供统一能力并覆盖代表块族（段落/标题/代码/表格/callout/公式/Mermaid/HTML/frontmatter），其余块类按注册清单补齐；未开放入口的块类仍须走同一内核接口，禁止另写特例布局。
- **`SourceMap` 在表格/HTML/生成文字上的精度**：先做覆盖矩阵与降级吸附（块首/块尾），再补难块；不因难块阻塞 M1 其余部分。
- **增量重解析正确性/性能**：块内重解析 + 结构敏感回退 + 与全篇解析对拍；长文档基准纳入 `wysiwyg_1m` 等现有 heavy 样例。
- **编辑规则改写引入行为差异**：每个规划器（输入辅助/转换/表格/块操作）逐条迁并保留原有测试；新旧输出对拍后再删除旧事务。
- **选中/IME/拖拽跨视图**：统一坐标后仍有焦点归属与拖选瞬态；用 app 回归场景（含分栏、编辑页、源码页、锁定阅读）覆盖。
- **GPL 参考边界**：Winc/plinth 只学思路，不复制代码（ADR-0001/0020）。

## 待决问题

- ~~P1 源码框形态 / P2 公式 Mermaid 源码同显~~ **已按所有者方向确定（2026-12-31）**：所见即所得任意块可在下方展开本块源码，语法标记可自由选择显示/隐藏——即 D6 的统一源码展开层；哪些块类开发展开入口最终由配置/清单选择，核心先具备任意块/任意源区间的能力。
- ~~**P3 分栏右栏光标显示**~~ **已定（2027-01-01，所有者验收后明确取消折叠光标）**：只读预览（锁定阅读页/分栏右栏）只画选区高亮，不画折叠光标标记（`selection.is_empty()` 时无任何覆盖绘制）。
- ~~P4 ADR-0026~~ **已定（2026-12-31）**：ADR-0026 已生效——源码文本单一真源、统一坐标/编辑内核、共享显示状态决定几何；ADR-0023 决策 1/5 标注部分被修订。
- ~~P5 块源码展开入口~~ **已定（2026-12-31）**：所见即所得编辑页统一双击块渲染区域展开/收起本块源码（含代码块）；开放块类由设置页 `editor_expand_kinds` 选择（默认全开，可逐类关闭）；关闭的块类双击无附加动作；核心通过统一路由支持全部块类。
- ~~P6 双击选词让位~~ **已定（2026-12-31，手势总表）**：所见即所得编辑页渲染区双击一律为展开源码（或无附加动作），不再选词；选词保留在展开后的源码编辑区与源码页；单击编辑区仍落光标、不可编辑区仅选中无反馈、链接改 Ctrl+单击。
