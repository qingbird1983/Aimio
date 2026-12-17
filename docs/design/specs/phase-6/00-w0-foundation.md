# Phase-6 W0 设计稿：ArcMD 排版对照 · 排版比例化 · 配置 v7 · 文档修订 · 样本基准

- 状态：已验收（2026-12-16 所有者确认 C1=A / C2=A / 其余全部采纳；W0 落地且阶段验收通过）
- 日期：2026-12-16
- 关联：[Phase-6 合同](../../plans/phase-6-markdown-polish.md) · [research/12](../../research/12-ArcMD与cpui渲染适配评估.md) · [visual-baseline](../../ui/visual-baseline.md) · [ADR-0007](../../adr/ADR-0007-cpui-dependency-for-remote.md) · [00-roadmap §4](../../roadmap/00-roadmap.md)（ArcMD 路径见 `local/paths.md`）
- 何时读：Phase-6 W0~W5 开工前；改阅读区排版、颜色 token、阅读偏好或预览/译文接线时

## 1. 待所有者确认（定稿门）

1. **字号/行距缩放口径（C1）**：grilling Q3 选项写「全部块随比例生效」，但 ArcMD 源码的「正文字号」只改正文（paragraph/quote/list 文本）字号，标题/表格/代码/间距不随其变（全页等比在 ArcMD 是另一个「页面缩放」偏好）。
   - **A（推荐）**：定义 `z = 正文字号 / 16`；内容排版尺寸全部乘 `z`（正文、标题字号/行高/上下距、块距、列表缩进、引用、代码卡与代码字号、表格字号/行高/padding、图片留白、Callout、公式字号）；**行距**只改正文段落行高比（默认 1.625，范围 1.2–2.2；标题/代码/表格行高比固定）；**页面框**（列宽、左右页边距 24、页首 48、页尾 140）不随字号缩放。默认 16/1.625 时与现有规格**零漂移**。
   - **B（严格 ArcMD）**：仅正文文本字号与行距变化，其余全部固定。
   - 推荐 A：符合 Q3/Q7 选项含义，字号调大时标题/表格/代码一起协调放大，不会出现正文比 H3 还大的失衡。
2. **图注字号（C2）**：ArcMD 图注走正文 16/26 Caption 色居中（无单独小字号）；本仓现为 12px。
   - **A（推荐）**：按 ArcMD 图注用正文规格（`body.size / body.line_height`，随 `z`）+ Caption 色居中，图注距图 8。
   - **B**：保留小号图注（`12*z`）。
3. **其余目标值按下表全部采纳**；有异议的项在确认时逐条指出即可。保留项见 §3。

## 2. 规格对照表（当前值 → ArcMD 值 → 目标值）

单位：逻辑像素（DIP）。`z` 见 §1-C1；下表「目标」列已含 `* z` 的按 `z` 缩放，页面框等不注 `* z` 的固定。

### 2.1 页面与通用块

| 项 | 当前 | ArcMD | 目标 |
|---|---|---|---|
| 正文字号 / 行高 | 16 / 26（1.625） | baseSize=正文字号；行高比=行距偏好（默认 26/16） | `reading_font_size`（16）/ `size × reading_line_height`（1.625 → 26） |
| 块距 `block_gap` | 8 | 8z | 8z |
| 页首 / 页尾 / 左右页边 | 48 / 20 / 24 | pageTop 48 / pageBottom 140 / margin ≥ 24 | 48 / 140 / 24（固定，不随 `z`） |
| 列宽 | 标准 820 / 较宽 1040 / 全宽 | 窄 680 / 标准 820 / 宽 1040 / 全宽（可调 560–1200） | 四档：窄 680 / 标准 820 / 较宽 1040 / 全宽（固定，不随 `z`） |
| 分隔线 | 1px + my(4) + block_gap 8 | 块高 25 + gap，线在块内 y+12.5，1px Rule | 块高 25z + block_gap，线居中 y+12.5z，1px Rule 色 |
| 块间距规则 | `max(上块 after, 下块 before)` | 各块自带 top/bottom/gap | 保持本仓规则；新增特例：表格上下 22z、图片上 16z/下 18z、代码块下 22z（14 内 + 8 外）、Callout 上下 16z+下 8z |
| 颜色：正文文字 | `#1f2329` / `#e8e8e8` | `#1F2329` / `#E3E4E7` | ArcMD |
| 说明/图注 `caption` | `#646a73` / `#a8adb5` | `#646A73` / `#A2A5AB` | ArcMD |
| 列表标记 `marker` | `#1456f0` / `#4e83fd` | `#1456F0` / `#4C88FF` | ArcMD |
| 边框 `border` | `#dee0e3` / `#3a3f45` | `#DEE0E3` / `#393B40` | ArcMD |
| 引用竖线 `quote_bar` | `#bbbfc4` / `#6b7178` | `#BBBFC4` / `#9A9FA8` | ArcMD |
| 分隔线 `rule` | `#1f2329` α.15 / `#3a3f45` | `#1F232926` / `#FFFFFF26` | ArcMD |
| 链接 `accent` | 走 cpui `theme.accent` | `#336DF4` / `#4C88FF` | ArcMD（文档色板独立于界面 accent） |
| 占位/禁用 `placeholder` | 无独立 token | `#BBBFC4` / `#61646B` | 新增 token |
| 任务边框 / 完成 `task_border` / `task_done` | 纯文本 ☑/☐ | `#00000038` / `#FFFFFF4D`；`#646A73B3` / `#BCC0C7`（完成文本删除线） | 新增 token；完成项文本 `task_done` + 删除线（W1 视觉、W3 交互） |
| 图片阴影 `image_shadow` | 无 | `#00000014` / `#00000026` | 新增 token |

### 2.2 标题

| 项 | 当前 | ArcMD | 目标 |
|---|---|---|---|
| H1~H6 字号 | 26 / 22 / 20 / 18 / 16 / 16 | 同 | 26z / 22z / 20z / 18z / 16z / 16z |
| H1~H6 行高 | 36.4 / 30.8 / 28 / 25.25 / 26 / 26 | 36.4 / 30.8 / 28 / 25.2 / 26 / 26（≈1.4×） | 36.4z / 30.8z / 28z / 25.2z / 26z / 26z |
| H1~H6 上间距 | 26 / 22 / 20 / 18 / 18 / 16 | 同 | 26z / 22z / 20z / 18z / 18z / 16z |
| H1~H6 下间距 | 10 / 8 / 8 / 8 / 8 / 8 | 同 | 10z / 8z / 8z / 8z / 8z / 8z |
| 标题字重 | 500（飞书口径） | 400（CJK medium 解析不稳定） | 400（随 `z` 不变） |
| 首块 H1（页面标题） | 34 / 55.25，上 0 下 22 | 同 | 34z / 55.25z，上 0 下 22z |
| 首块 top | 0 | 0（任意首块 top=0） | 0 |

### 2.3 行内样式

| 项 | 当前 | ArcMD | 目标 |
|---|---|---|---|
| 粗体 | cpui `font_bold()`（700） | `boldWeight` 默认 600 | 字重 700（2026-12-17 Q-148：cpui 请求 600 时系统字体无 600 档会走合成描边发虚，改 700 命中真实 Bold 字面） |
| 斜体 / 删除线 | cpui italic / line_through | 同 | 保持 |
| `==高亮==` | 底色（亮 `#fff3a3` / 暗 `#5c4a1a` 已定稿），无圆角；内嵌 `**加粗**` 时两侧 `==` 不配对 | 圆角 2；默认亮黄 `#FFF67ACC` | **底色保留定稿值**；圆角 2；内容可含加粗/斜体/代码等行内节点（2026-12-17 Q-148，标记可跨兄弟行内节点） |
| 行内代码 | cpui `t.code()`：Mono 16、pad 4、圆角 4、`theme.muted` 底（规格表未管） | 0.875em、`InlineFill` `#F2F3F5`/`#303136` 底、`InlineText` `#2B2F36`/`#D5D7DB` 字、圆角 4、无显式 pad | 0.875em（14z）、Mono、底色/字色用 ArcMD token、圆角 4、左右 pad 4、不被高亮覆盖 |
| 链接 | cpui `t.link()`：`theme.accent`，hover 下划线 | `Accent` 色，下划线仅显式写时；装饰色 Accent α.35 | `Accent` 色、常态无下划线、悬停显示下划线（cpui 现有交互保留） |
| 键盘键帽 `kbd` | 按行内代码样式（14px 胶囊） | `system-ui` 0.84em、字重 500、`InlineText` 色；三层键帽：面 `Popover`、边框 1px `CodeBorder`、底影下移 1.5、半径 4.5、左右各外扩 3.5、高 `min(行高-1, max(15, size×0.84×1.55))` | ArcMD 键帽（cpui 本地补丁支持 run 边框/pad/半径/底影；W4 接线，W1 先做样式底座） |
| 上下标 `sub`/`sup` | 普通文本 | 0.72em；sub 基线下移 0.18em、sup 上移 0.35em | ArcMD（cpui 本地补丁：run 字号比例 + 基线偏移；W4 接线） |
| 脚注引用 | Unicode 上标数字 + 链接 | 0.72em Accent 色 | 0.72em（普通数字 + 基线偏移 −0.35em 上标）、`link` 色链接（2026-12-17 Q-150：Unicode 上标字形过小，改用普通数字缩放上标） |
| 行内图片 | `🖼 alt` 链接占位 | — | 保持 |

### 2.4 列表与引用

| 项 | 当前 | ArcMD | 目标 |
|---|---|---|---|
| 列表缩进 / 项间距 | 24 / 4 | `(24 + indent×24)z`；每项 bottom 8z | 标记列宽与每级缩进 24z（顶层正文左缘 24z，嵌套每级 +24z）/ 项间 8z |
| 列表标记样式（2026-12-17 Q-147 落地） | 无序 `• ` / 有序 `n. ` 13px 纯文本，嵌套不换样式且含子列表时标记被垂直居中 | 无序：实心圆 → 空心圆 → 实心方块循环，直径 5.5z / 方块 5z，描边 max(1,z)，左缘距正文起点 20z；有序：十进制 → 小写字母 → 小写罗马数字循环，16z（与正文同字号）+ 等宽数字，右对齐距正文起点 6z（长序号向左溢出，正文列不移动） | ArcMD 口径，标记与首行顶对齐；任务框同用 24z 标记列宽 |
| 列表标记色 | `marker` | `Marker` | `marker`（ArcMD 值，见 §2.1） |
| 任务列表 | `☑ `/`☐ ` 纯文本，无已完成样式 | 已完成文本 `TaskDone` 色 + 删除线；任务框 | W1：完成项 `task_done` 色 + 删除线；W3：方框可点击回写；2026-12-17 Q-149：框 16z 圆角 4z，未完成 1z `task_border` 细边（`stroke_path` 四边等宽），已完成 `link` 浅蓝实心底 + 白对勾 |
| 引用竖线 | 宽 2、圆角 0、间距 14；文字 `text` 色 | 宽 2 圆角 1、文字右移 14z、装饰高度 = 块高 − 8z；文字 `Caption` 色 | 竖线宽 2z 圆角 1z、间距 14z、高度 −8z；文字 `caption` 色 |
| 引用背景 | 无 | 默认无（仅自定义 `blockBackground` 才有） | 无 |

### 2.5 代码块（ArcMD 静态阅读态；无交通灯/折叠/高度控件）

| 项 | 当前 | ArcMD | 目标 |
|---|---|---|---|
| 卡片几何 | 满列宽；内边距 12；圆角 8；边框 1 `border` | 满列宽卡片；圆角 12z；卡头 36z + 1px 分隔线；文本起卡顶 48z、左 56z、右 18z、底 14z（块尾再加 8z gap）；阴影 Y+1.5z；内缘 1px；hover 边框过渡到 `BorderHover` | ArcMD（数值全部 ×z；块底距 22z = 14z 内 + 8z 外） |
| 底色/边框/文字 | `code_bg` `#f5f6f7`/`#2b2f36`、`border`、`text` | `CodeFill` `#F8F9FB`/`#16171B`；`CodeBorder` `#E2E5EC`/`#2C2F37`；`CodeText` `#24292F`/`#E5E7EB` | ArcMD |
| 卡头 | 无独立底色；语言纯文字 12 `caption`；24×24 圆形图标按钮（折行/复制） | 底色 `HeaderFill` `#F1F3F7`/`#1C1E24`，底部分隔线 `HeaderDivider` `#E3E6EE`/`#282B34`；语言 pill 高 24z、圆角 6z、`12z` 字重 500 `HeaderInk` `#4B5262`/`#C9CDD6`、底 `PillFill`、hover `PillHover`、最小宽 56z（左 10z） | ArcMD pill；去掉交通灯与折叠；语言 pill 常显 |
| 复制 / 折行按钮 | 24×24 图标圆钮；复制仅悬停显示、反馈 1200ms | 胶囊 pill：高 24z、圆角 6z、字 `11.5z` 字重 500、图标 `12.5z`、左右 pad 12z、间距 4z；复制在右缘内 10z，常 hover 显示，成功态 `CopiedFill`/`CopiedInk`（绿）显示「已复制」1500ms + 180ms 0.08 缩放脉冲；折行 pill 常态 hover 显示，不折行激活态常显并用 `ActivePillFill`/`ActivePillInk` | ArcMD pill；文案走 `.ftl`（中英）；`reduce_motion` 关闭脉冲 |
| 行号 | ≥2 行显示；字号 12 `caption`，与代码间距 12 | `12z`、右对齐锚点 x=38z、行高 22z、`LineNumber` `#98A0AE`/`#585E6D`、等宽数字 | ArcMD（右对齐至 38z，代码文本自 56z 起） |
| 代码字体/行高 | 14/22 | 14z / 22z（行高比 22/14） | 14z / 22z |
| 默认折行 | 软折行；横滚按块会话记忆 | 软折行；横滚由 pill 切 | 保持（折行状态按块会话记忆 256 LRU） |
| 高亮 token | 已定稿 21 色 | ArcMD 9 色 | **保留本仓已定稿语法高亮** |
| 代码卡 chrome token | — | Shadow `#0F172A0D`/`#00000042`；InnerRim `#FFFFFFCC`/`#FFFFFF10`；BorderHover `#C8CFD9`/`#3F4452`；HeaderFill/Divider/Ink/Muted、PillFill `#1F232908`/`#FFFFFF0A`、PillHover `#1F232912`/`#FFFFFF14`、ActivePillFill `#336DF41A`/`#4C88FF29`、ActivePillInk `#245BDB`/`#79ACFF`、CopiedFill `#16A34A17`/`#22C55E24`、CopiedInk `#15803D`/`#4ADE80`、LineNumber；Badge/Dot/PreviewHover 不用 | 新增上述 token |
| 回退卡片（非代码块失败回退） | 沿用代码卡 | raw：填充 `CodeFill`、边框 `CodeBorder`、圆角 8、左右 20z、上下 16z、无卡头、右上角语言小字 11z `Caption` | 按 ArcMD raw 口径 |

### 2.6 表格

| 项 | 当前 | ArcMD | 目标 |
|---|---|---|---|
| 列宽策略 | 自研：≤5 列按内容量权重铺满；>5 列每列最小 9em 横向滚动 | 自然宽估算 + 最小列宽 52z；5+ 列允许超正文宽 | **保留本仓自研智能列宽与横滚（所有者明确要求）** |
| 字号 / 行高 | 14 / 22 | 14z / 22z | 14z / 22z |
| padX / padY / 最小行高 / 每行追加 | 14 / 7 / 42 / 4 | 14z / 7z / 42z / 4z | 同（×z） |
| 表头底色 | `code_bg` | `TableHeader` `#F2F3F5` / `#28292D` | ArcMD table_header token |
| 表格线（外框/行线/列竖线） | `table_border` `#c7ccd4`/`#4b5563` | `TableLine` `#DEE0E3` / `#393B40` | ArcMD table_line token |
| 表头字重 | 加粗（cpui bold 700） | 500 | 500 |
| 斑马纹 | 无 | 默认无 | 无 |
| 块上下留白 | block_gap 8 | 上 22 + 下 22 | 上 22z / 下 22z（替换 block_gap） |
| 圆角 / 边框 | 8 / 1 | 8z / 1 | 8z / 1 |
| 对齐 / 单元格富文本 | GFM 对齐 + 富文本 | 支持 | 保持 |
| 表格复制（W3） | 无 | 无（仅文本选区） | 悬停表头右上复制按钮 → TSV（含表头） |

### 2.7 图片 / Lightbox

| 项 | 当前 | ArcMD | 目标 |
|---|---|---|---|
| 最大宽 | `min(680, 可用宽)` | 正文列宽（只缩小不放大） | `min(列宽, 原宽)`（不放大，不裁切） |
| 圆角 / 阴影 | 无 | 圆角 8、阴影 `ImageShadow` | 圆角 8、阴影 token（仅 1x 块图；HTML compact 图同圆角） |
| 上下留白 | gap 6 题注 | 上 16、图注距图 8、下 18 | 块上 16z、图注距图 8z、块下 18z |
| 题注 | 12px `caption` 居中（无单独行高） | 正文 16/26 `Caption` 居中 | 见 §1-C2：A=正文规格 ×z，B=`12z`；均居中 |
| 占位/失败 | 图标 + alt + 说明 | 圆角 8 占位、虚线 Caption | 保持本仓占位文案；圆角 8、上/下留白同图 |
| Lightbox | 1x–3x 缩放 + 拖动 | 圆角 12 面板、背景淡入 150ms | 保持现有 W5 交互；遮罩/圆角按 ArcMD 面板微调（不新增画廊翻页） |

### 2.8 公式

| 项 | 当前 | ArcMD | 目标 |
|---|---|---|---|
| 块级字号 | 18 | `16 × 1.21 = 19.36`（KaTeX 字体栈） | 19.36z（随 `z`） |
| 块级上下留白 | `pad_y` 12 | margin 18（无卡片） | 上下 18z（替换 `pad_y` 12） |
| 行内字号 | 16（与正文同） | `行内字号 = 正文 × 1.1` | `body.size × 1.1`（17.6 at 16），行高跟随正文 |
| 无编号 / 无底色 | 无 | 无 | 保持 |
| 颜色 | `colors.text` | `Text`；错误 `Danger` | 保持本仓回退口径（子集外源码卡片/原文） |

### 2.9 Mermaid / 图表

| 项 | 当前 | 目标 |
|---|---|---|
| 配色 | 已定稿 `diagram_theme` 亮/暗 | **保留**（不换 ArcMD 配色） |
| 静态容器 | 居中 canvas | 居中、上下留白 18z（ArcMD 静态态无卡片）；失败回退沿用 raw 卡片 |
| 节点/连线尺寸 | `DiagramSpec` 当前常量 | 随 `z` 缩放（字号/间距/圆角），保持现有 `DiagramSpec` 结构 |

### 2.10 GitHub Callout（W4 新增块）

| 项 | 目标（ArcMD） |
|---|---|
| 语法 | `> [!NOTE]` / `[!TIP]` / `[!IMPORTANT]` / `[!WARNING]` / `[!CAUTION]`，可带自定义标题与内部 Markdown 子块 |
| 几何 | 满列宽卡片；圆角 8z、边框 1 `Tone.Border`、底 `Tone.Fill`；左 48z（图标盒 24z 在 x+16z/y+17z + 8z 间距）、右 16z、上 16z、下 16z（块尾另加 8z）；内部子块用 body 排版 |
| 色调 | NOTE（blue）`#F0F4FF`/`#BACEFD`/`#245BDB`（暗 `#222D44`/`#2F4880`/`#5B93FF`）；TIP（green）`#F0FBEF`/`#B7EDB1`/`#2EA121`（暗 `#22342A`/`#2F5C38`/`#51C443`）；IMPORTANT（purple）`#F6F1FE`/`#CDB2FA`/`#6425D0`（暗 `#2E2640`/`#4B3A76`/`#A57CF5`）；WARNING（yellow）`#FFF5EB`/`#FED4A4`/`#DE7802`（暗 `#3B2D21`/`#694824`/`#FF9A2E`）；CAUTION（red）`#FEF1F1`/`#FBBFBC`/`#D83931`（暗 `#3B2527`/`#6B3435`/`#F76964`） |
| 图标 | 线性图标 18z：NOTE info、TIP bulb、IMPORTANT notice、WARNING warn、CAUTION stop；标题 = alerts 默认名或自定义标题 |

### 2.11 保留项（不随 ArcMD 重定）

- 语法高亮 21 项 token（`LIGHT_SYNTAX`/`DARK_SYNTAX`）。
- Mermaid 图表配色与系列色（`diagram_theme`）。
- `==高亮==` 底色（亮 `#fff3a3` / 暗 `#5c4a1a`）。
- 表格自研智能列宽策略（见 §2.6）。
- 本仓界面（chrome）主题 token 与字号档位（`ui/tokens.rs`、`typography.md`）；本次只改阅读区 `document_theme`。
- 目录面板、状态栏、顶栏布局（`visual-baseline.md` §4/§4.1 不动）。

## 3. 排版比例化与接线（源码接入点）

- 新增 `ReadingStyle { colors: DocumentColors, typography: Typography }`（`Copy`）；`Typography` 由 `Typography::from_reading(font_size, line_height)` 构造（`z = font_size/16`；默认 16/1.625 时数值 = 旧 `TYPOGRAPHY`）。
- 所有渲染入口改为消费 `&ReadingStyle`（替代模块内直接引用 `TYPOGRAPHY` 全局常量）：
  - `preview/md_view.rs`（`render_document` / `render_markdown` / `row_spacing` / 块间距 / 标题 / 引用 / 列表 / 段落 / 分隔线）；
  - `md_inline.rs`（粗体 600、链接色、行内码/kbd/上下标 patch 样式）、`code.rs`、`table.rs`、`md_extra.rs`、`md_image/`、`footnote.rs`、`html/`、`math/`、`mermaid/`、`md_window.rs`（估算乘 `z`，段落每行字数按列宽/字号重算，`PARA_CHARS` 不再写死 46）；
  - 外壳：`workspace/panes.rs`、`workspace/reading_geometry.rs`、`workspace/outline.rs`（跳转校正用同一 `page.top`）。
- **译文预览接线（所有者强调，不得漏）**：
  - `translate/translate_view.rs`：`render_markdown(...)` 传同一 `ReadingStyle`；页首/页尾 `.pt(page.top).pb(page.bottom)` 与跳转校正取同一 `page.top`；`row_spacing` 用同一 `Typography`；
  - `translate/translate_view.rs::estimate_row` 不再写死 26/46/48/46，改为由 `Typography` 推导（表行高 `table` 规格 ×z、段落按 `body` 与列宽估算）；
  - 译文视图的行高回填随 `z` 生效；切换字号/行距后 `translation_window` 高度缓存失效（与原文 `block_window` 同口径，修改偏好时重置窗口高度表）；
  - 分栏右栏（`reading_geometry` capped=false）、仅译文 / 对照 `+both` 模式都走同一 `ReadingStyle`；
  - 离屏 shot 增加译文预览页（`preview+translation` / `preview+translation+both`）作为排版前后对照。
- 配置变更入口：`App::reading_style()` 每帧由 `app.config` 读主题 + 字号 + 行距构造，不缓存全局状态；单测可显式构造极端值。
- 宫格缩略图（`gallery/card/paper.rs` 自绘微缩景观）不消费 `document_theme`，本轮不随阅读偏好变化（保持现状）。

## 4. 配置 schema v7

当前 `FORMAT_VERSION = 6`，本轮升 **v7**（合同原写 v8 系误记，实施时同步修正为 v7）：

| 字段 | 类型 | 默认 | 范围 / 规则 | serde |
|---|---|---|---|---|
| `reading_font_size` | `u8` | 16 | 12–28，步进 1；越界 clamp | `reading_font_size` |
| `reading_line_height` | `f32` | 1.625 | 1.2–2.2，设置步进 0.1；非有限/越界回默认或 clamp（`Config` 去掉 `Eq`，保留 `PartialEq`） | `reading_line_height` |
| `body_width` | `BodyWidth` 枚举 | `Standard` | 新增 `Narrow`（680）；保留 Standard 820 / Wide 1040 / Full | `"narrow"` 等 lowercase |

- 迁移：`load` 接受 version 6（按当前 `Config` 反序列化，新字段走 `#[serde(default)]`），写回 v7；v1–v5 沿用 `LegacyConfig` / `ConfigV1` 路径并把新字段置默认；其他版本拒绝。
- 旧配置注释修正：`BodyWidth::Wide` 注释 1020 → 1040，`body_width::WIDE` 注释。
- 设置页（W2）：设置›外观›文档新增「正文字号」滑杆、`行距`滑杆、正文宽度四档分段；新文案入 `locales/{zh-CN,en-US}/settings.ftl`（id `settings-reading-font-size*` / `settings-reading-line-height*` / `settings-width-narrow`）。滑杆控件用 cpui 现有 `Slider`（无则本地组合），变更即 `save_config` 并重排。
- `.ftl` 新增/更新（W1 代码块 pill 文案等）随各 W 同步，并跑 `cargo test -p aimio-i18n`。

## 5. cpui 本地补丁清单（ADR-0007 追加登记）

当前 `crates/cpui/src/ui/rich_text.rs` 的 run 共享段落字号（不可单 run 缩放）、无基线偏移、`bg()` 圆角固定 `theme.radius_sm`、无 run 边框/自定义 pad。为支撑 §2.3 的行内码 0.875em、高亮圆角 2、kbd 键帽、sub/sup，追加以下**本地小补丁**（不改公开语义，保留现有 API）：

1. `TextRun::font_scale(f32)`（`font_size_scale`）：`Run` 存比例，`look()` 用 `Font::new(kind, size * scale)`；行高仍由段落字号决定（不撑行高）。
2. `TextRun::baseline_shift(f32)`：`Look` 存基线偏移（em 或 px），`rich::paint` 文本绘制 y 叠加；背景/选区盒同步（或仅文本按偏移画，背景保持行盒，kbd/sub 不影响行高）。
3. `TextRun::bg_rounded(color, radius)`（或 `bg_with_radius`）与 `TextRun::pad_x(f32)`：覆盖 `RunKind` 默认 pad/radius；`TextRun::border(color, width)` 用于 kbd 键帽（或 kbd 在 `rich::paint` 用 run 级 border/pad/shadow 字段）。
4. `look()` 中链接色：允许 `run.color` 覆盖 `theme.accent`（现状已支持 `run.color.unwrap_or(ink)`，只需本仓 `apply_style` 传 `colors.link`；hover 下划线保留）。
- 加粗 600 与标题 400 走现有 `TextRun::font_weight(FontWeight(400/600))`，无需补丁。
- 补丁完成后：补 cpui rich_text 单测；在 ADR-0007「本地补丁清单」追加本组；cpui 仓本地提交（不推送），vendor 快照时一并带入（ADR-0007 既定流程）。

## 6. 文档修订（W0 一并完成）

- `docs/design/ui/visual-baseline.md`：按本稿重写 §1/§2/§3（阅读区基准改为 **ArcMD 默认纸面**；标注逆转变更日期与保留项）；§2.1 HTML 子集、§4 目录面板、§4.1 状态栏、§5 验收方式同步（验收文档改为 `xtask samples` + 样本/基准图；注明旧飞书基准被取代）。
- `docs/design/ui/typography.md`：不动界面档位；确认「阅读区不受本文件约束」表述仍成立。
- `crates/aimio-config/src/lib.rs` 注释（Wide 1020→1040；新增 v7 说明）。
- `docs/architecture/02-app-modules.md`：若新增 `ReadingStyle`/模块文件，更新 preview 目录树与接缝（注意该文件已近 300 行上限，先精简）。
- 本轮决策日志已登记逆转变更；W0 定稿后在契约/看板同步所有者确认结果。

## 7. 样本与离屏基准（W0 补齐）

- `xtask samples` 的 `sample.md` 扩展：GitHub Callout 5 调（W4 前可先放）、`<kbd>`、`sub/sup`、任务完成项、多次引用脚注、代码块（长短/多语言/无语言）、宽表（>5 列）、引用/列表/标题层级/分割线、图片（本地/SVG data URL）；`sample_covers_acceptance_blocks` 断言同步。
- `shot` 基准命令写入验收记录（`tmp/shots/` 不入库）：`preview` / `preview+translation` / `preview+translation+both` × 亮暗 × 默认(16/1.625) / 极端(12/1.2、28/2.2) / 窄 680，对照文字区与译文页首/页尾/行高一致。
- W1 起每改一块，按 standards/10 走所有者目测；离屏自检用 `cargo run -p aimio-app --example shot -- --page preview --path tmp/samples/sample.md --out tmp/shots/... --theme dark`。

## 8. 验收（对 W0 合同判据）

- [x] 本稿 §1 两项待确认经所有者确认并改「状态：定稿」（2026-12-16：C1=A / C2=A / 其余全部采纳）
- [x] 配置 v7 读写 / 迁移 / 默认值 / 越界收敛测试通过；`Narrow` 四档列宽测试
      （`aimio-config` 单测 + `tests/config.rs`；`FORMAT_VERSION = 7`）
- [x] `ReadingStyle` 落地（`preview/typography.rs`）且默认参数下旧渲染测试全绿（零漂移）；
      参数变化单测（`z` 缩放、行高、公式、窗口估算：`document_theme`/`md_window` 测试）
- [x] 译文预览接线：`translate_view` 消费同一 `ReadingStyle`/`Typography`（页首尾、`row_spacing`、
      `estimate_row`、`render_markdown`、跳转校正）；`panes` 偏好变化清空原文/译文窗口高度表；
      `preview+translation` 离屏 shot 可出图
- [x] `visual-baseline.md` / `architecture/02` / `pages.md` 文档修订完成；样本（Callout/kbd/上下标/
      多引用脚注）与 shot 基准可用；cpui 补丁（W1/W4 所需）在 §5 登记，待 W1 实装时补入 ADR-0007
- 自验：`cargo fmt --check` / `clippy --workspace --all-targets -D warnings` / `check --workspace`
  / `test --workspace --locked` / `check-size` / `check-secrets` 全通过（2026-12-16）。
