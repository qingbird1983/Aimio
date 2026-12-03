# standards/10 · UI 交付（LoomMD）

- 状态：定稿
- 日期：2026-12-04
- 适用范围：本项目全部用户界面——`loommd-app` 渲染层（基于 gpui-kit 的桌面窗口：编辑器、预览、译文对照、设置、对话框）
- 视觉真源：gpui-kit 主题系统（`Theme` / `init` 的语义 token）+ **UI 风格参考 quiet-md**（shadcn 系设计语言，
  与 gpui-kit 同源：安静的阅读排版密度、侧栏 + 主区骨架、克制的配色与圆角；学风格不搬代码——它构建在裸 GPUI 上，
  组件代码与 gpui-kit API 不同；`assets/icons/` Nucleo 图标为商业授权禁止提取）+ 本篇；
  冲突时以 token 值为准，并同步修订本篇

> 本篇由模板特性包 `features/ui/` 安装（安装说明见包内 INSTALL.md）。核心机制三件：
> **完成度分级**（排期里没有的活永远不会被做）、**交付循环**（检查绿 ≠ 完成）、**页面清单**（逐页追踪）。

## 1. 完成度分级（全文核心词汇）

| 等级 | 名称 | 判定 |
|---|---|---|
| L0 | 骨架 | 功能跑通，原生默认样式，布局未排版 |
| L1 | 可用 | 布局排版完成，视觉走统一 token，无裸值 |
| L2 | 精修 | 视觉细节完成：间距节奏、状态完备（空/载/错/禁用/hover/焦点）、响应与反馈统一 |
| L3 | 发布 | 过全部验收场景 + 本篇 §6 走查清单全过 + 所有者目测确认 |

**铁则：任何面向用户界面的交付物必须显式标注目标等级（Phase 合同/Q 任务单/进度报告）；
禁止默认停留在 L0 就进入发布排期。"功能完成"不等于"交付完成"。**
宣称 L3 的交付，页面清单（§7）对应行必须已到 L2 且走查全过。

## 2. 设计 token 纪律（真源原则）

- 颜色、字号、间距、圆角、阴影一律走 gpui-kit 主题系统的 token；**禁止裸 hex、裸 px 字号、临时灰阶**。
- token 分层：基础值（色板 / 字号 / 间距刻度）→ 语义值（背景 / 文字 / 边框 / 状态）→ 组件类。
  quiet-md 的视觉参数（间距节奏、圆角半径、配色）作为 token 取值的参考基准。
- **gpui-kit 语义 token 字段清单**（Q-002 已按源码 `theme/theme_color.rs` / `theme/mod.rs` 核实回填；
  使用入口 `cx.theme()`——`ActiveTheme` trait，`Theme` Deref 到 `ThemeColor`）：
  - 基底：`background` `foreground` `muted` `muted_foreground` `secondary` `secondary_foreground`
    `accent` `accent_foreground` `popover` `popover_foreground` `overlay`
  - 边框与焦点：`border` `input` `ring`（焦点环）`selection` `drag_border` `window_border`（仅 Linux 生效）
  - 侧栏：`sidebar` `sidebar_border` `sidebar_foreground` `sidebar_accent` `sidebar_accent_foreground`
    `sidebar_primary` `sidebar_primary_foreground`
  - 标题栏 / 状态栏：`title_bar` `title_bar_border` `status_bar` `status_bar_border`
  - 列表：`list` `list_head` `list_even` `list_hover` `list_active` `list_active_border` `list_highlight_foreground`
  - 表格：`table` `table_head` `table_head_foreground` `table_even` `table_hover` `table_active`
    `table_active_border` `table_row_border` `table_foot` `table_foot_foreground`
  - 状态色组：`primary` `primary_foreground` `primary_hover` `primary_active`；`danger` / `success` /
    `warning` / `info` 各有 `*_foreground` `*_hover` `*_active` 四件套
  - 基色：`red` `green` `blue` `yellow` `magenta` `cyan` 及各 `*_light`（共 12）
  - 非颜色 token：`font_family`（默认 `.SystemUIFont`）`font_size`（16px）`mono_font_family`
    （Windows 默认 Consolas）`mono_font_size`（13px）`radius` `radius_lg` `window_radius` `shadow`
    `focus_ring` `scrollbar_mode`
  - 深浅色机制：`Theme.mode`（ThemeMode）+ `light_theme` / `dark_theme`（`Rc<ThemeConfig>`）——切换由 token 驱动。
  - `Theme.tokens`（ThemeTokens）是 legacy 兼容层，**新代码不读它**，直接读上面的语义字段。
- 改主色（`primary`）时必须同步核对 `primary_hover` / `primary_active` / `primary_foreground`
  与 `button_*` 组——按钮组字段未显式设置时自动 fallback 到对应语义色（如 `button_danger` → `danger`），
  一旦显式设置即覆盖 fallback，改主色后要检查有无被钉死的按钮组字段。
- 深浅色：走 gpui-kit 的 light / dark 主题机制；**禁止为深色单独写一套颜色**——主题切换由 token 驱动。
- Markdown 正文排版的专属参数（正文宽度、行距、段落间距、标题字号比）定义在 `loommd-app` 的常量中，
  不散落进视图代码；行距通过 gpui-kit 的文本样式配置。

## 3. 组件一致性（通用铁则 + 项目细则回填）

- **按钮分级**：主 / 次 / 文字三级；每个视图最多一个主动作；同级按钮同尺寸同风格。
  gpui-kit API（Q-002 已按源码 `button/button.rs` 核实）：变体 trait `ButtonVariants`——
  `.primary()` `.secondary()` `.danger()` `.ghost()` `.link()` `.text()` `.custom(ButtonCustomVariant)`，
  另有 `Button` 固有的 `.outline()`；尺寸 trait `Sizable`——`.with_size(Size)` 与便捷
  `.xsmall()` `.small()` `.large()`。分级映射：主=`.primary()`；次=`.outline()` 或 `.secondary()`；
  文字=`.ghost()`（动作）/ `.link()`（导航链接）；破坏性=`.danger()`（仍需确认弹窗）。
- **表单**：同一表单 / 弹窗内控件同宽同高同圆角；标签位置统一——**标签在上**，控件高度统一走尺度 token。
- **弹窗与反馈**：破坏性动作必须有确认；成功 / 失败 / 信息提示走统一出口——**默认用 Toast**
  （gpui-kit Toast 组件），错误态另在触发处给行内提示（禁止把错误只写进 console）。
  必须确认的破坏性动作：清空译文缓存、丢弃未保存的修改、覆盖已存在的导出文件。
- **图标唯一出口**：统一用 gpui-kit 内置 Lucide 图标集（`assets` feature 的 `IconName`）；禁止内联 SVG /
  emoji 充当功能图标（品牌 / 装饰除外）；**禁止从 quiet-md 提取 Nucleo 图标**（商业授权）。
- **悬停与焦点**：hover 至少改变一层视觉；键盘焦点可见（focus ring 走语义 token）。

## 4. 状态完备（缺一不算 L2）

每个视图/控件四态齐备：**空态、加载态、错误态、禁用态**；列表考虑极多/极少量；
文案与主流程一致（空态要告诉用户"下一步做什么"）。

本项目必须覆盖的特有状态：

- **未翻译**：对照视图里未译段落显示原文并给出可点的「翻译此段」入口（不显示空白）。
- **翻译中**：段落级加载指示；全文翻译有全局进度且可中断。
- **翻译失败**：保留原文、显示失败原因、提供重试入口；部分成功不得表现为整体失败。
- **未配置 provider / API key**：翻译入口禁用并引导到设置页，而不是报错。

## 5. 交付循环（检查绿 ≠ 完成）

1. **改 + 静态检查**：typecheck / lint / 单测 / 构建照常全过；能在构建产物里核实的照常核实。
2. **拉起真实渲染即停手**：用带演示数据的实例拉起界面——`cargo run --release -- <文档.md>`，
   演示数据由 `cargo xtask samples` 生成（须覆盖：中英混排、表格、代码块、任务列表、删除线、脚注、
   以及一份 10 万字长文用于性能验证）。拉起后不反复截图自测、不代替所有者验收。
3. **所有者目测**：所有者自己看、逐条反馈；助手按反馈修改，回到第 1 步。
4. **记档**：改动照常进 CHANGELOG 里程碑；口径变化修订本篇或 token。

> 分工：只在真实渲染里看得出的（对齐、裁切、动效、遮挡、观感）以所有者目测为准；
> 代码正确性仍以测试与可静态验证项为准。自动化像素/截图门禁是**可选项**——确需高保真回归时，
> 先写 ADR 论证维护成本再启用；单人项目默认不启用。

## 6. 新页面/改动自检（提交前逐项对照）

1. 是否全部用 token / 语义类？有无裸色、裸字号？
2. 主/次/文字按钮是否各就各位？是否出现第二个主按钮？
3. 表单控件是否同宽同高？标签位置是否符合本篇 §3？
4. 成功/失败是否都有可见反馈（而非只 console）？破坏性动作是否有确认？
5. 空态、加载态、错误态、禁用态是否都有？
6. 键盘焦点是否可见？hover 是否有反馈？
7. **真机/真实渲染目测过吗（§5）？** ——没有目测不算交付。

## 7. 页面清单（逐页追踪完成度）

维护在 `docs/design/ui/pages.md`（模板随本包安装）：每行 = 页面 × 目标等级 × 当前等级 × 自检日期。
新页面开工时先登记目标等级；宣称 L3 前核对全表。
