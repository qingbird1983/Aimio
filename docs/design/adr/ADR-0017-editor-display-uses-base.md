# ADR-0017：编辑页显示层统一走基座渲染（否决编辑专用排版层）

- 状态：生效（2026-12-21）
- 关联：[ADR-0013](ADR-0013-rich-document-model-wysiwyg.md)（富文档模型/两态保留）· [ADR-0014](ADR-0014-unified-markdown-base.md)（基座唯一排版，编辑落位部分被本 ADR 修订）· [ADR-0015](ADR-0015-independent-markdown-core.md)（`aimio-markdown` 分层）· [ADR-0016](ADR-0016-ui-only-app-backend-core.md)（app 零纯逻辑）
- 何时读：改编辑页渲染/编辑覆盖层、给编辑页新增块族交互、或评估恢复属性块编辑之前

## 背景

Phase-12 M4b 把编辑显示态的排版/绘制/场景/几何迁入 `aimio-markdown::edit/`，与阅读基座
`typeset/`/`scene/`/`query/` 形成**平行的第二套排版**。编辑页因此出现与预览页的视觉漂移：
代码块/表格/callout 自造外围框与颜色/粗细差异、有序列表序号偏移；图片/网络图片/徽标等被
隐藏为源码框。这与「基座是唯一渲染排版」的初衷相悖——根因不是两套实现偶尔没对齐，而是
方法本身错误：编辑器不应拥有自己的渲染/排版。

## 决策

1. **编辑页显示层 = 基座渲染**：删除核心 `aimio-markdown::edit/` 与 app `richtext/` 全部自造
   排版/绘制/场景/几何模块；编辑页统一走 `typeset`（`LayoutCache`）→ `scene::build` →
   `md_base::{paint_ops, paint_media, PaintConfig}`（含图片/GIF/SVG/远程图片），与阅读页使用同一
   排版与绘制管线，显示一比一一致。
2. **源码 + 渲染同显仅保留公式/图表**：`DisplayOptions.editing=true` 仅对 MathBlock 与 Mermaid
   保留「源码框/代码卡 + 渲染预览」编辑显示态（沿用现有交互，后期再细化）；图片、HTML、frontmatter、
   代码块、表格、callout、列表、引用、脚注等一律按预览渲染。
3. **编辑能力与显示解耦**：编辑器只提供编辑能力。第一轮仅基础文本类（段落/标题/列表项/引用正文）
   可编辑，另保留公式/Mermaid 源码框编辑；代码块/表格/callout/图片/HTML/frontmatter 等属性块
   第一轮只读，其编辑方式后期基于基座交互能力（`query`/`Scene` 命中）重新设计。
4. **可编辑判定与导航归核心**：新增核心 `query::caret`（`editable_pos`/`editable_selection`/
   命中可编辑位置/左右上下/Home/End 导航/光标框）只消费 `RichDoc` 与 `LaidDoc` 几何，不排版；
   app `richtext/` 只保留交互覆盖层（输入/IME/选区/剪贴板/撤销/格式命令/滚动跟随）。
5. **暂缓项**：显示 Markdown 标记开关的实现随 `edit/markup.rs` 删除而暂不生效（配置字段保留、
   设置入口移除），随基座标记排版与基础文本编辑迭代恢复；查找替换、链接面板、右键菜单、斜杠命令、
   选区工具栏、行内公式/图片浮层、表格横滚、代码/表格悬停按钮交互、图片 lightbox 第一轮暂不从
   编辑页提供，后期按需在基座能力上恢复。

## 后果

- 编辑页与预览页共用同一渲染与媒体管线，视觉漂移根除；图片/网络图片/徽标等不再被隐藏成源码。
- 第一轮编辑能力收敛为基础文本 + 公式/图表源码框；属性块编辑与高级编辑器面板暂不可用，已登记
  roadmap backlog，后续迭代重新设计，不得再以「编辑器自己的 layout/paint/scene」方式实现。
- 守卫固化：核心 `src/edit/` 目录与 app `richtext/` 旧自造模块不得回潮（`structure_guard`）；
  编辑页交互代码不得出现自造排版函数与 `EditLayout`/`DisplayBlock` 等符号。

## 备选与否决

- **继续修补 `edit/` 与 `typeset` 对齐**：否决——两套排版永远会漂移，且重复维护全部块族。
- **保留 `edit/` 仅作为基座薄封装**：否决——只要编辑器持有自己的布局/绘制项，就无法保证一比一。
- **编辑页直接只做源码编辑**：否决——所见即所得是产品基线；显示与编辑解耦后仍可逐块恢复编辑。
