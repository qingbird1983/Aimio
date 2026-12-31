# ADR-0026 源码文本单一真源、统一编辑坐标与共享显示状态

- 状态：生效
- 日期：2026-12-31
- 关联：[ADR-0023](ADR-0023-single-live-document-preview-baseline.md)（决策 1、5 被本篇修订）· [ADR-0013](ADR-0013-rich-document-model-wysiwyg.md) · [ADR-0017](ADR-0017-editor-display-uses-base.md) · [research/46](../research/46-winc-unified-editor-refactor-evaluation.md) · [Phase-29 方案](../plans/phase-29-unified-source-truth.md) · [设计稿 00](../specs/phase-29/00-unified-source-truth.md)

## 背景

所见即所得与源码编辑各自持有文档真源、选区、编辑内核、文字测量与排版分支（`RichDoc` 活文档 + `App.editor` 字符串；`RichEditor` 事务 + `EditorState` + 源码框 `SourceContext`；`editing` 几何分支与源码视图自算字符宽）。实际后果是跨页光标/选区靠补丁交接、源码视图光标压字、编辑与预览几何不一致、源码框与源码页不是同一块。继续在双模型上补映射无法消灭这些缺陷。

## 决定

1. **Markdown 源码文本是唯一可变真源**（`TextDoc`：文本 + 行索引 + 撤销栈 + 唯一选区 + IME 预编辑）。保存直接写 `TextDoc`；`RichDoc`/`SourceMap` 降为可从源码重建的派生解析/排版视图，不再持有编辑事务/历史/导出回写。增量解析按顶层块重解析，结构敏感编辑回退全篇；交互读取不得滞后于编辑。
2. **源字节偏移是唯一规范坐标**：会话只存一个 `SourceSelection { anchor, caret }`；`DocPos`/排版偏移/屏幕像素只在一次命中或绘制换算内存在。显示文本与源码的对应由解析器生成的 `SourceMap`（逐字节段 + 生成文字对应点）提供；各页不得自持选区或比例估算。
3. **文本编辑内核唯一**：`aimio-editor` 的 `TextDoc` 承担源码页、所见即所得正文/表格/块操作、展开源码块的全部文本编辑；编辑命令是纯规划器产出 `TextEdit`，经 `TextDoc::apply` 一步撤销。删除 `RichEditor` 文档/历史/回写、源码框专用事务与独立排版链、`from_source`/`sync_rich_to_app`/`ensure_rich_session` 等双真源接线。
4. **测量与几何唯一**：`TextEngine` 是文字宽度唯一来源（源码视图按真实测量排版/绘制/命中同源，不用 ASCII 固定格/逐字求和）。`editing` 不再是几何输入；几何由文档 + 共享显示状态 `SourceDisplay`（`expanded: Option<BlockId>`、`marker_pins`）+ 宽度/主题决定，同一显示状态下预览/编辑/分栏 `LaidDoc` 一致。编辑瞬态（光标/选区/工具条、光标接触 reveal）走独立瞬态层，但标记渲染/折行与固定显隐共用同一路径；编辑辅助/源码展开不改 `editing` 分支。
5. **所见即所得终极形态与手势（所有者 2026-12-31 定稿）**：
   - 所见即所得编辑页：单击可编辑区域落光标直接编辑；单击不可编辑区域（图片、公式/Mermaid 渲染体、HTML/frontmatter 等）仅选中、无任何反馈动作；**双击任意块渲染区域**在块下方展开本块源码（含代码块、表格、图片、公式/Mermaid 等，块级统一路由）；**编辑页单开**（同时至多一个源码块；双击其它块自动收起当前块）；再次双击当前块收起；**在已展开源码块以外任意区域单击**先收起当前块再按原规则处理该次单击；展开源码编辑区内单击落光标、双击选词不折叠；链接仅 **Ctrl+单击**打开，单击不跳转。冲突旧实现一律按此改写。
   - 展开源码块即 `TextDoc` 的源区间视图：与源码页同一行布局/测量/输入/撤销；前方行号是**整篇源码真实行号**（同源码页同字节位置，不局部编号）。
   - 公式/图表类现有专用浮层源码编辑面板统一并入上述块下方源码展开层，不保留独立模式。
   - 设置页提供 `editor_expand_kinds` 多选（默认全开，可逐类关闭）：关闭的块类双击不展开、无附加动作；修改即时生效、不自动收起已展开块。
   - 语法标记可按源码区间固定显隐（`SourceDisplay.marker_pins`，预览/编辑一致）+ 编辑态光标接触 reveal 瞬态；ABI 统一经同一渲染器。
6. **迁移单向收敛**：Phase-29 按 M1~M4 推进，每步删旧机制；M1+M2 合并发布避免能力空窗；M2 起 `TextDoc` 即唯一真源（`RichEditor` 仅过渡期规划器），M3 完成删除。

## 后果

- 修订 ADR-0023 决策 1（唯一活文档落位改为源码文本，`RichDoc` 降为派生视图）与决策 5（`DisplayOptions.editing` 不再决定几何；共享 `SourceDisplay` 决定）；ADR-0023 的"预览是唯一几何基准、页面只做叠层"继续有效（扩展为同显示状态下几何唯一）。
- 修订 ADR-0013/0017 中 `RichDoc` 作为可编辑活文档/源码框独立排版的部分；WYSIWYG 富交互保留，但底层编辑改为源码事务规划。
- 跨页切选区、分栏右栏点选同步、源码框=源码页同区间、行号一致成为架构自然结果，不再需要映射补丁。
- 代价：改动跨 `aimio-markdown`/`aimio-editor`/`aimio-app`/`aimio-config`/`aimio-i18n`，需完整回归 Phase-10~22 交互与长文档性能；`SourceMap` 在表格/HTML/生成文字上的精度需覆盖矩阵与降级吸附。
- 交接与分工、显示状态生命周期、缓存/视口与验收场景见 Phase-29 设计稿与方案。
