# 46-Winc 化统一编辑器重构调研对比

- 状态：草稿
- 日期：2026-12-31
- 关联：[ADR-0023](../adr/ADR-0023-single-live-document-preview-baseline.md) · [ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md) · [research/24](24-wysiwyg-editor-references.md) · [Phase-23 设计稿](../specs/phase-23/00-unified-preview-baseline.md) · [standards/11](../standards/11-backend-first.md)
- 何时读：评估"统一编辑器 / 取消 RichDoc 双模型 / 光标跨页同步"方案前；不想继续用补丁堆光标交接时。

## 背景与问题

现状有两个编辑状态：所见即所得（`RichEditor` 持有 `RichDoc` 活文档，编辑事务改模型后导出 Markdown 文本）与源码编辑器（`EditorState` 直接改 `App.editor: String`）。二者各有光标/选区/撤销历史，切换、分栏右栏点选都需要新增"位置映射 + 交接"逻辑，属于在现有架构上打补丁。

Winc 的 Markdown 预览可编辑且与源码共享一个文档状态，看起来是"统一编辑器"。本次调研回答：

1. Winc 的统一具体统一在哪一层，代价与边界是什么？
2. 如果 Aimio 走同样路线（源码文本唯一真源、`RichDoc` 降为可重建的解析视图），是"做减法"还是"换地基"？工作量、删除面与重建面各有多大？

## 方法与来源

- 只读源码调研（2026-12-31；不运行构建/测试，不抄代码）：
  - **Winc**（GPL-3.0-or-later，只读思路）：版本 `0.4.0`，commit `fa2562b06`（2026-12-30），路径见 `local/paths.md`。读 `winc-preview/src/markdown`（含 `reveal.rs`/`source.rs`）、`winc-preview/src/markdown.rs` 注释、`winc-typeset`、`winc-editor/src/document` 与 `editing`、`winc-app/src/app/preview/markdown`（`live.rs`/`live_caret.rs`/`writing.rs`/`markdown.rs`）与 `view/preview/markdown`、`winc-core`。
  - **Aimio 当前工作树**（`main`，2026-12-31）：按模块统计 `.rs` 源码行数。
  - 既有结论：[research/24](24-wysiwyg-editor-references.md)（Phase-9 时的 Winc/plinth/ArcMD 对照，本次复核了其中的 Winc 结论）。
- 体量为文件行数近似值（排除独立 `tests/` 目录与 `tests*.rs`，含内联测试；统计口径粗略，仅用于量级对比）。

## 事实与数据

### 1. Winc 实际统一在哪一层

| 项 | 事实（源码依据） |
|---|---|
| 唯一文档状态 | `winc-editor::Document`（rope 文本 + 选区 `selection.head`）是唯一真源；预览、可编辑预览、源码视图都读写同一份文档与同一个选区（`winc-app/src/app/preview/markdown/live_caret.rs` 直接由文档选区换算源码字节）。 |
| 预览是什么 | 同一源码的渲染视图：`winc-preview::markdown` 解析出块，`winc-typeset` 排版；可编辑预览按 `live.rs`/`writing.rs` 把输入直接作用到源文档，再重解析。 |
| 映射仍然存在 | `SourceMap`（文字字节 ↔ 源字节）与 `Drift`（解析滞后于编辑的坐标补偿）仍在，用于"渲染命中/生成文字/光标显示 → 源字节"的一次性换算；因为只有一套光标状态，不需要跨编辑器交接。 |
| 光标所在块 | `reveal.rs`：只对光标所在段落/标题按原文重解析，显示光标接触的 Markdown 标记，文字逐字对应原文。光标、选区、删除都作用于原文。 |
| 分栏边界 | `markdown_live()` 只在"预览区 == 编辑区"（只看预览、无分栏）且文档可写时为真；**分栏右栏仍是只读预览**，不存在"右栏点选落光标"（`winc-app/src/app/preview/markdown.rs:1112-1119`）。 |
| 形态来源 | Winc 是代码编辑器优先的产品，Markdown 可编辑预览是源码编辑器（多光标/查找/LSP/终端等）之上的附属视图；它没有 Aimio 式的独立 Markdown 所见即所得编辑器。 |

### 2. Aimio 当前架构（对照）

| 项 | 事实 |
|---|---|
| 活文档 | `RichDoc` 是唯一活文档（ADR-0023），预览/编辑/译文/分栏共享同一 `RichDoc` 与同一 `LayoutCache`；`RichDoc.source` 是当前 Markdown 文本投影，编辑事务经 `resync` 按源区间补丁写回。 |
| 编辑状态 | 两套：`RichEditor`（`RichDoc` + `DocSelection` + 历史）与源码编辑器 `EditorState`（`App.editor: String` + 光标/选区/历史）；`sync_rich_to_app` 每笔事务把 `RichDoc` 导出写回 `app.editor`，从源码回编辑页时文本不同则 `RichEditor::from_source` 重导入。 |
| 预览基准 | 编辑页 = 预览几何 + 编辑覆盖层；`RichDoc` 的块操作/表格/单元格等编辑事务是 Phase-10~20 已验收能力（richtext 27 个模块）。 |
| 现有映射 | `scroll_sync.rs` 只做顶层块级比例换算（`byte_to_anchor`/`anchor_to_byte`）；行内级 `DocPos ↔ 源字节` 映射尚不存在。 |

### 3. 体量事实（近似行数）

Aimio（当前工作树）：

| 模块 | 行数 | 说明 |
|---|---:|---|
| `aimio-markdown/src/document` | 13,021 | 42 文件；含模型/导入/导出、编辑事务 `edit` 1,036、`history` 925、`sync` 240、`convert` 1,608、`mutation` 466、`block_ops` 118、`inline_rules` 537、`paste` 506、`clipboard` 508 等 |
| `aimio-markdown/src/typeset` | 10,021 | 排版基座 |
| `aimio-markdown/src/semantic` | 4,269 | L1 语义归一 |
| `aimio-markdown/src/parse` + `query` + `scene` | 4,416 | 解析 / 查询 / 场景 |
| `aimio-editor/src` + `aimio-app/src/editor` | 3,845 | 源码编辑器（模型/行布局/高亮/查找/命令/视图） |
| `aimio-app/src/richtext` | 6,864 | 所见即所得覆盖层（选区/输入/命令/表格/块拖拽/浮层等） |
| `aimio-app/src/workspace/reading_base` | 1,836 | 阅读基座（含只读选区/复制） |
| `aimio-app/src/md_base` | 1,986 | 基座 cpui 适配 |

Winc（`0.4.0`，同类能力）：

| 模块 | 行数 | 说明 |
|---|---:|---|
| `winc-core/src` | 9,036 | 文本/编辑/撤销/差异基础 |
| `winc-editor/src/document` + `editing` | 23,259 | 文档/磁盘/编码/大文件/LSP/多光标/查找/折叠/粘贴/snippet 等 |
| `winc-app/src/app/editor` + `view/editor` | 22,935 | 源码编辑器交互与绘制（含终端/差异/小地图等） |
| `winc-preview/src/markdown` | 12,721 | 解析 + `SourceMap` + reveal + 写作规则（enter/format/cells/paragraph/emphasis 等） |
| `winc-typeset/src` | 11,155 | 排版 |
| `winc-app/src/app/preview/markdown` | 13,126 | 可编辑预览交互（live/live_caret/writing/selection/drag/table/links/slash/block_menu 等） |
| `winc-app/src/view/preview/markdown(.rs + 目录)` | 3,206 | 预览绘制 |

说明：Winc 的 95k 中相当部分是代码编辑器通用能力（LSP/Git/终端/二进制查看/多光标等），与 Aimio 的 Markdown 场景无关；与 Markdown 直接对照的是预览侧约 4 万行（解析 1.27 万 + 排版 1.12 万 + 可编辑预览交互/视图 1.63 万），以及文本编辑器主干中选区/撤销/IME/输入的基础部分。

### 4. Winc 化的删除面与重建面（基于上表的推演）

| 类别 | 内容 | 量级 |
|---|---|---|
| 可删/降级 | `RichEditor` 编辑事务/历史/回写/结构编辑：`document/{edit,history,sync,convert,mutation,block_ops,inline_rules,paste,clipboard}` 等 | 约 6 千行（import/model/parse 仍要保留给解析视图） |
| 可删/重建 | `aimio-app/src/richtext` 27 个覆盖层模块（选区/光标/命令/输入/表格/callout/块拖拽/斜杠/链接面板/上下文菜单/查找…） | 约 6.9 千行；需按"源文本编辑规则"重写 |
| 保留 | `parse` + `RichDoc` 作为解析视图（不再承载编辑事务）+ `semantic` + `typeset` + `scene` + `query` | 约 2.2 万行 |
| 保留并扩展 | 源码编辑器内核（`aimio-editor` + `app/editor`，现有 3.8 千行：文本模型/行布局/着色/查找/选区命令/IME） | 需扩成统一编辑主干：块级编辑规则（Winc 的 enter/format/cells/paragraph 一类）、reveal 显示、选区与隐藏标记处理、解析滞后补偿（`Drift`）、源字节坐标接入全部页面 |
| 新增 | 行内/块内 `SourceMap`（文字偏移 ↔ 源字节）与编辑后漂移补偿，进入 `parse` 或 `RichDoc` | Aimio 无现成实现；Winc 对应 `winc-preview/src/markdown/source.rs` 等 |
| 迁移验收 | Phase-10~20 已验收的富交互全部要在新模型上重建并回归（表格单元格、callout 头、块拖拽排序/手柄、斜杠/转换菜单、链接/图片/引用图面板、公式/Mermaid 源码框、输入辅助、IME、查找替换等） | 需完整回归 |

### 5. 与当前诉求的直接关系

- Winc 化后，"所见即所得 ↔ 源码"切换天然共享同一光标（同一源字节坐标），不再需要两套会话之间的交接。
- 但 Winc 的分栏右栏仍是只读（没有右栏落光标）；"分栏右栏选字/落光标同步到左栏"即使在 Winc 式统一模型里也要另加只读点选交互——统一模型只省掉坐标换算，不自动提供该功能。
- 映射本身不会消失：Winc 也需要 `SourceMap` + `Drift` 把排版文字位置换算回源字节，只是它只有一个编辑状态。

## 结论

1. **Winc 的统一来自"源码文本是唯一编辑模型"这一地基**：唯一文档（rope + 选区）是源码文本，Markdown 预览是同一文本的渲染视图 + `SourceMap`；可编辑预览没有第二份文档模型，所以没有跨编辑器光标交接。它仍然存在 `SourceMap` 映射，并非"无需映射"。
2. **Aimio 现有地基相反**：`RichDoc` 结构化模型是唯一活文档与编辑真源，源码是导出投影，源码编辑器是独立字符串编辑器。ADR-0023 把这套定为所有页面共享的基准。
3. **全量 Winc 化不是纯减法**：可删的结构化编辑事务约 6 千行，但要重写约 6.9 千行的所见即所得交互层，并把 3.8 千行的源码编辑器扩成含块级编辑规则/reveal/漂移补偿的统一主干（Winc 对应预览交互侧约 1.6 万行 + 规则/解析侧），同时重新验收 Phase-10~20 全部富交互。净代码量未必下降，工期与回归风险高。
4. **"统一坐标 + 模型自带 SourceMap"是介于两者之间的减法**：保留 `RichDoc` 活文档与现有交互，只把光标/选区的规范坐标定成源字节、让 `RichDoc` 维护行内 `SourceMap`，即可删掉散装的切换交接/比例估算逻辑，得到 Winc 式"页面共享一个坐标"的收益，而不重建编辑器。
5. **对分栏右栏点选**：Winc 本身不支持（右栏只读），统一模型不会自动带来该能力；仍要在只读预览上加点击/选区到源字节的映射与光标层。

## 对本项目的影响

- 若近期诉求仅是"切换不乱跳 + 分栏右栏点选可同步"：路线是统一坐标 + `RichDoc` 自带 `SourceMap`，不启动 Winc 化；需另立 ADR（修改/补充 ADR-0023 的"唯一活文档"表述）和设计稿。
- 若长期确实想让源码成为唯一真源（如面向代码编辑器式能力、大文件性能、单套撤销/光标）：应单独立项（Phase / ADR），先做小范围原型（一个段落 + `SourceMap` + 切换）验证编辑规则层工作量，再决定；不宜与当前 Q 行混合。
- 无论选哪条，Winc 的 `SourceMap`/`Drift`/reveal 是可直接借鉴的思路（只读，不抄代码）；`research/24` 已有 plinth/Winc/ArcMD 的同类事实。

## 更新记录

- 【2026-12-31：初稿】只读 Winc 0.4.0 源码与 Aimio 当前工作树，补充统一模型事实、体量对照与 Winc 化推演。
