# 工作上下文交接卡

- 更新：2026-12-31 · 会话主题：**Phase-29 M1 源码显示态迁移（editing 几何分支 → SourceDisplay）** · 当前分支 `phase-29-unified-source-truth`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.4（已发布，版本号未升）**；仓库 `qingbird1983/Aimio`（public，base `main`）。
- Phase-29「源码单一真源与统一编辑坐标」已立项并开工准备完成：
  - [方案](../docs/design/plans/phase-29-unified-source-truth.md)（M1~M4 范围合同与验收 A1~A11）
  - [设计稿 00](../docs/design/specs/phase-29/00-unified-source-truth.md)（`TextDoc` 唯一真源、`SourceSelection` 源字节协调、`SourceMap`、`SourceDisplay` 单开+标记显隐、手势总表、行号与源码页一致、删除清单与守卫）
  - [ADR-0026](../docs/design/adr/ADR-0026-source-text-single-truth.md) 已生效；ADR-0023 决策 1/5 标注部分被修订
  - [调研 46](../docs/design/research/46-winc-unified-editor-refactor-evaluation.md) 已登记
- M1 已落六批（分支 `phase-29-unified-source-truth`）：
  1. `aimio-markdown` 新增 `SourceMap`（解析期 AST 原文分段映射：`to_source`/`from_source`/`block_range`/`block_at_source` + `document::{doc_to_source, source_to_doc, source_range_of_block}`），`RichDoc` 携带映射；`import.rs` 拆分 `import_inline.rs` 守 600 行；`tests/source_map.rs` 10 项通过（含 callout 正文逐行去 `> ` 前缀映射回原文、源码块/空单元格/空段落锚点与编辑后刷新）。新增规范选区类型 `SourceSelection`（`document::selection`，`aimio-editor` 重导出）+ `RichDoc::source_selection`/`doc_selection` 与 `SourceMap::doc_selection_to_source`/`source_selection_to_doc`（方向保留/字符边界吸附）。编辑提交后 `SourceMap` 刷新（当前整篇重解析映射回块 id，M3 改增量；`source_map/remap.rs` 已将 `source_map.rs` 控制在 600 行内）。
  2. 源码视图测量统一（D4 首步）：`aimio-editor` layout 去掉 ASCII 固定格/逐字求和，新增共享 `width_of`（整段 shaping 量测、Tab 四空格一致），`build`/`caret_x`/`hit` 全用整段量测；绘制 `paint.rs` 按同一 `aimio_editor::width_of` 计算每段 x 并与排版同源；新增非加性 shaping（kerning）单测。
  3. 唯一 `SourceSelection` 接入 app：删除 `ReadingBase.selection` 与 `App.source_selection`；`RichEditor.selection` 改为 `SourceSelection`（整篇源字节，编辑/撤销/重做/历史都存源字节；`doc_selection()`/`doc_caret()` 仅在规划与绘制边界换算 `DocSelection`），阅读页/译文/分栏/锁回编辑共用同一选区，阅读页点击/拖选/双击/Ctrl+A 经 `SourceMap` 写入源字节；`query::{reading_pos_to_source, source_to_reading_pos}` 提供换算；`reading_base` 渲染/右键菜单改为接收 `&mut SourceSelection`。边界：`RichEditor` 仍是过渡期模型会话（M3 换 `TextDoc`），`DocSelection` 仍在其规划接口内部瞬时使用；源码页 `EditorState.cursor` 尚未并入会话选区（M2）。
  4. `scroll_sync` 删除整块高度比例估算，源字节 ↔ 右侧视口改为块锚点 + 块内行几何（`block_index_at_source`/`byte_to_anchor`/`anchor_to_byte`，经 `query` 的源字节↔阅读坐标换算，不按整块高度比例；markdown 标记/块间空白处可短暂驻留，分栏滚轮跟随测试改为容错偶发驻留且防隔帧卡顿；单测覆盖块边界与块内锚点）；新增 `typeset::{SourceDisplay, MarkerTransient}` 骨架（`expanded: Option<BlockId>` 单开、`marker_pins` 编辑平移/失效丢弃、`clear`/`retain_blocks`，2 项单测），`App.display` 挂载并在切文档/清文档/离开文档页时清空；新增阅读选区解锁入编辑不丢测试。边界：`SourceDisplay` 尚未接入布局/缓存键（M2 统一源码展开层接线），`ScrollSyncAnchor`/`DocViewport.anchor` 仍保留 `(BlockId, f32)` 视口像素锚形态。
- M2 第 1 批（当前工作树，未提交）：`aimio-editor` 新增 `TextDoc`/`TextEdit` 统一文本内核基础：文本、`LineIndex`（整篇 1 起 `line_of`/`line_count`）、`SourceSelection`、`revision`、按 `EditKind` 合并的文本补丁撤销/重做、`is_dirty_vs`、`reset`；原编辑 patch 类型更名 `TextPatch`。11 项单测覆盖选区方向、UTF-8/越界吸附、连续输入/退格删除合并、粘贴分隔、redo 栈保留、CRLF 行号与 dirty。边界：尚未接入 App/源码页（下一步替换 `App.editor` 第二副本与 `EditorState` 历史；源码页、展开源码块将共用 `TextDoc`）。
- M2 第 2 批（当前工作树，未提交）：`aimio-markdown::query` 新增源查询与双击展开路由（`hit_source`/`caret_rect_for_source`/`selection_rects_for_source`/`selection_text_source`/`double_click_expand_target`/`source_expand_kind` + `SourceExpandKind` 十类与 `ALL`），4 项单测；`aimio-config::Config` 新增 `editor_expand_kinds`（缺省全开，serde 缺字段回填全开，2 项测试）；`aimio-editor::TextDoc`/`TextEdit` 内核与 `SourceSelection`/撤销合并/整篇行号已立（11 项测试）。边界：上述 API 尚未接入 app 交互与设置页；源码页仍用 `App.editor` + `EditorState` 旧链路，下一步迁 `TextDoc` 与统一源码展开层。
- 所有者 2026-12-31 定稿的交互口径（唯一）：所见即所得编辑页单击可编辑区落光标、单击不可编辑区（图片等）仅选中无反馈、双击任意块渲染区域在块下方展开本块源码（含代码块/表格/公式 Mermaid/图片/HTML/frontmatter；编辑页单开、双击其它块自动收叠当前块、源码块外单击收叠、展开源码编辑区内双击选词不折叠）、链接仅 Ctrl+单击打开、公式/Mermaid 浮层源码面板统一并入源码块、展开源码行号=源码页同位置真实行号、设置页 `editor_expand_kinds` 多选控制可双击展开的块类（默认全开）。
- M1 第 5 批：`set_layout` 切换时源选区与源码页 `EditorState.cursor` 双向交接（`sync_editor_selection_to_source_cursor` / `sync_source_cursor_to_editor_selection`，源字节经簇文档/编辑字符串吸附；Preview↔Source、Preview→Split 保持同一选区，Split→Preview 聚焦源页时以源页光标为准）；新增测试 `layout_switch_keeps_selection_between_preview_and_source`。边界：源码页仍以 `EditorState.cursor` 为主输入光标，尚未换成会话选区直接驱动（M2 `TextDoc` 迁移）；分栏右栏点选连续回写左栏源码选区仍属 M4。
- M1 第 6 批：`SourceDisplay` / `MarkerTransient` 正式接入布局基座：`LayoutEnv { display, transient }`、`DisplayKey` 携带两者、块/估算缓存键含共享显示状态哈希（测试 `source_display_and_transient_participate_in_layout_cache_key`）；阅读页（经 `reading_base::render_document`）、编辑页、翻译页/缩略（传空显示态，不展开）全部走同一布局输入，`App.display` 改变后预览/编辑布局键同步刷新（测试 `shared_source_display_reaches_preview_and_editing_layout_keys`）。
- M1 第 7 批（当前工作树，未提交）：`semantic`/`typeset` 的 `editing` 几何分支迁到共享 `SourceDisplay.expanded`：
  - `semantic` 去掉 `editing` 参数（段落尾随空格统一保留，空 HTML 不再插占位语义块）；`typeset` 的 `BlockEnv.editing` 删除、`env_hash` 不再含编辑标记；`layout_editing_block` 分叉删除，公式/图片媒体槽与预览统一登记（源码/链接/放大元数据两态一致）。
  - 源码卡/frontmatter/Mermaid/HTML/媒体源码展开只由 `SourceDisplay.expanded` 驱动且单开、展开即全高（去掉 reveal 渐显几何）；预览与编辑共用；预览 frontmatter 展开改为同一可编辑源码卡（去掉旧只读 YAML 卡片）；预览媒体源码按钮接入（`ReadingBase.source_target` 记录块级/媒体槽目标）；预览 Mermaid/图片现在同样暴露源码入口。
  - 结构守卫 `editing_flag_stays_out_of_semantic_and_geometry_layout` 锁定 `semantic` 与其余 `typeset` 文件不读 `editing`。
  - 边界：`DisplayOptions.editing` 暂留仅作非几何交互覆盖层门控（`CalloutEdit`、`CodeLanguage`、空段落/空单元格零高光标锚点），不参与高度/源码卡几何；旧公式/Mermaid 浮层源码编辑保留至 M2；阅读页媒体槽目标记录仅在阅读页本地，切编辑时同块媒体槽目标未共享（M2 统一展开层收口）。

## 下一轮（按优先级）

1. **Phase-29 M1 续作**（分支 `phase-29-unified-source-truth`）：
   - 已做：`SourceMap`（解析期，含 callout/源码块/空单元格/空段落锚点与编辑后整篇重解析刷新）+ 10 项单测 + `RichDoc` 携带；`SourceSelection` 类型与 `DocSelection ↔ 源字节` 互转；`import` 拆分 `import_inline`；源码视图改整段 shaping 测量（`width_of` 共享 + 绘制同源）；`ReadingBase.selection` 与 `App.source_selection` 已删除，`RichEditor.selection` 改为唯一 `SourceSelection`，阅读/译文/分栏/锁回编辑共用并经 `SourceMap` 换算。
   - 待做：症状基线复现测试（编辑 vs 预览几何差、源码框 vs 源码页）；源码页 `EditorState.cursor` 并入会话选区（`TextDoc` 已立，下一步接入 App/源码页并删 `App.editor` 第二副本）；清理剩余非几何 `DisplayOptions.editing` 交互覆盖层门控（迁入瞬态层或 M2 统一展开层）；M2 源码展开层（统一公式/Mermaid 源码编辑入口、跨页面媒体槽目标共享）；分栏右栏选区连续回写左栏（M4）；`SourceMap` 刷新改为增量/单源重解析（M3，现为整篇重解析 shortcut）。
2. M2（`TextDoc` 内核、源码页迁移、手势总表落地、单开源码块展开层、公式 Mermaid 并入、行号、设置页 `editor_expand_kinds`、标记显隐）；M1+M2 合并验收发布，不带"无法编辑公式"空窗。
3. 其余待办见 roadmap §3 Backlog；Actions runner 恢复后可重跑受影响 workflow。

## 自验（本轮）

- **passed**：`cargo fmt --all`；`cargo clippy -p aimio-editor --all-targets -- -D warnings`；`cargo test -p aimio-editor`（含 `TextDoc` 11 项）；前一提交已通过全工作区 `cargo clippy`/`cargo test --workspace`；`scripts/check-size`；`scripts/check-secrets`。
- **not run**：无。
