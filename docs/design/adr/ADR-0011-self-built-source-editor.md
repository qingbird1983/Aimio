# ADR-0011: 源码页编辑器改为 aimio-app 内自研控件（基于 cpui canvas/painter/IME 公开 API）

- 状态：生效
- 日期：2026-12-18
- 关联：[Phase-9 合同](../plans/phase-9-source-editor.md) ·
  [设计稿](../specs/phase-9/00-source-editor.md) · [research/02-cpui-capability](../research/02-cpui-capability.md) ·
  [ADR-0001](ADR-0001-cpui-replatform.md)（富编辑器列为已知降级） · [architecture/02](../../architecture/02-app-modules.md)

## 背景

cpui `textarea` 作为文档源码页控件存在硬限制：整篇单一前景色（`highlight` 仅在字后画背景高亮）、
无行号/当前行/gutter、`unframed` 无内部边距（滚动条贴不到页边）、Tab 仅切焦点不做缩进，且撤销栈
为控件私有、外部编辑无法进入同一历史。原版 Aimio 基线（GPUI 编辑器，`language(Markdown)` +
`line_number(true)` + `searchable(true)`）含行号与 Markdown 语法着色；本仓当前为已知降级。
`aimio-app` 已用 cpui `canvas` 自绘侧栏树行（ADR-0010），证明应用层自绘可行；2026-12-18 所有者两轮
grilling 选定「轻量自研源码编辑器 + aimio-app 内自研控件」。

## 决定

1. **在 `aimio-app/src/editor/` 自研轻量 Markdown 源码编辑器**，替换文档源码页的 cpui `textarea`：
   纯逻辑文本模型（行索引/选区/撤销/4 空格缩进，纯函数单测）+ 软折行排版 + 复用 `preview/highlight`
   的 Markdown 着色（围栏内嵌套语言）+ 基于 cpui 公开 `ui.canvas` / `Painter` / IME / 键盘输入 API
   的自绘视图；滚动优先用公开 `ui.scroll()` 容器（W0 原型验证，不能绕时再议）。
2. **不改 cpui 源码为前提**（cpui 仍只出现在 `aimio-app`，path 依赖）；W0 若发现不可绕的公开 API
   缺口，先停下报所有者，再定最小上游补丁或替代方案，不静默降级。
3. **文本真源仍是 `App.editor: String`**，编辑器状态只存光标/选区/撤销/缓存；不引入 ropey 等新依赖；
   常规文档 ≤200KB 流畅、1MB+ 降级（关闭着色）可打开；默认软折行、行号只标逻辑行。
4. **保持既有行为**：查找/替换（全部匹配高亮改由编辑器绘制，全部替换一步撤销）、选区命令、选区
   翻译、右键菜单、翻译中只读冻结、dirty/保存/外部修改检查、分栏滚动同步、切换文档清历史。
5. 其它输入框（设置页、查找输入框等）继续用 cpui `text_input`；本轮不做列表续行/自动配对/查找增强/
   软折行开关（记 backlog 顺延），不做 WYSIWYG、多光标、折叠、LSP。

## 否决的备选

- **保留 cpui textarea 只做应用层增强**：无法前景着色、行号与内部边距，达不到原版基线。
- **扩展 cpui 上游 textarea（加前景着色/行号/内边距选项）**：cpui 是外部仓库（ADR-0007 长期迁
  crates.io），改上游会引入跨仓同步与版本成本，且本仓已有自绘经验。
- **移植 plinth-editor 逻辑层（Apache-2.0）**：是完整 IDE 逻辑层（ropey/多光标/折叠/大文件/搜索），
  需引入依赖与大量裁剪适配，超出 Markdown 轻量编辑器需要；只参考其思路，已复用的 `preview/highlight`
  保留 Apache-2.0 声明。
- **Winc**：GPL-3.0 只读，禁止复制任何代码。

## 后果

- `editor/` 组从 2 个文件扩展为模型/排版/着色/视图 + 命令/查找；`workspace/panes.rs` 的 textarea
  渲染被 `editor::view::render_editor_pane` 替换，`find_replace`/`editor_commands`/`document.rs`/
  `links.rs` 按设计稿 §7 接线。
- 维护面增加（输入法、选区、撤销、虚拟滚动、性能），由模型/排版/着色纯逻辑单测、Harness 行为测试、
  布局数值断言与离屏 shot 兜底；范围外增强走 backlog。
- `ADR-0001` 中「富编辑器（源码页行号 + 语法高亮）」降级项由本 ADR 与 Phase-9 收敛；WYSIWYG、
  毛玻璃等其余降级项不变。
- 新依赖：无；新配置字段：无（软折行无开关）。
