# Phase-9 设计稿：源码编辑器（自研轻量 Markdown 源码编辑器）

- 状态：实施完成 · **所有者实机验收通过（2026-12-18）**（W0~W4 已落地，AI 侧测试/性能基准/亮暗 shot 自查通过；W0 结论见 §10、实施记录见 §11）
- 日期：2026-12-18
- 关联：[Phase-9 合同](../../plans/phase-9-source-editor.md) · [ADR-0011](../../adr/ADR-0011-self-built-source-editor.md) ·
  [roadmap](../../roadmap/00-roadmap.md) · [research/02-cpui-capability](../../research/02-cpui-capability.md) ·
  [architecture/02](../../../architecture/02-app-modules.md) · [visual-baseline](../../ui/visual-baseline.md) ·
  [layout-standards](../../ui/layout-standards.md)
- 何时读：实现/修改 `crates/aimio-app/src/editor/` 源码编辑器（模型、排版、着色、视图、查找、命令接线）之前

> 已确认口径（2026-12-18 grilling）：轻量自研源码编辑器；`aimio-app` 内自研控件（基于 cpui 公开
> canvas/painter/IME API，不改 cpui）；功能 = 行号 + Markdown 行内着色（复用现有词法器，代码块嵌套语言
> 高亮）+ 页边滚动条 + 当前行/行号高亮 + Tab/Shift+Tab（4 空格）；默认软折行、不加开关（行号只标逻辑行）；
> 文本模型 `String` + 行索引，不新增依赖，常规 ≤200KB 流畅、1MB+ 降级；列表/引用续行、自动配对、
> 查找增强、软折行开关未选，记 backlog 顺延。

## 1. 背景与现状事实

- 现源码页：`workspace/panes.rs::render_editor_pane` 用 `ui.textarea(&mut app.editor).mono().h_fill()
  .w_fill().unframed()`，`app.running`（翻译进行中）时 `.read_only()`；父容器 `px(24).pt(5).pb(12)`。
- 现有编辑能力（必须保持）：选区命令（加粗/行内代码/链接，`editor/editor_commands.rs`，依赖
  `ui.text_selection`/`replace_text`/`select_text`）；选区翻译（快照守卫后插入到选区尾）；查找/替换条
  （`editor/find_replace.rs`，应用层实现，`highlight` 背景高亮当前匹配）；右键菜单四项；dirty =
  `editor != saved_text`；保存/另存为/外部修改检查（`files/save.rs`）；分栏滚动同步（按滚动进度，
  `workspace/scroll_sync.rs` 用 `ui.scroll_metrics`/`set_scroll_offset` 读 `editor_response`）。
- 原版 Aimio 基线（`F:\Warehouse\Aimio`）：GPUI 编辑器 `EditorState.language(Markdown)
  .line_number(true).searchable(true)`，只读冻结 `running`，右键菜单同四项。
- cpui `textarea` 限制（查 cpui 源码）：文本整篇单一前景色，`highlight(range, color)` 仅画在字后
  的背景高亮；无行号/当前行/gutter；`unframed` 时内边距为 0（滚动条无法贴页边，roadmap 顺延项）；
  Tab 只切焦点不做缩进；无多逻辑行缩进/当前行高亮；撤销栈为控件内部私有，外部无法让 `replace_text`
  之外的编辑进入同一历史。
- cpui 可用公开 API：`ui.canvas(...)`（`focusable`/`keys`/`ime`/`paint` 闭包 + `Painter`）、
  `ui.custom_area`、`Painter::{text, measure, rect, rounded, ime, ime_caret}`、`ui.input()`、
  `ui.ime_on`/`ui.set_ime_caret`、`ui.scroll()`（滚动容器，自带滚动条/滚轮/惯性）、
  `ui.scroll_metrics`/`set_scroll_offset`、`ui.clipboard_text`/`copy_text`、`ui.context_menu`。
  这些足以在应用层自研编辑器；W0 验证缺口见 §10。
- 可复用资产：`preview/highlight`（Markdown + 围栏嵌套语言 + 10+ 语言词法，按行输出
  `Token { start, end, kind }`，`LineState` 跨行流式）；`preview/document_theme::colors(is_dark).syntax.of(kind)`
  的 21 项 token 配色（亮暗两套，已有测试）；`SyntaxColors::of` 在 `document_theme.rs`。

## 2. 目标与非目标

- 目标：替换源码页控件为自研编辑器，补齐行号、Markdown 语法着色、当前行高亮、页边滚动条、
  4 空格 Tab/Shift+Tab 缩进、自研撤销/重做；既有编辑/查找/翻译/保存/同步行为不回归。
- 非目标：WYSIWYG 富编辑器、多光标、折叠、LSP、补全、minimap、拼写检查；修改 cpui；改其它输入框；
  列表续行/自动配对/查找增强/软折行开关（backlog 顺延）；新依赖。

## 3. 总体架构（D1/D2/D6）

```
crates/aimio-app/src/editor/
├── mod.rs             组入口：模型/排版/着色/视图/命令/查找
├── model.rs           纯逻辑：行索引、光标选区、编辑操作、撤销栈、缩进命令（无 UI、零 cpui 依赖）
├── layout.rs          纯逻辑：软折行视觉行表、字节↔几何、可见范围（只依赖字体量测回调）
├── highlight.rs       编辑器着色：复用 preview::highlight，按行检查点增量缓存 + 降级
├── view.rs            自绘视图 + 输入处理 + 滚动接线（render_editor_pane 的新实现；超 600 行拆 view/）
├── editor_commands.rs 既有：选区命令 + 选区翻译（改接自有编辑器接口）
└── find_replace.rs    既有：查找条 + 匹配表（替换走编辑器 API；高亮改由 view 画）
```

- **文本真源不动（D1）**：`App.editor: String` 仍是唯一文本；`EditorState` 只存光标/选区、撤销栈、
  布局与着色缓存、上一帧视图信息；所有编辑经 `&mut String` 操作。保存、dirty、预览解析
  （`app.source` 同步）、翻译、查找仍直接读 `app.editor`，不需要改这些链路。
- **状态平铺**：`App` 新增 `pub(crate) source_editor: crate::editor::model::EditorState`；
  `editor_response` 改为保存编辑器外层滚动容器的 `Response`（滚动同步与查找条定位用）。
  不新增 Entity/回调。
- **视图（D2）**：`ui.scroll().w_fill().h_fill()` 作为滚动容器（滚动条贴 pane 边），内部放一块
  高度 = 内容总高的 `ui.canvas(Sizing::FILL, content_height).ime().keys(...)`；canvas `paint` 闭包只绘制
  当前可见视觉行（行号、文本 token、当前行底、查找匹配、选区、光标、IME composition）。鼠标/键盘状态
  在 canvas 声明前后由同一帧的 `ui.input()`/`ui.key_pressed_on`/`ui.ime_on` 处理；滚动偏移取上一帧
  `ui.scroll_offset(&editor_response)`（W0 验证一帧延迟是否需 `request_repaint`）。若 W0 证明此组合有
  不可绕问题（canvas 大高度布局、paint 时机、裁剪），按 §10 预案处理并回写本节。
- **焦点与输入**：`canvas.ime()` 提供焦点、编辑键（`KeySet::EDITING`）与文本/IME 输入；
  `ui.ime_on(&canvas_resp)` 读 `ime.text()`（已提交文本）与 `ime.preedit()`；`paint` 中用
  `p.ime()`/`p.ime_caret()` 画组合串与候选窗锚点。焦点响应存 `App`（供选区命令/右键菜单判断
  `focused()` 与读选区）。

## 4. 数据与接口（模型/排版/着色/撤销）

### 4.1 `editor/model.rs`（纯逻辑，单测）

```rust
pub(crate) struct Cursor { pub anchor: usize, pub caret: usize } // 字节偏移，UTF-8 字符边界
impl Cursor {
    pub fn selection(&self) -> Range<usize>;      // min..max
    pub fn has_selection(&self) -> bool;
    pub fn clamp(&mut self, text: &str);
}

/// 逻辑行偏移表：starts[i] = 第 i 行起始字节；末尾 push(text.len()) 便于取行尾。
pub(crate) struct LineIndex { starts: Vec<usize> }
impl LineIndex {
    pub fn new(text: &str) -> Self;               // 全量 O(n)（W4 实测，超标再改增量）
    pub fn line_of(&self, pos: usize) -> usize;   // 二分
    pub fn line_range(&self, line: usize) -> Range<usize>; // 不含换行符
    pub fn count(&self) -> usize;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Join { Typing, Deleting, Never } // 连续输入/连续删除可合并；粘贴/命令独立步

pub(crate) struct TextEdit { pub range: Range<usize>, pub before: String, pub after: String }
pub(crate) struct EditGroup { pub edits: Vec<TextEdit>, pub cursor_before: Cursor, pub cursor_after: Cursor, pub kind: Join }

pub(crate) struct History { undo: VecDeque<EditGroup>, redo: Vec<EditGroup>, /* limit: 100 */ }

pub(crate) struct EditorState {
    pub cursor: Cursor,
    pub history: History,
    pub rev: u64,                 // 文本版本：每次经本模块改文本 +1；缓存失效键
    pub lines: LineIndex,         // 与 rev 对齐的缓存（延迟重建）
    pub layout: Option<Layout>,   // §4.2
    pub highlights: HighlightState, // §4.3
    pub readonly: bool,           // 由 view 每帧按 app.running 写入
    pub pointer: PointerState,    // 拖拽选区：anchor + 是否 dragging
    pub scroll_seen: f32,         // 上一帧滚动偏移（视图用）
}

impl EditorState {
    pub fn reset(&mut self, text: &str);                 // 切/清文档：光标归零、清历史、清缓存
    pub fn invalidate(&mut self, text: &str);            // 外部直改 app.editor 后（任务勾选/翻译插入）重建
    pub fn replace(&mut self, text: &mut String, range: Range<usize>, with: &str, join: Join) -> bool;
    pub fn insert_typed(&mut self, text: &mut String, typed: &str) -> bool; // 合并连续打字/粘贴
    pub fn undo(&mut self, text: &mut String) -> bool;   // 返回是否改动，rev += 1
    pub fn redo(&mut self, text: &mut String) -> bool;
    pub fn indent(&mut self, text: &mut String) -> bool;   // Tab：见 §4.4
    pub fn outdent(&mut self, text: &mut String) -> bool;  // Shift+Tab
    pub fn select(&mut self, range: Range<usize>);
}
```

- 字节偏移始终落在 UTF-8 字符边界：`replace`/`insert` 前 `Cursor::span(...).clamp(text)`，非法范围夹到边界；
  游标移动（左右/上下/Home/End/词移动）在 `view` 里用 `layout` 的几何换算，纯函数走 `model` 辅助。
- 撤销合并：`Join::Typing` 若上一步也是 Typing 且插入点相接（或删除相邻）则把 after/before 合并进上一步；
  `Deleting` 同理；`Never` 新开一步。`replace_all` 用 `EditGroup` 多个 `TextEdit` 记成一步（撤销整体逆放）。
  撤销/重做恢复 `cursor`（before/after），redo 栈在新编辑时清空；上限 100 步（FIFO 丢最旧）。切换/清空
  文档 `reset()` 清空历史。所有经模型成功的变更 `rev += 1` 并清 `layout`/`highlights` 失效标记。

### 4.2 `editor/layout.rs`（纯逻辑，量测注入）

```rust
pub(crate) struct VisualLine { pub start: usize, pub end: usize, pub logical: usize, pub first: bool }
pub(crate) struct Layout {
    pub width: f32,         // 文本列宽（折行宽度，px）
    pub line_h: f32,        // 视觉行高（= mono 字体 metrics 行高，同 cpui textarea advance）
    pub face: Font,         // mono 字号（主题 mono 尺寸）
    pub rev: u64,           // 对应文本版本
    pub lines: Vec<VisualLine>,
    pub logical_count: usize,
}
pub(crate) fn build(text: &str, lines: &LineIndex, width: f32, face: Font, line_h: f32,
                    measure: &dyn Fn(&str) -> f32) -> Layout;
impl Layout {
    pub fn height(&self) -> f32;                       // lines.len() * line_h
    pub fn visible(&self, scroll: f32, viewport_h: f32) -> Range<usize>; // 首/末可见视觉行
    pub fn line_at_pos(&self, text: &str, x: f32, y: f32) -> usize;     // 像素 → 字节（命中/光标）
    pub fn caret_rect_at(&self, text: &str, pos: usize, measure: &dyn Fn(&str) -> f32) -> (Rect, usize);
    // (光标矩形相对内容左上；及所在视觉行索引，用于 scroll into view)
}
```

- 折行：按逻辑行扫描；字符显示宽度用 `measure`（W1 先逐段量测；ASCII 可走缓存宽度表）。贪心折行，
  超出 `width` 时在最近可行断点断开（优先空白/标点，无断点则强制断在字符边界）；空行保留一个视觉行；
  末尾 `\n` 后有一个空逻辑行（行号照常显示）。`\t` 按 4 空格宽度渲染（字节偏移映射：tab 字符本身一个
  字节，宽度按 4 格；光标落 tab 后一字格对齐）。宽度变化/文本 `rev` 变化才重建。
- 仅渲染可见视觉行：`visible()` 由上一帧 `scroll_seen` 与 `viewport_h` 计算。

### 4.3 `editor/highlight.rs`

- 输入：`&str`（整篇 Markdown）+ `Language`（复用 `preview/highlight` 的 Markdown 语言条目：
  `resolve_fence("markdown")` 或暴露常量；与预览使用同一词法入口）。输出每逻辑行 `Rc<Vec<Token>>`
  或空（无色）。
- 增量：为每个逻辑行存 `LineState`（行首状态）与 token 列表；编辑后从受影响逻辑行的上一个已知状态
  （行首状态表，长度 O(行数)）重算：从被改行开始向后流式 `lexer::highlight_line`，若某行结束后状态
  与已存状态一致则停止重算（后续行 token 不变）。为此在 `preview/highlight` 增加
  `pub(crate)` 的逐行 API（返回 `(LineState, Vec<Token>)` 与行状态类型拷贝能力），不复制词法实现。
- 配色：`view` 中对每个 token 用 `document_theme::colors(ui.theme().is_dark()).syntax.of(token.kind)`
  取前景色；未覆盖部分用编辑器正文色（`DocumentColors.text`）。Markdown 结构 token（Heading/Strong/
  Emphasis/Link/Keyword 围栏/行内代码 String/Comment 等）直接沿用现有映射，不新增主题配置。
- 降级阈值 `HIGHLIGHT_LIMIT`（W4 基准定，初值 512 KiB 字节）：`editor.len() > HIGHLIGHT_LIMIT` 时
  不清算 token（全部正文色），行号/编辑/滚动仍正常；降到阈值以下自动恢复。
- 缓存失效：`rev` 变化；行数/文本变化经 §4.1 的变更范围传给 `highlights.note_change(range, text)`。

### 4.4 缩进命令（Tab/Shift+Tab，4 空格）

- 空选区或选区在同一逻辑行：Tab 在光标处插入 4 个空格（`Join::Never` 或合并为独立命令步）；
  Shift+Tab 删除光标前至多 4 个连续空格（遇非空格停），无空格不动。
- 选区跨多逻辑行（或选区覆盖整行）：对选区触及的每个逻辑行（`first..=last`）行首插入 4 空格 /
  删除行首至多 4 个空格（或一个 `\t`）；替换后保持覆盖这些行的选区（字节范围按每行增删量调整）。
- 只读（`readonly`）时不动作；纯函数 `indent_plan(text, selection) -> (Vec<TextEdit>, Range<usize>)`
  与 `outdent_plan` 单元测试（空行是否缩进：跳过空行，保持干净）。

## 5. 视图与交互（`editor/view.rs`）

### 5.1 渲染结构

```
ui.scroll().w_fill().h_fill().children(|ui| {           // 滚动条贴 pane 边、滚轮/惯性/拖拽复用 cpui
    let editor = ui.canvas(Sizing::FILL, layout.height()) // 高度 = 内容总高
        .ime()                                              // 焦点 + IME + EDITING 键集
        .aria_role(Role::MultilineTextInput).aria_label(...)
        .paint(|p| paint_editor(...));
    // 声明前: 输入处理(文本/IME/按键/滚轮无关); 声明后: 鼠标命中/拖拽/右键菜单/IME 光标位置
});
```

- 外层次序沿用源码页：查找条在编辑器上方（`find_replace::render_bar`），编辑器占满剩余。
- 内容内边距由编辑器自绘：左 24、上 5、下 12、右 24（与阅读页/当前源码页一致）；滚动条在滚动容器
  右缘贴 pane 边，不占内容边距。行号 gutter：右对齐，占「总行数位数 × 等宽数字宽 + 右间距 12」，
  文本起点 = 24 + gutter + 12；折行宽度 = 容器宽 - 24 - gutter - 12 - 24。
- 绘制顺序（`paint_editor`）：当前行底 → 查找匹配底（全部匹配淡色、当前匹配实色）→ 选区底 →
  文本前景色分段绘制 token → 行号 → 光标（闪烁 2px 宽竖线，用 `ui.elapsed()` 500ms 周期，
  需要时 `request_repaint_after`）→ IME composition（preedit 用前景色 + 下划线/光标，
  `p.ime_caret(caret_rect)` 定位候选窗）。只画 `layout.visible(scroll_seen, viewport_h)` 范围内的视觉行。

### 5.2 输入处理（每帧，按顺序）

1. **只读判定**：`readonly = app.running`（每帧写入 `source_editor.readonly`）；只读允许聚焦、移动光标
   （可选）、选择、复制、滚动、右键菜单（翻译/复制），禁止一切文本修改（输入/IME/粘贴/剪切/删除/
   撤销/重做/Tab 缩进/替换命令）。
2. **文本与 IME**：`ui.ime_on(&resp)` → `ime.text()` 已提交文本走 `insert_typed`；`ime.preedit()` 仅
   视图绘制（不写模型）。非聚焦不处理。
3. **键盘**：焦点且 `ui.key_pressed_on(&resp, key)` / `ui.input().keys`/`shortcuts`（W0 确认读取方式与
   事件争夺，见 §10）：
   - 编辑：`Key::Backspace`/`Delete`（有选区删选区，否则前后一字位）、`Enter` 插入 `\n`、
     `Key::Undo`/`Key::Redo`（`ctx` 的撤销键映射到 `Key::Undo`/`Key::Redo`，W0 核对键位与
     Ctrl+Y/Ctrl+Shift+Z）、`Tab` 缩进、`Shift+Tab` 反缩进（**不得让焦点导航吃掉 Tab**，W0 验证
     `canvas.keys()` 是否已优先于焦点导航；不可则 §10 预案）。
   - 移动/选择：Left/Right/WordLeft/WordRight（Shift 扩选）、Up/Down（按视觉行/保留列偏好，Shift 扩选）、
     Home/End（逻辑行首/尾，Shift 扩选）、PageUp/PageDown（按视口翻页）、`Ctrl+A` 全选。
   - 剪贴板：Copy/Cut/Paste（`ui.clipboard_text()` / `ui.copy_text`），换行规范化与 cpui 一致
     （粘贴按原样插入，撤销独立步）。
   - Esc：焦点由 cpui 管理（沿用 press 聚焦、Esc 失焦口径，W0 核对）。
4. **鼠标**（`ui.input().pointer` 在本控件矩形内时）：左键按下 → 聚焦 + 光标落到命中字节、开始拖拽
   选区；按住移动 → 选区跟手（必要时自动滚动，W0 定是否做）；松开结束；双击选词（按 Unicode 词边界/
   Markdown 标记外扩，简单实现：连续字母数字/下划线/CJK 词组）、三击选逻辑行；右键 → 打开现有
   `ui.context_menu` 四项（加粗/行内代码/链接/翻译选区），菜单动作走 §7 接口。悬停设置
   `CursorIcon::Text`。
5. **焦点/选区查询**：`EditorState.cursor` 即当前选区；`focused` 响应存 `App.editor_focus`（或
   `editor_response` 之外的单字段），供选区命令等判断。

### 5.3 滚动与分栏同步

- 外层 `ui.scroll()` 负责滚轮/惯性/滚动条；`app.editor_response` 存其 `Response`，
  `scroll_sync::tick` 不用改（仍 `scroll_metrics`/`set_scroll_offset`）。
- 光标移动/输入后 `scroll into view`：计算光标所在视觉行的 rect，若在视口外则
  `ui.set_scroll_offset(&scroll_resp, offset)`（或下一帧调整）；视口高度用 `scratch` 记录/或 `ui.scroll_metrics`。
- 切换文档：`set_scroll_offset` 归零（沿用既有「换文档归零」规则，`document.rs` 接线点补一行）。

## 6. 语法着色与视觉规格（W3 定稿细节）

| 元素 | 规格 | 来源 |
|---|---|---|
| 字体/字号 | 等宽字体，主题 mono 字号（同现源码页） | cpui theme `Font::mono(size)` |
| 行高 | `metrics.ascent + metrics.descent` 向上取整（同 cpui textarea `advance`） | cpui `wrap::line_advance` 口径 |
| 正文色 | `DocumentColors.text`（亮 `#1f2329` / 暗对应） | `document_theme::colors` |
| token 色 | `colors.syntax.of(kind)` 21 项映射（Heading/Strong/Emphasis/Link/String/Comment/Keyword…） | `document_theme.rs` |
| 行号 | 1 起，右对齐；宽 = 位数 × 等宽数字宽；色 `DocumentColors.code_line_number`（或 muted）；当前行号用正文色/强调色 | 对齐预览代码块行号口径 |
| 当前行底 | 光标所在逻辑行全部视觉行淡底（选择器/透明度：亮/暗各一常量，W3 对照 visual-baseline 定） | cpui `theme.selection`/前景低透明度 |
| 选区底 | `ui.theme().selection`（亮暗随主题）；失焦仍显示选区（淡色可由 W3 定） | cpui theme |
| 查找匹配 | 全部匹配淡黄底；当前匹配 `HIGHLIGHT_CURRENT = 0xfab818` 实色（沿用现常量，亮暗可读性 W3 shot 核） | `find_replace.rs` 既有常量 |
| 光标 | 2px 宽竖线（`CARET = 2.0` 同 cpui），500ms 闪烁，聚焦才显示；失焦不显示 | cpui textarea 口径 |
| 边距 | 左 24、上 5、下 12、右 24；滚动的滚动条贴 pane 右缘 | 现 `render_editor_pane` + `layout-standards` |
| gutter | 右对齐行号列 + 右间距 12；左内边距 24 起算 | 设计定稿（W3 数值断言锁定） |

- 视觉/尺寸用布局测试锁定（行号列宽、文本起点、折行宽度、行高、可见行范围、光标矩形），不靠截图目测
  （截图用于亮暗自查与验收）。颜色走 `document_theme`/cpui theme 常量，禁裸值散落（W3 新增常量集中在
  `document_theme.rs` 或 `editor/view` 顶部并注明亮暗依据）。

## 7. 与现有功能接线（D5）

| 现有能力 | 现状 | 改造后 |
|---|---|---|
| 选区命令（加粗/代码/链接） | `editor_commands.rs` 读 `ui.text_selection(&editor_response)` + `ui.replace_text/select_text` | 读 `source_editor.cursor.selection()`（要求聚焦）；`replace(range, text, Join::Never)` + `select(restored)`；纯函数 `wrap_plan`/`link_plan` 不动 |
| 选区翻译 | `translate_selection` 读 `ui.text_selection`；`poll_selection` 直接 `insert_str` | 选区和快照读取同前（快照守卫保留）；落地走 `source_editor.replace(..., Join::Never)` 或 `invalidate` + 光标移尾；仍可一次撤销 |
| 查找/替换条 | `find_replace.rs`：匹配表按 `query/snapshot` 重算；替换用 `ui.replace_text`；高亮用 `textarea.highlight` | 匹配表逻辑不动；`replace_current` 调编辑器 `replace`；`replace_all` 用 `EditGroup` 多 edit 一步撤销；匹配高亮由 `paint_editor` 按 `app.find` 画（全部 + 当前） |
| 右键菜单 | `panes.rs` 里 `ui.context_menu(&response)` | 同一菜单挂在 canvas response 上（或外层响应），菜单动作不变 |
| 保存/dirty | `panes.rs` 每帧 `if response.changed() { dirty = editor != saved_text }` | 模型每次成功修改后置 `dirty = app.editor != app.saved_text`（统一入口，不依赖控件 changed）；保存/另存为/外部修改检查不动 |
| 预览解析同步 | `workspace/document.rs` 监听 `editor != source` 等（`source_dirty_at` 防抖） | 不动（仍比较 `app.editor` 与 `app.source`）；`render_editor_pane` 不再用 textarea changed |
| 只读冻结 | `textarea.read_only()` 当 `app.running` | 视图按 `app.running` 置 `readonly`，§5.2 全部修改入口短路；右键菜单/快捷键的写命令也检查 |
| 分栏滚动同步 | `scroll_metrics(&editor_response)` | 外层滚动容器 response 存 `editor_response`，`scroll_sync.rs` 不动；`tests` 覆盖 |
| 切换/清空文档 | `document.rs` 设 `editor`、`clear_document` 清空 | 同一处调用 `source_editor.reset(&editor)`；`set_scroll_offset(0)` 沿用 |
| 任务勾选（`links.rs`） | `self.editor = text.clone()` | 之后调用 `source_editor.invalidate(&self.editor)`（保留光标尽量不动；不进入撤销栈，或按 W2 定是否入栈） |
| 预览「恢复原文」（`links.rs:210`） | `app.editor = app.source.clone()` | 之后 `invalidate` |
| 查找高亮当前匹配 | `find_replace::highlight_current` + `HIGHLIGHT_CURRENT` | 删除 `highlight_current` 对 cpui Response 的修饰；`HIGHLIGHT_CURRENT` 移入视图绘制使用 |
| i18n | 现有文案键不变；新增无障碍 label 文案补 zh-CN/en-US `.ftl`（`editor-*` 区域） | 改文案只改 `.ftl` 并跑 `cargo test -p aimio-i18n` |
| `panes.rs` | `render_editor_pane` 内联 textarea | 改为 `crate::editor::view::render_editor_pane(app, ui)`；`panes.rs` 保持行数下降 |

## 8. 性能与边界

- 目标：200KB 文档（约 10 万视觉行）输入/滚动 p95 帧耗在既有预算内（`xtask perf` 场景补
  `source_editor_200k`），1MB 文档打开/滚动不卡死（记录耗时，允许进入无着色降级）。
- 手段：只重排受影响逻辑行（`Layout` 按行重建；文本 `rev` 变时记录改动范围，仅重建变化逻辑行的视觉行，
  行高固定便于前置偏移累加）；只绘制可见视觉行；高亮行状态检查点增量；ASCII 宽度表缓存（CJK 走测量）；
  大文件高亮降级阈值 `HIGHLIGHT_LIMIT`；大文件不克隆文本（除保存快照外）。
- 200KB 以内若单帧超预算：优先增量排版/宽度表；仍超标则 W4 记录并向所有者报告取舍（不静默降低功能）。

## 9. 里程碑与测试计划

| 批次 | 内容 | 测试/自验 |
|---|---|---|
| W0 原型 | 独立原型（测试或示例，不接 App）验证：滚动容器内大高度 canvas、paint 时机与偏移、裁剪、IME preedit/候选窗、Tab 键与焦点顺序、鼠标命中换算、200KB 布局耗时 | 原型代码 + 实测记录回填 §10；不可绕缺口报所有者 |
| W1 模型/排版/着色 | `model.rs` / `layout.rs` / `highlight.rs`（含 `preview/highlight` 逐行 API） | 单测：行索引/UTF-8/宽字符/空行/超长行/折行往返/可见范围/撤销合并/重做清空/缩进反缩进；高亮增量与全量一致、代码块嵌套、降级阈值 |
| W2 视图与接线 | `view.rs` + 替换 `render_editor_pane` + 查找/命令/翻译/滚动/只读/切换接线 | `tests/source_editor.rs` Harness 行为：输入→dirty→保存、撤销/重做（含全部替换一步撤销）、Tab/Shift+Tab、选区命令、查找替换、选区翻译插入、只读冻结、切文档清历史、分栏同步；原有测试全绿 |
| W3 视觉精修 | 行号/当前行/着色/匹配/选区/光标/滚动条贴边/亮暗 | 布局数值断言（gutter/文本起点/行高/折行宽/光标 rect）；离屏 shot 新页 `editor` 亮/暗 + 选区/匹配态；`--example shot` 自查 |
| W4 性能与验收 | 性能基准 200KB/1MB + 降级、自检矩阵、阶段报告 | `cargo xtask selfcheck [--perf] [--shots]`；A1~A9 逐条；所有者实机验收 |

- 验收场景编号对应合同 §5 A1~A9；报告落 `docs/design/specs/phase-9/report.md`。
- 新文件归 `editor/` 组；若 `view.rs` 超 600 行拆 `view/{mod,input,paint}.rs`；`02-app-modules.md` 同步
  editor 组说明（300 行上限，加行须压行）。

## 10. W0 原型验证清单与预案

| 验证点 | 通过判据 | 若不通过（预案，先报所有者） |
|---|---|---|
| `ui.scroll()` 内 canvas 高度 > 10^6 px 的布局/滚动 | 正常滚动到文末，无 panic/精度崩溃 | 改自研内部滚动 + 自绘滚动条（工作量增加，手感对齐 cpui）；或虚拟化滚动内容高度 |
| canvas `paint` 拿到的滚动偏移（上一帧 `scroll_offset`）与重绘时机 | 滚轮/拖拽滚动条当帧或下一帧正确重绘，无一帧空白 | `request_repaint` 兜底；仍不行则换自绘滚动 |
| canvas 绘制裁剪（只画可见区，不溢出） | 滚动区外不出现文字残影 | 用 `p.opaque`/区域矩形手动裁剪 |
| `canvas.ime()` + `ui.ime_on` + `p.ime_caret` 中文输入 | 输入法组合、候选窗跟光标、提交文本进入模型 | 最小 cpui 公开 API 补丁（须所有者批准，单独记录） |
| `Tab`/`Shift+Tab` 在 `canvas.keys(...)` 下优先于焦点导航 | 编辑器聚焦时 Tab 进入缩进不切焦点；失焦后 Tab 正常导航 | 最小 cpui 公开 API 补丁或与所有者重议（如改用其他键） |
| 键位读取（Undo/Redo/Word/Copy/Paste/SelectAll）与 `ui.input()` 共享 | 全部编辑键可用，不触发全局快捷键误动作 | 对照 cpui `input` 映射补齐；必要时最小补丁 |
| 鼠标坐标 → 字节（滚动偏移 + canvas 原点 + 内边距） | 点击落点与绘制文本一致（缩放因子 1 与 1.5 各验） | 调整换算；补布局测试 |

- W0 结论（2026-12-18，`tests/editor_proto.rs` 6 条原型测试全过）：7 项验证点全部通过；三处按实际
  API 调整并已落进实现：
  1. `Tab`/`Shift+Tab` 必须在 canvas 声明后 `ui.take_key(Key::Tab)` 才能阻止 cpui 焦点导航（不 take 会
     移走焦点）；`Escape` 用 `ui.clear_focus()`。
  2. `ui.scroll().children_with_response` 的 response `rect()` 为 0（滚动节点不注册 rect）：视口高改取
     `ui.scroll_metrics(&resp).viewport`，pane 宽取 `ui.available_width()`；canvas 高度取
     `max(内容高, 视口高)`，点/右击下方空白也落在编辑器上。
  3. canvas 需 `.aria_value(当前文本)`：无障碍测试/读屏取编辑器值走它；`focus` 由 `ui.focus(&canvas)`。
- IME（`ui.ime_on` / `p.ime` / `p.ime_caret`）与候选窗区域正常；键位映射（Undo/Redo/Word/Copy/Cut/
  SelectAll/Paste）正常；2,000,000px 高 canvas 可滚动、`scroll_offset` 同帧可读、裁剪正确；鼠标命中
  换算缩放 1 与 1.5 一致。

## 11. 实施记录（2026-12-18）

- 落位：`editor/model.rs`（+ `model_tests.rs`）、`layout.rs`、`highlight.rs`、`view/{mod,paint,input}.rs`；
  `preview/highlight` 新增逐行 API `highlight_line` 并导出 `LineState`（原批量函数改走同一实现）。
- 高亮增量：按逻辑行内容哈希对齐头/尾，只重算中间行；尾部首行状态与重算结束状态一致才复用尾部；
  阈值 `HIGHLIGHT_LIMIT = 512 KiB`。
- 撤销：连续打字/退格合并、粘贴与命令独立步、全部替换与多行缩进一组一步、上限 100 步；`reset`/
  `invalidate`（任务勾选、恢复原文）清历史。
- 视觉：当前行底 `colors.text.alpha(0.045)`；匹配淡底 `HIGHLIGHT_CURRENT.alpha(0.22)`（当前实色）；
  选区 `theme.selection`；行号 `code_line_number`（当前行用正文色）；亮/暗 shot 自查
  `tmp/shots/p9-editor-{light,dark}.png`；新增离屏页 `editor`（纯源码布局）进冒烟页与 selfcheck 截图。
- 测试：模型 13、排版 7、着色 6、视图几何 1；行为测试 `tests/source_editor.rs` 5 条（输入/保存/撤销/
  重做、Tab 多行缩进、选区命令、全部替换一步撤销、鼠标定位）；原型 `tests/editor_proto.rs` 6 条；
  `cargo test --workspace --locked` 全通过。
- 性能实测（release，Harness 逐帧，打字/滚动各 15 帧）：205KB → 输入 p50 2.46 / p95 3.08ms、滚动
  p95 0.54ms；259KB → 4.02 / 0.75ms；1.27MB（>512KiB 着色降级）→ 输入 p50 8.59 / p95 9.54ms、滚动
  p95 0.60ms；均低于 16.7ms 预算。`xtask` perf（document 页空闲稳态）：205KB p95 1.4ms；1.27MB
  p95 0.4ms。已知：输入帧耗内 layout 仍全量重排（未做按行增排），当前达标；超过 1MB 且输入频繁时
  可再增量优化（记 backlog 触发条件）。

## 12. 取舍与已知限制

- **D1 文本真源留 `App.editor: String`**：不引入 ropey/不复制模型文本；外部改 `app.editor` 的 4 处
  （`document.rs` 载入/清空、`links.rs` 任务勾选/恢复、`editor_commands.rs` 翻译落地）改为经模型或
  `invalidate`；避免牵动保存/预览/翻译/查找。
- **D2 复用 cpui 滚动容器而非自研滚动**：滚动条贴边、滚轮惯性、分栏同步都免费；代价是 canvas 内
  需读上一帧偏移（W0 验证）。
- **D3 复用 `preview::highlight` 而非写编辑器专用 Markdown 解析**：已有词法器覆盖 Markdown + 围栏
  嵌套语言且已测试；只加逐行增量 API；着色粒度取决于 token 种类（不做逐字符精细排版/隐藏标记）。
- **D4 撤销自研**：cpui 私有历史无法承载查找/翻译插入；统一 `EditGroup` 让所有编辑可撤销；`reset()`
  清历史与原版一致口径。
- **D5 不做列表续行/自动配对/查找增强/软折行开关**：所有者 grilling 未选，进 backlog。
- 已知限制：无多光标/折叠/LSP；完整屏幕阅读器编辑语义不作硬验收（canvas 仅声明 role/label）；
  > `HIGHLIGHT_LIMIT` 文档无语法着色；`\t` 按 4 空格宽显示；WYSIWYG 不在范围。
