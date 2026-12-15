# 14-阅读区布局/滚动与 cpui 官方机制对齐调研

- 状态：定稿（2026-12-15；所有者确认按本文推荐方案执行）
- 日期：2026-12-15
- 关联：cpui 官方文档（路径见 `local/paths.md`；本文引用 `layout.md` §2/§5/§6/§9/§10、
  `theming.md`、`i18n.md`、`testing.md`、`performance.md`、`design.md`、`guide.md`）·
  原版 Aimio（路径见 `local/paths.md`；本文参考 `outline_scroll.rs` / `outline_jump.rs` /
  `scroll_sync.rs` 的原理）· [roadmap](../roadmap/00-roadmap.md) ·
  [visual-baseline](../ui/visual-baseline.md) §4
- 方法：只读调研，未改任何代码。官方文档逐节精读；现有 `crates/aimio-app` 相关实现逐处对照；
  原版 Aimio 的目录跳转/滚动同步原理回读。

## 1. 官方口径摘要

### 1.1 布局与滚动（`layout.md`）

| 结论 | 出处 |
|---|---|
| `ui.scroll()` 的内容**不决定**滚动方向的尺寸；必须由调用方给 `h_fill()` / 固定高 / `max_h()`（横向则 `w_fill()` / 固定宽 / `max_w()`） | §6 |
| 滚动容器本身的矩形决定滚动条位置；padding 属于容器，内容在 padding 内滚动 | §3、§6 |
| 页面标准结构：外层 `fill`，侧栏固定宽，内容区 `ui.scroll().fill().p(24)`——**滚动容器占满内容区**，而不是先套一个居中的限宽容器再放滚动 | §9 |
| 代码滚动的官方 API：`scroll_offset` / `scroll_metrics`（含 `progress()`）/ `set_scroll_offset` / `scroll_into_view`；列表另有 `top_row` / `set_top_row` / `scroll_to_row` / `scroll_smooth` | §6 |
| 列表 made with `scroll_smooth()` 时 `scroll_to_row` 会滑过去；普通滚动区没有内置的“跳转动画”开关 | §6 |
| 滚轮平滑由 `theme.motion` 控制（`motion = 0` 时轮盘直接跳）；`scroll_into_view` 当帧生效 | §6、`theming.md` §2/§7 |
| 嵌套滚动区：内层先滚，到边后下一次滚轮才滚外层 | §6 |
| 文本输入在多行时“像滚动区一样”滚动，可用 `ui.scroll_offset` / `scroll_metrics` 读取 | §6 |

### 1.2 主题（`theming.md`）

| 结论 | 出处 |
|---|---|
| 应用应提供亮/暗两套主题，`Options::themes(light, dark)`；`Appearance::System` 跟随系统并随系统切换 | §1、§5 |
| 运行时用 `ui.set_themes` / `ui.set_appearance`；`ui.set_theme` 是“两套相同”的简写 | §5.3 |
| 常见调整走 `with_accent` / `with_base_color` / `with_font_size` / `with_radius` / `compact()`；直接改 `accent` 字段必须同步派生色 | §5.1、§5.2 |
| 局部主题用 `ui.with_theme`，不需要额外构建 pass | §5.4 |
| 主题文本随系统文本缩放（`Theme::with_text_scale`），`text_size`/`line_height` 按 scale 1 写 | §6.3 |
| 过渡时长由 `theme.motion` 统一控制，0 关闭 | §2、§7 |

### 1.3 国际化（`i18n.md`）

| 结论 | 出处 |
|---|---|
| 应用文案用 cpui 的 `i18n` feature + Fluent `.ftl`；`Translations::new().add(tag, include_str!(…)).install()` | §3 |
| 取文案用 `t!`（字面量 id、`name = value` 参数、复数/属性）；无参数时每帧零分配 | §3 |
| 切换语言用 `ui.set_language(tag)`，框架内建文案与应用文案一起切；`cpui::i18n::languages()` 给设置页列表 | §2、§3 |
| 框架自带文案（对话框、编辑菜单、日历）由 `Locale` 提供，内置 5 种语言；`Translations::install` 会按安装的语言自动选 | §2 |
| `Translations::check()` 在测试里校验完整性（缺 key / 多 key / 变量不一致） | §3 |

### 1.4 测试与性能（`testing.md` / `performance.md`）

- `cpui-test` 可按角色/名称查找、`scroll_at` 滚轮、`advance/settle` 推进动画、寄存器截图；
  动画测试需 `Setup::motion(true)`，静止时 transitions 默认关闭。
- 大界面只声明可见内容；`ui.list` / `ui.table` 只构建可见行，普通 `ui.scroll` 适合几十个子项。
- 每帧重建整篇文本很贵，现有 `BlockWindow` 窗口化方向与官方建议一致，应保留并扩展到译文视图。

## 2. 现状与偏差（证据）

### 2.1 滚动容器被限宽容器包住（核心根因）

`workspace/panes.rs::reading()` 的结构是：

```text
column(w_fill, h_fill, items_center)
└─ column(w = 正文列宽上限, h_fill)
   └─ reading_body()
      └─ ui.scroll()          ← 滚动容器只有正文列宽
         └─ column(page.top/page.bottom) + 内容
```

`ui.scroll()` 的矩形就是正文列宽，因此：

1. 滚动条贴在**正文列边缘**，不是页面/栏边（用户看到的“不贴页面边”）。
2. 指针在正文两侧空白区时，不在 scroll 容器内，滚轮不命中（用户看到的“空白区域滚不动”）。
3. 分栏右栏 `reading(app, ui, false)` 仍是同一结构（宽度 = 右栏可用宽 − 2×margin），
   滚动条同样内缩；译文视图的 `ui.list` 也套在同一列宽容器里。
4. 单栏/分栏的页边距 `margin_x` 与目录停靠宽度计算都耦合在这个内层容器上，重构时需同步。

这与官方 §9 的标准结构正相反：**应先全宽全高放滚动容器，再在滚动内容内部居中和限宽。**

### 2.2 源码页滚动条内缩

`workspace/panes.rs::render_editor_pane()` 在父 `column` 上设 `.px(24).pt(5).pb(12)`，
textarea 再 `.w_fill().h_fill().unframed()`：

- textarea 的滚动条沿 textarea 矩形绘制，距页面边 24px；左侧 padding 区滚轮不命中。
- cpui `TextInput` 的 `unframed` 会同时去掉内边距（源码注释：`unframed` → `pad = (0,0)`），
  所以不能简单“去掉父 padding 再靠 textarea 内 padding 保字距”，需要先验证 cpui 是否
  提供可设置内部 padding 的控件样式，或评估其他方案（见 §5 待决）。

### 2.3 目录跳转不是平滑滚动

`workspace/panes.rs::reading_body()` 现有逻辑：点击目录后按 `BlockWindow.tops` 估计目标 offset，
`set_scroll_offset` 瞬移，随后最多 24 帧“估计跳 → 实测对齐”循环。它解决了窗口化下目标块
未渲染的问题，但没有动画，也不是原版的手感。

原版 Aimio（`outline_scroll.rs` / `outline_jump.rs`）的原理可迁移：

- 固定总时长 **320ms**，easeOutCubic 绝对插值（距离只改变速度曲线，不改变时长）；
- 每帧按 `d0 × [e(t) − e(t_prev)]` 推进；
- 用户手动滚动（锚点反向移动或同块位移偏离计划超过容差）立即打断；
- 终点用精确对齐收尾；`ListState` 不可测时退化为直接对齐。

cpui 普通 scroll 没有内置跳转动画，需要应用层用 `scroll_offset` / `set_scroll_offset` +
`request_repaint` 实现同一状态机；译文若改用 `ui.list` 则可直接用 `scroll_smooth()`，
但为了两种视图同一手感，建议统一走应用层状态机（见方案 D3）。

### 2.4 目录跟随与长目录

`workspace/outline.rs::sync_active()` 只在原文预览调用，依据 `app.outline_tops`（标题块 y）
与 `outline_blocks` 更新当前项；译文视图分支提前 `return`，并主动清掉 `outline_target`，
所以译文视图没有目录跟随（roadmap backlog 已登记“译文视图目录滚动高亮”）。

`visual-baseline.md` §4 还要求“目录列表滚到当前项顶部”，现有面板只是改变高亮行的底色，
没有把当前项滚进面板视口；长目录点击正文也没有平滑跳转。

### 2.5 分栏滚动同步未接

`config.scroll_sync` 与设置页开关已有，`scroll_sync.rs` 只存在于原版；新版没有对应实现
（roadmap §3.2 已登记）。cpui 已提供所需原语：

- `ui.scroll_metrics(&area).progress()` 与 `ui.set_scroll_offset(&area, …)`；
- 多行 textarea 的 response 也可作为 area 读取 `scroll_offset` / `scroll_metrics`；
- 列表可用 `top_row` / `set_top_row`。

因此不需要原版的 150ms 轮询线程，可以在同一帧内比较两侧 progress + 锚点吸收，
实现“谁动谁主导”的双向跟随（详见 D5）。

### 2.6 译文视图与预览排版分叉（表格被裁 / 错位）

`translate/translate_view.rs::render()` 用 `ui.list(count).estimated_row_height(48).fill()`，
每行调用 `preview/md_view.rs::render_markdown()`；而原文预览用
`render_document()` + `BlockWindow` 窗口化。两者差异：

| 差异 | 预览 `render_document` | 译文 `render_markdown` |
|---|---|---|
| 页首/页尾留白 | `reading_body` 统一 `pt(page.top)/pb(page.bottom)` | 只有父容器同一份 pt/pb，行内没有页首规则 |
| 块间距 | `block_spacing()`：标题 top/bottom 按规格、`previous_after.max(before)` 合并 | 每块统一 `.pb(block_gap)`，标题上下规格丢失、相邻行间距叠加 |
| 首块 H1 标题规格 | `is_first_title` → `title_h1`（34px） | 一律按普通 H1（26px） |
| 窗口化 | `BlockWindow` 只渲染可见块 + 上下占位 | `ui.list` 虚拟化，但行内再渲染整段 Document |
| 容器方向 | 滚动容器内是 `column`，块在 column 中 | list 行是 `row`，行内再包 `column`；表格的横向 `ui.scroll().flex_row()` 嵌在 row 行内 |
| 宽度上下文 | 正文列宽容器 → column → 块 | 列宽容器 → list（滚动容器）→ row → column → 块；表格 `available_width` 与宽度传导需逐个样本核对 |

高风险点：表格（`table.rs`）在超过 5 列时用 `ui.scroll().flex_row().w_fill()` 做横向滚动；
该横向 scroll 容器被放进 `ui.list` 的 row 行内，高度/宽度只由行内容决定，容易出现
“横向滚动容器高度被压扁/表格底部被裁”“单元格宽度按 list 行宽而非正文列宽计算”等现象。
这与用户报告的“表格被裁、内容排版错位”一致，需先用样本（5 列表 / 6 列表 / 代码块 / 图片 /
标题 / 引用 / 嵌套列表）做离屏截图对照，锁定具体成因后再改。

结论：译文视图没有接入 Phase-3 的整篇排版链路，只复用了单块绘制函数；继续保留
`ui.list` 会长期存在两套排版逻辑。建议把译文改为与预览同一套“块窗口化 + 阅读滚动容器”
模型（D2），或在保留 list 的前提下抽出共享的排版上下文（备选，见 §5）。

### 2.7 i18n 与官方机制不一致

现状：

- `aimio-i18n` 是自研零依赖穷举文案表（`Text` 枚举 + `tr`/`fill`），界面语言由
  `config.language` 驱动，`app.locale` 每帧传入各渲染函数。
- cpui 只用到了 `Options::locale` / `ui.set_locale` 来切换框架内建文案（对话框、编辑菜单等）；
  设置页注释明确写“无需 fluent”。
- 未启用 cpui 的 `i18n` feature（Fluent）；没有 `.ftl` 文件、`Translations::install`、`t!`、
  `ui.set_language`、`cpui::i18n::languages()`、`Translations::check()`。
- 语言列表写死中/英两项；`aimio-translate` 逻辑层直接依赖 `aimio-i18n` 生成 provider 错误
  文案，逻辑层与界面文案机制耦合，无法独立本地化。

与官方口径的差距：没有 Fluent 的变量/复数/属性/回退，没有安装语言协商，没有完整性检查；
框架文本与应用文本是两套机制，语言切换需要同时维护 `config.language`、`app.locale`、
`ui.set_locale` 三处（现有 `settings/mod.rs` 已这样做），后续新增语言会继续分叉。

### 2.8 主题与官方机制不一致

现状：

- `config.theme` 只有 `Light` / `Dark` 两档，没有“跟随系统”。
- `boot.rs` 用 `Options::theme(app_theme(dark, …))`（两套相同的单一主题），而不是
  `Options::themes(light, dark)` + `Appearance::System`；设置页切换用 `ui.set_theme`，
  同样把亮/暗合成为一套。
- `ui/tokens.rs::app_theme` 直接用字段覆盖 `secondary` / `radius_sm` / `radius` /
  `radius_lg` / `row_height` / `motion`，只对字号用了 `with_font_size`；没有使用官方
  `with_base_color` / `with_accent` / `with_radius` / `compact` 等入口（其中 `accent` 未改，
  因此没有派生色不同步问题，但主题定义方式与官方推荐不一致）。
- `reduce_motion` 通过重建单一主题实现，`motion = 0` 方向正确，但会丢失亮/暗两套主题的区分。
- 阅读区 `document_theme::TYPOGRAPHY` 使用固定像素（16/26、页面边距等），不随系统文本缩放；
  `visual-baseline.md` 的产品基准应保留，但需要明确它与 `Theme::with_text_scale` 的边界。
- 文档阅读色板 `document_theme::colors(is_dark)` 是产品视觉基准（飞书），不应改成 cpui
  `Theme`；但它必须始终从 `ui.theme().is_dark()` 取明暗，而不是从 `config.theme` 猜测。

## 3. 方案要点（详细施工图见 Phase-4/5 设计稿）

| 决策 | 要点 |
|---|---|
| D1 阅读滚动外壳 | 滚动容器铺满 pane，内容在内部限宽居中；空白区滚轮命中；源码页先做 textarea API 试验 |
| D2 译文排版 | 放弃 `ui.list`，改块窗口化 + 阅读滚动容器，与预览共用列宽/页间距/块间距 |
| D3 平滑跳转 | 320ms easeOutCubic、用户滚动打断、终点实测校正；`reduce_motion` 直达 |
| D4 目录跟随 | 原文用标题 y，译文用可见块起点；统一 `sync_active_block`；当前项 `scroll_into_view` |
| D5 分栏同步 | 同帧读 `scroll_metrics` progress + 锚点吸收；不新增线程 |
| D6 i18n | cpui `i18n` feature + `.ftl` + `t!` + `set_language`；逻辑层结构化解耦；`aimio-i18n` 收缩后删除 |
| D7 主题 | `Options::themes` + `Appearance`（默认 System）；`with_*` 入口；阅读明暗取 `ui.theme().is_dark()`；文本缩放接入排版 |
| D8 测试 | `cpui-test` 空白区滚轮/滚动条位置/跳转 settle/同步/截图；实机目测（P-022） |

## 4. 任务拆分候选

### 方案 A（推荐：两个阶段，风险隔离）

- **Phase-4 阅读区布局与滚动体系**：D1 + D2 + D3 + D4 + D5 + D8（布局/滚动部分）。
- **Phase-5 i18n 与主题官方机制对齐**：D6 + D7 + 相关测试与配置迁移。

### 方案 B（一个阶段，两条轨道）

- **Phase-4 阅读体验与基础机制对齐**：W1 D1/D3/D4/D5，W2 D2，W3 D6，W4 D7。
- 优点：一次收口；风险：范围大、验收面广，i18n 迁移会触碰大量调用点，易拖慢滚动修复。

## 5. 裁决结果（2026-12-15，所有者确认按推荐方案）

1. 阶段拆分：**两个阶段**——Phase-4 阅读布局/滚动/目录/同步，Phase-5 i18n 与主题。
2. 译文视图：**统一块窗口化**（D2），不再保留 `ui.list` 行模型。
3. i18n：**全量迁移 cpui Fluent**；`aimio-i18n` 收缩为逻辑层错误键，最终删除。
4. 主题：**加入 System 并作为默认**（`Appearance::System`），设置页三档。
5. 平滑跳转：**原版 320ms easeOutCubic + 用户滚动打断 + 终点校正**。
6. 源码页：**先做 cpui textarea API 试验**；失败则保留 24px 内缩并登记 backlog。
7. 阅读排版：**跟随系统文本缩放**，1.0 倍保持视觉基准。

## 6. 风险

| 风险 | 说明 | 缓解 |
|---|---|---|
| 滚动容器重构影响目录停靠/状态栏坐标 | 目录停靠依赖“可用宽 − 列宽”计算 | 先抽 `reading_geometry` 纯函数 + 单测，再改渲染 |
| 分栏右栏与左栏滚动条/同步的嵌套行为 | cpui 嵌套滚动“内层先滚到边” | 用 harness 逐项验证；同步写入避免回弹 |
| 译文窗口化高度估计误差 | 行高随译文变化，未测行会跳动 | 估计按块类型 + 实测回填 + 跳转终点校正 |
| 表格在译文行内被裁的根因未完全锁定 | 需样本复现 | 先写复现截图/测试，再改结构；不凭猜测改宽度 |
| i18n 调用点数量大 | `Text` 枚举散落多个 crate | 机械迁移 + `check()` 测试 + 分批提交 |
| 配置 schema 迁移 | `Theme` 增加 System、语言 tag 变化 | 版本 v7 迁移 + 旧值兼容测试 |
| P-022：harness 测不到真实渲染帧 | 滚动条/动画手感只有实机可见 | 所有 UI 交付附实机目测清单 |
