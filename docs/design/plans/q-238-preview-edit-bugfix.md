# Q-238 预览 / 编辑体验修复批次（所有者点名 5 条）

- 状态：进行中（2026-12-30；①~⑤已实现待验收；⑤含浮层输入框多行自动换行）
- 日期：2026-12-30
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1.1 · [visual-baseline](../ui/visual-baseline.md) ·
  [editing-flow-checklist](../ui/editing-flow-checklist.md) D06 · [ADR-0017](../adr/ADR-0017-editor-display-uses-base.md) ·
  [standards/11](../standards/11-backend-first.md) · [standards/12](../standards/12-interaction-first.md)

## 1. 范围（所有者点名）

1. 预览（仅译文）模式下有序列表块未回填译文，而对照 / 双栏正常。
2. 超宽表格横向滚动到最右时右边被裁。
3. 代码块正文与标题栏空白偏大，需缩小。
4. 预览模式下隐藏右侧悬停复制按钮。
5. 编辑模式下公式编辑统一为行内公式浮层弹窗模式。

## 2. 根因与方案

### ① 仅译文模式有序列表未回填

- 根因：`aimio-translate::projection::project_blocks` 递归容器（List / ListItem / Blockquote /
  FootnoteDefinition）后没有把子块 `changed` 传回父块，顶层容器块的 `origin_hash` 未刷新；
  排版缓存键 `typeset/cache_window.rs::doc_signature` 只看顶层块 `origin_hash`，复用旧布局。
- 修复：递归返回 `changed`，容器有子块变化时用 `semantic_hash(block)` 重算并继续向上传播。

### ② 超宽表格（>5 列横滚）右边线缺失

- 根因：>5 列固定最小列宽进入横向滚动，表格总宽大于列宽；外框 `Item::Border` 按总宽绘制，
  初始视图右边线落在列宽之外被画布裁掉（左边线可见）；滚动后 `scroll_clip` 又把外框平移/裁剪，
  外框行为随滚动偏移漂移。
- 修复：横滚表外框固定为可视区宽度（`table_layout` 中 `scroll` 表 `Border` 宽 = 列宽），
  `scroll_clip::apply` 对「宽恰等于滚动区」的 `Item::Border`（横滚表/卡片视口框）不平移不裁剪，
  内部列线/表头背景仍随内容滚动；补回归 `wide_table_viewport_frame_keeps_left_and_right_borders`
  （初始与滚到最右左右边框像素均在）。

### ③ 代码块空白偏大

- `render/typography.rs` `CodeSpec.body_pad_top` 12 → 4（标题栏语言胶囊行与下方代码内容间距；
  卡头 36 + 4 = 代码区起卡顶 40，对称缩放随 `z` 自动生效）；同步
  [visual-baseline](../ui/visual-baseline.md) 代码块规格。

### ④ 预览模式隐藏表格右侧悬停复制按钮（仅表格）

- 核心 `UiState` 新增 `hide_table_copy: bool`（默认 false）；仅表格右上复制按钮在排版期不生成。
  代码块 / Mermaid 顶栏复制按钮保留（含成功态反馈）。
- 阅读基座 `workspace/reading_base/mod.rs::render_document` 构造 `UiState` 时置 `true`——预览、
  译文、对照共用；编辑页走 `richtext` 自己的 `UiState`（默认 false）。

### ⑤ 编辑模式公式编辑统一为行内同款公式浮层

- 复用 `richtext/inline_edit.rs::MathEdit`：目标扩展为 `MathTarget::Inline(DocPos) | Block(BlockId)`，
  与行内公式同一浮层（TeX 输入框 + 实时预览 + Enter 应用 / Esc / 外点取消）；块公式预览按块级
  公式排版（`display=true`、`math.display_size`），浮层锚定公式本体（`query::block_math_rect`
  返回内容坐标，与场景命中坐标同口径再加画布原点一次；补普通与滚动后两处浮层坐标回归）；
  块公式悬停不再画媒体槽焦点环（与行内公式一致）。
- 进入入口：点击块公式本体（核心新增 `query::block_math_at` 定位媒体槽对应 `MathBlock` 块 id，
  含嵌套子块）、键盘导航进入公式块、光标停在公式块按 Enter（`open_selected`）。提交经
  `edit_source_block` 一步撤销写回块 tex，随后把光标移出公式块（`leave_media_block`）；取消时
  若光标在公式块内同样移出。
- 块公式不再走源码卡：`typeset/source_box.rs::layout_math_editing` 仅保留媒体槽与 `source_path`
  供点击/锚点定位，不再登记源码与源码按钮；`blocks.rs` / `state.rs` 移除 MathBlock 源码卡判定；
  `aimio-editor::source_box::source_context` 移除 MathBlock 直改源码路径；`normalize_caret` 允许
  块公式作为键盘停靠点（无源码行文本）。
- i18n 新增 `richtext-block-math-label`（公式块 / Block formula）。
- 输入框多行自动换行与面板自适应：`ui::input::TextField` 增 `multiline` / `max_rows`（多行走自适应
  高度外框，不套单行定高 `frame`，否则内容溢出压到下方预览）；公式浮层输入框 `multiline(1).max_rows(6)`
  随超长 TeX 折行增高、超过 6 行内部滚动；Enter 仍提交（IME 组合期间交给输入法），定位按估算行数翻转。
  面板宽随渲染公式自适应（`math.w + 24`，下限 320、上限窗口宽 - 8），超窗口宽公式预览等比缩放
  （`paint_math_box` 增 `scale` 参数）；补回归 `long_math_tex_wraps_and_popup_fits_rendered_formula`
  （折行 + 不重叠 + 面板放宽 + 预览不超窗口 + Enter 提交），并 shot 自查长公式浮层截图；底部
  应用 / 取消 按钮行 `justify_end` 靠面板右下角。

## 3. 自验

- 目标测试：`cargo test -p aimio-translate projection`、`-p aimio-markdown`、`-p aimio-app --lib richtext::`、
  `reading_base::`、全量 `cargo test --workspace`；`cargo clippy --workspace --all-targets -- -D warnings`。
- 视觉待所有者实机走查：代码块间距、预览无复制按钮、块公式浮层。
