# Phase-23 设计稿 00：统一预览基准与页面叠加层

- 状态：✅ 已实现并所有者实机验收通过（2026-12-26）
- 日期：2026-12-26
- 关联：[ADR-0023](../../adr/ADR-0023-single-live-document-preview-baseline.md) · [Phase-23 方案](../../plans/phase-23-page-boundary-and-preview-baseline.md) · [Phase-12 设计稿 00](../phase-12/00-unified-markdown-base.md) · [ADR-0017](../../adr/ADR-0017-editor-display-uses-base.md) · [standards/11](../../standards/11-backend-first.md)
- 何时读：动文档会话、`LayoutCache`/`typeset`/`semantic`/`query`、预览/编辑/译文/分栏渲染或滚动前。

## 1. 边界与唯一基准（硬规则）

| 层/页面 | 职责 | 禁止 |
|---|---|---|
| 基座 `aimio-markdown`（parse/document/semantic/typeset/scene/query） | 解析一次、唯一 `RichDoc`、唯一 `LayoutCache` → `LaidDoc` 几何（块表/id/高度/tops/间距/对齐/HTML 分组/表格列宽）、场景/命中/锚点查询 | 按页面模式增删块、改高度/间距/对齐；让缓存键丢失块身份 |
| 文档会话（app 内编排，纯逻辑归后端） | 持有唯一活文档 `RichDoc` + 唯一 `LayoutCache` + 唯一视口状态；编辑事务改内存模型标 dirty；保存时导出 Markdown 写盘；派生数据（大纲/翻译单元）由同一模型产生 | 解锁/锁回时重解析/克隆第二份 doc；把导出字符串当渲染真源重新解析 |
| 预览页 | 基座几何的唯一呈现；基准 | 私有排版/估算/间距补丁 |
| 编辑页 | 预览几何 + 编辑覆盖层（光标/选区/IME/拖拽/菜单/工具条/源码卡/临时浮层） | 第二份 doc/缓存/LaidDoc；`editing` 改几何；`scroll_to`/像素恢复补丁 |
| 译文页 | 预览几何 + 另一文字层（同节点文本替换，保留结构与 `BlockId`；仅折行高度变）；对照=在此之上叠加显示 | 逐块重拼 Markdown 重新解析；逐行 `layout_row`/`row_spacing`/`estimate_row`/手算 tops/window；独立滚动真源 |
| 分栏页 | 预览几何（右栏即同一预览）+ 左源码与右预览的锚点同步层 | 百分比进度同步；各自锚点重置；另起右栏视口 |
| 缩略图 | 预览几何缩放/裁切 | 独立排版 |

修复归属：任何页面显示/解析/排版/几何/滚动缺陷先在基座或文档会话修根因；确需页面配合
只写薄适配/叠层，不造第二套算法。

## 2. 不变量

- **I1 单一身份**：`LaidDoc.blocks[i].id == rich_doc.blocks[laid.sources[i]].id`；`BlockCacheKey`
  必含 `BlockId`；任何语言/重复内容块不共享携带错误 id 的 `LaidBlock`。
- **I2 单一几何**：同文档/宽度/主题/显示参数下，预览与编辑的 `blocks.len()`、逐块 id/高度、
  `tops`、`total_height`、块间距、对齐一致；`DisplayOptions.editing` 不改几何。
- **I3 单一活文档**：预览与编辑渲染读取同一份 `RichDoc` 与同一份 `LayoutCache` 输出；
  解锁/锁回不 import、不 clone 替换、不 reparse。
- **I4 编辑只叠层**：编辑覆盖层（光标/选区/IME/菜单/工具条/源码卡/浮层）不进入基座块表、
  不改变块高/tops；空段落/空单元格/空 HTML/Definition 不只在编辑态占高度。
- **I5 统一视口**：所有页面用同一 `DocViewport`/锚点换算（`BlockId + 块内偏移`）；页面切换
  只传锚点、不传像素回退；无多份 reset/scroll_to/anchor 标志。
- **I6 译文保结构**：译文是对原 `RichDoc` 节点的文本替换投影；块/子块/HTML 分组/对齐栈/
  表格/列表/引用结构与 `BlockId` 不变；仅折行与由此产生的高度变化；无逐行重解析/重排版。
- **I7 分栏锚点同步**：左右同步按块/源区间锚点对应；切入/切出/换文档/开关译文不跳位。
- **I8 保存边界**：编辑只改内存活文档与 dirty；原文/磁盘仅由保存动作导出写回。

## 3. 现状错点（2026-12-26 实测）

| 位置 | 错点 | 归属 |
|---|---|---|
| `typeset/cache.rs:53-65` | `BlockCacheKey` 不含 `BlockId`（仅 `origin_hash`）→ 重复 `</div>`/并排 div 复用首块 `LaidBlock` 的 id；CHANGELOG 预览 id 序列 `…10,7,12,13,10,10…` ≠ `RichDoc` `…10,11,12,13,14,15…` | 基座 |
| `semantic/block.rs:234-242` | 空渲染 HTML 块仅 `editing` 追 `EmptyParagraph` → 预览 0 高/编辑 26 高 | 基座（页面需求污染） |
| `typeset/blocks.rs:19-40` | `layout_empty_paragraph` 编辑态返回 `body.line_height`（26）→ 空段落/容器末尾空段/空 HTML 占位两侧高度差 | 基座（页面需求污染） |
| `semantic/block.rs:302-312` | `editing=false` 裁段落首尾空白、编辑保留 → inline 模型分叉 | 基座 |
| `typeset/source_box.rs`、`layout.rs:380-385` | 编辑态 `Definition` 源码框、源码卡走块高 → 预览跳过 Definition、编辑多高度 | 基座 / 编辑层 |
| `richtext/bridge.rs:175-206` | `ensure_rich_session` 从 `app.editor` 文本重新 `RichEditor::from_source` | 页面（编辑） |
| `richtext/bridge.rs:92-106,209-225` | `flush_rich_to_reading` 克隆 `source_rich`；`sync_rich_to_app` 导出文本再防抖 `reparse_units` | 页面（编辑） |
| `workspace/reading_base/mod.rs:35-59,143-158` + `richtext/state.rs:53-72` | 两份 `LayoutCache`、两份 `scroll_anchor/pending_anchor`、各自 `scroll_offset_for + page_top` 恢复 | 页面（预览/编辑） |
| `richtext/bridge.rs:71-152`、`panes.rs:223-238`、`richtext/mod.rs:187-191,423-446` | 像素偏移 `preview_scroll_reset` 与锚点双轨；`scroll_to`/`refocus`/各覆盖层写滚动；同帧新旧偏移混用 | 页面（预览/编辑） |
| `translate/translate_base.rs:64-127,143-199`、`translate_view.rs:26-38`、`translate/mod.rs:270-285`、`aimio-translate/src/view.rs:104-214` | 译文行按块重拼 Markdown → 每行重新 `parse_rich` 成独立 `RichDoc` → 逐行 `ReadingBase+LayoutCache` 排版 → `row_spacing`/`estimate_row`/手算 tops/gaps/window/滚动 | 页面（译文）+ 误下沉 `row_spacing`/`layout_row` |
| `workspace/scroll_sync.rs:30-100`、`panes.rs:27-29`、`document.rs:182` | 分栏按 `progress()` 百分比同步；三处分散重置 anchor；首帧编辑器优先拽右栏回 0 | 页面（分栏/预览） |

实测：预览 vs 编辑总高差 README.md 350、CHANGELOG.md 402、README.en.md 507；
README.md 编辑滚到底 top 块 53 → 锁回预览 top 块 45；README.en 同块内偏移 40.8 → 3.2。

## 4. 目标结构与改动清单

### 4.1 基座 / 文档会话

1. `BlockCacheKey` 加 `block: BlockId`；`estimate`/`placeholder` 随之按块身份隔离。
2. 几何去 `editing` 分叉（I2）：空段落/空 HTML 块/空表格单元格/容器空段
   在预览与编辑产同一块表与高度；编辑态仅保留 0 高锚点行/映射元数据供覆盖层查询；
   `editing` 只可改非几何 items/标记；`definition` 源码框等编辑 UI 移入覆盖层（阶段 C）。
3. 唯一文档会话：唯一 `RichDoc` + `LayoutCache` + `LaidDoc`；`RichEditor` 收缩为共享文档上的
   事务/选区/历史/IME 层；预览、编辑、译文、缩略图读同一模型与缓存；保存才导出；派生数据
   （大纲/翻译单元/译文）由同一模型投影，不再从文本重新导入渲染。
4. 统一 `DocViewport`（offset + 锚点 + 换算/clamp）；预览/编辑/分栏共用；删除所有页面级
   偏移恢复/双轨标志。

### 4.2 页面层

- 预览：只渲染基座 `LaidDoc`/Scene + 只读覆盖层。
- 编辑：同几何上叠光标/选区/IME/菜单/工具条/源码卡（覆盖层不占基座几何）；编辑事务直接
  改活文档；不再有独立缓存/滚动恢复。
- 译文：把翻译结果作为原 `RichDoc` 节点文本替换（保留结构/id）生成显示模型；同一基座
  `LayoutCache` 排版；仅译文/对照两种显示层；删除行式重排链路与估算。
- 分栏：右栏渲染同一预览几何；左右按源区间↔块锚点映射同步。
- 结构守卫：拦截 app 私有排版/间距/估算/百分比同步、克隆文档重解析、editing 改几何。

## 5. 测试与验收

- 基座测试：重复块 id 一致性；预览/编辑同文档（含 ArcMD 结构夹具：重复 `</div>`、
  `<div align=center>`、并排 column div、表格、details、徽标链）块数/逐块 id/高/tops/总高相等。
- app 测试：解锁/锁回零重解析、同锚点；任意滚动位置切换不跳块；编辑覆盖层不改几何；
  译文英文→中文结构/id/对齐/间距一致（仅折行差）；分栏按锚点同步；保存前磁盘不变。
- 回归夹具（去外部路径，沉淀项目内代表性片段）；门禁 + 实机验收三篇示例；安装版重建。

## 6. 取舍

- 预览页现状即视觉基准，不为编辑态额外占高度；空段落光标/命中由覆盖层与 query 基于模型
  落点实现，不靠撑高布局。
- 编辑态源码卡/Definition 编辑框改为覆盖层呈现，不改变基座块表；若未来需要撑开正文，
  必须由基座统一规则同时作用于预览与全部页面（另立设计）。
- 译文对照模式也由同一基座排版，不重新解析结构；对照只决定显示哪些文本层。

## 7. 实施落点（2026-12-26）

- **阶段 A 基座**：`BlockCacheKey` 纳入 `BlockId`；空段落/空 HTML/尾随空白/行尾折行两态同几何；
  估算缓存按内容/环境/宽度共享但占位仍按当前块 id；`Definition` 源码框统一为基座块
  （预览与编辑同显，不再按 `editing` 隐藏/增删块，替代原设想的覆盖层方案，以确保 I2 块表一致）。
- **阶段 B 单一活文档**：活文档只存 `RichEditor.doc`；首屏前缀→整篇仅升级一次，编辑态/锁回/
  后台派生解析不替换活文档与块 id；预览与编辑共用 `App.base_reading.cache`；编辑只改内存，
  磁盘仍只由「保存」写回。
- **阶段 C 统一视口**：`workspace/doc_viewport.rs` 为预览/编辑/译文唯一视口（`offset` + 锚点
  + `pending_anchor` + `reset_top`）；删除 `preview_scroll`/`preview_scroll_reset`/
  `translation_scroll`/编辑侧 `view_offset`/`scroll_to`/`pending_anchor`/`anchor` 与
  `ReadingBase` 锚点字段；锁/解锁、切译文、回焦只传锚点，不传像素回退。
- **阶段 D 译文投影**：`aimio-translate::project_translation` 在原 `RichDoc` 上按单元顺序做
  节点文本替换（段落/标题/表格单元格；保留块/子块/HTML 分组/对齐/表格行列/`BlockId`），
  译文片段经 `document::import_inline`/`import_table_cells` 解析行内与表格；文本替换后刷新
  `origin_hash` 以进入基座缓存键；删除 `render_blocks*`、译文行 Markdown 重拼与逐行重解析；
  对照模式在原文后追加译文/未译链接（同一块结构内，高度随文本变化）。
- **阶段 E 分栏同步**：`scroll_sync` 改用源码字节位置 ↔ 块锚点映射（`byte_to_anchor`/
  `anchor_to_byte`）；切入分栏按来源页位置初始化，编辑器滚动按锚点换算右栏偏移并在同一次
  布局写入右栏滚动容器（不隔帧设 `pending_anchor`，避免跟随侧步进）；程序写入后的回声
  不算用户滚动，避免两侧互拖、打断滚轮滑行；右栏滚动把编辑器滚到对应源码行；删除百分比进度同步。
- **守卫**：`phase23_guard.rs` 固化旧字段/行式链路不得回潮；基座 `preview_edit_geometry.rs`
  覆盖重复块 id/ArcMD 结构/窗口滚动；app 回归覆盖预览=编辑几何、锁回保持单一活文档与磁盘边界、
  译文投影保留结构与 `BlockId`、分栏按锚点跟随。
- **未纳入本轮**：编辑态展开源码卡仍是共享折叠状态并改变该块高度（与预览代码块展开同属用户
  交互态，不参与预览/编辑默认几何对齐）；`Definition` 在预览可见为对旧「阅读隐藏」行为的明确更改。
