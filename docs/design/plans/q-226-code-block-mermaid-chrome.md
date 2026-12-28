# Q-226 代码块与 Mermaid 卡片外观与交互统一

- 状态：已验收（2026-12-28 所有者实机验收通过；§7 开放问题随验收按默认口径确认；安装版已重建）
- 日期：2026-12-28
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3.3 · [visual-baseline](../ui/visual-baseline.md) §2 · [component-standards](../ui/component-standards.md) · [icon-system](../ui/icon-system.md) · [standards/10](../standards/10-ui-delivery.md) · [standards/11](../standards/11-backend-first.md) · [Phase-22 设计稿 00](../specs/phase-22/00-media-blocks.md)
- 何时读：实现 / 验收 Q-226（代码块折叠、顶栏 chrome、Mermaid 统一卡片）前；查代码块 / Mermaid 顶栏与悬停口径时

## 1. 目标

一轮收口代码块与 Mermaid 图表卡片的视觉与交互，按所有者 6 条要求：

1. 代码块可折叠：三角折叠按钮放在语言名左侧；折叠后只保留代码块顶栏一条。
2. 代码块的语言名 / 横向滚动 / 复制按钮去掉**常态显示底色**；悬停底色保留（`code_pill_hover`），悬停时仍显底色。
3. 横向滚动与自动换行：文案与前置小图标互换（功能不变）；点击激活横向滚动后以蓝色文字/图标表示（不保留常驻激活底）；复制成功以绿色文字/图标表示。
4. 代码块顶栏的发丝分隔线隐藏。
5. Mermaid 图表归入代码块范畴：悬停同样显示 语言名 / 横向滚动 / 复制 按钮，另增加「放大显示」按钮。
6. 代码块悬停带蓝色焦点环。

## 2. 范围

### 做

- **统一代码家族卡片**（普通代码块 + Mermaid 图表）：同一套卡片底/边框/顶栏几何、语言名、折叠按钮、右侧操作按钮、悬停蓝色发丝焦点环；预览、编辑、分栏、译文共用基座渲染。
- **代码块折叠**：顶栏左侧三角按钮（展开 `ChevronDown` / 折叠 `ChevronRight`），折叠后卡片高度 = 顶栏高度（只留顶栏一条），正文/行号/横向滚动区/文本叶全部不出；折叠状态按块保存在当前页面会话（切换文档重置），预览与编辑各自维护；**折叠/展开走全局统一 `ui::motion::fold`（fold 档 ≈0.2s，`reduce_motion` 直达终态），不自写时长/曲线**。
- **顶栏视觉更新**：去掉语言名、横向滚动/自动换行、复制按钮的**常态显示底色**；**保留悬停底色** `code_pill_hover`（悬停时显底色）；去掉顶栏底部分隔线；激活横向滚动与复制成功不保留常驻底色，分别只用蓝色/绿色文字/图标表示（悬停时仍有悬停底色）。
- **横向滚动 / 自动换行文案与图标互换**（功能不变）：见 §4.2 状态表。
- **Mermaid 统一卡片**：预览与编辑均生成卡片顶栏（`Mermaid` 语言名、折叠、悬停按钮）；悬停按钮 = 自动换行/横向滚动、复制、放大显示（编辑页保留源码按钮；**验收修正**：编辑页展开源码时源码在图下方**同一卡片内**展开——卡片向下扩大、图与源码之间 1px 常规发丝分隔线 `code_border`（非蓝色）、外框/悬停焦点环为一个包住渲染与源码的完整框，不再使用独立源码卡）；预览点击放大在 lightbox 查看矢量图；默认自动换行 = 按列宽缩放适配，横向滚动 = 自然宽度 + 横向滚动区域；悬停同样带蓝色发丝焦点环。
- **后端归属**（standards/11）：状态/几何/文案 key/命中/动作契约全部在 `aimio-markdown`（`typeset` → `scene` → `query`）；app 只留瞬态集合、动作分发、lightbox 打开适配。
- **文档同步**：实现同一批更新 `visual-baseline.md` §2 代码块/代码卡按钮/Mermaid 行与 Phase-22 设计稿「仅编辑态生成悬停 chrome」边界注记；新增 i18n zh-CN / en-US 文案。

### 不做（明确排除）

- 不做 ArcMD 式交通灯、拖拽改高度、最大折叠行数控件（roadmap §3.3 顺延项仍保留）。
- 不把折叠状态写入配置/跨文档持久化（折叠/展开动画照常走统一 `motion::fold`，不另做页面私有动效）。
- 不改代码字号/行高/字重/行号/语法高亮/模型/导出；不改公式、图片、表格现有 chrome 的底色与按钮形态。
- 不改变源码卡既有交互（复制/关闭/展开动画/可编辑规则），只把 Mermaid 的入口按钮移到统一顶栏。
- 不新增依赖、不改 `third_party/cpui` 快照、不碰 backlog 其它项。
- 默认不升版本号；验收通过后按流程重建安装版。

## 3. 用户要求落点

| # | 要求 | 设计落点 | 验收 |
|---|---|---|---|
| 1 | 代码块可折叠、三角在语言名左、折叠只留顶栏 | `BlockUiState.code_folded`（量化进度进缓存键）+ app `code_collapsed` 目标集合 + `motion::fold` 折叠动效；顶栏左侧 `CodeFold` 按钮（常显）；折叠完成时高度 = `header_height`，不排正文/行号/滚动区/叶 | A1 |
| 2 | 语言名/横向滚动/复制去显示底色（保留悬停底色） | 语言名去掉常态 `code_pill_fill`，悬停底色保留 `code_pill_hover`；`BlockChrome.fill: Option<Color>`，代码顶栏按钮常态填 `None`、`hover_fill = Some(code_pill_hover)`；激活/复制只改 ink（蓝/绿），无常态激活/复制底色 | A2 |
| 3 | 横向滚动/自动换行文案与图标互换、激活变蓝 | 自动换行态：`Text` 图标 +「自动换行」（悬停显）；横向滚动激活态：`ArrowLeftRight` 图标 +「横向滚动」（常显、蓝色 ink，悬停仍有悬停底）；点击仍只切换 `code_unwrapped` | A3 |
| 4 | 顶栏发丝分隔线隐藏 | 删除顶栏 `code_header_divider` Fill 项；顶栏可用高度取完整 `header_height`（不再预留 1px） | A4 |
| 5 | Mermaid 归代码块范畴 + 放大显示 | Mermaid 走同一卡片骨架与顶栏 chrome；按钮含 自动换行/横向滚动、复制、放大显示（编辑 + 源码）；放大复用 lightbox；预览与编辑一致 | A5 / A6 |
| 6 | 代码块悬停蓝色焦点环 | `LaidBlock.hover_ring` 存卡片 rect/radius/`ui_accent`；场景在 `block_hover` 时发射 1px 像素对齐圆角发丝环；悬停不入缓存键不重排 | A7 |

## 4. 设计细节

### 4.1 统一卡片骨架与顶栏几何

- 卡片：复用现有代码卡 `code_fill`、`code_border`、`spec.border`、`spec.radius`、`spec.header_height`（36z）；**彻底去掉顶栏发丝分隔线**。卡头填充与卡体同色，展开态只保留顶部两角圆角；折叠态卡高 = `header_height`，卡头填充四角圆角与卡片外框一致。
- 顶栏（从左到右）：
  - **折叠按钮**：命中/悬停盒 `24z × 24z`（垂直居中），x = `origin_x + spec.pill_edge`；可见图标 16z 居中；展开 `ChevronDown`、折叠 `ChevronRight`；`ink = code_header_ink`、常态无底色、悬停显 `code_pill_hover` 底色、常显；`ActionKind::CodeFold`。
  - **语言名**：常态无底色（去掉 `code_pill_fill`），悬停底色保留 `code_pill_hover`；保留原最小宽 56z / 内距与文字样式（`code_header_ink`），整体右移至折叠按钮右侧（`fold_x + 24z + 2z`）；编辑态点击区仍走 `CodeLanguage`。
  - **右侧按钮组**（靠右内缩 `spec.pill_edge`，间距 `spec.pill_gap`，胶囊高 `spec.pill_height`）：代码块 = 自动换行/横向滚动、复制；Mermaid = 自动换行/横向滚动、复制、放大显示、源码（仅编辑）。语言名/按钮字体规格不变。
- 文字按钮（带图标 + 文案）沿用现有胶囊几何与图标尺寸（`spec.pill_font + 2z`），**常态底色 `None`、悬停底色保留 `code_pill_hover`**；编辑页 Mermaid 源码按钮为 24z×24z 纯图标按钮（沿用 Phase-22 图标按钮口径），同为常态无底色、悬停显悬停底色。

### 4.2 横向滚动 / 自动换行（文案与图标互换，功能不变）

| `code_unwrapped` | 语义 | 显示文案（zh / en） | 图标 | 可见性 | 文字/图标色 | 点击 |
|---|---|---|---|---|---|---|
| `false`（默认） | 自动换行（fit） | `preview-code-wrap` = 自动换行 / Wrap lines | `IconName::Text`（三行末行短） | 悬停显示（悬停时显 `code_pill_hover` 底） | `code_header_ink` | 切换为横向滚动（激活变蓝） |
| `true` | 横向滚动 | `preview-code-scroll` = 横向滚动 / Scroll horizontally | `IconName::ArrowLeftRight` | 常显（常态无底，悬停显 `code_pill_hover` 底） | `code_active_pill_ink`（亮 `#245BDB` / 暗 `#79ACFF`） | 切回自动换行 |

- 与实现前相比：两个分支的「文案 + 图标」对调，激活态仍对应 `code_unwrapped = true`（蓝色 `code_active_pill_ink`），`ActionKind::CodeWrap` 语义与点击行为不变。
- 无障碍名 `action_label_key(CodeWrap)` 与可见文案一致：`code_unwrapped == true` → `preview-code-scroll`，否则 `preview-code-wrap`。
- 复制按钮：常态悬停显示 `Copy` +「复制」、`code_header_ink`、悬停显 `code_pill_hover` 底；复制反馈 1500ms 常显 `Check` +「已复制」、`code_copied_ink`（绿）、无常态底色（悬停时仍有悬停底）；`payload` 始终为完整源码（折叠时也复制全文）。
- `BlockChrome.fill` 改为 `Option<Color>`：`None` 时场景不发射底色 Rect；`hover_fill` 仍为 `Option<Color>`，悬停时优先画 `hover_fill`（代码顶栏按钮/语言名悬停 = `code_pill_hover`）。表格复制、媒体源码卡按钮、源码卡头按钮仍传 `Some(...)`，外观不变。同步清理不再被消费的 `code_active_pill_fill`、`code_header_divider` 调色板字段（若确无其它消费方；`code_pill_hover`、`code_copied_fill` 保留）。
- **横向滚动容器（验收修正）**：`ScrollRegion.rect` 必须取「卡片/块完整可视区 + 底部滚动条留白」而非内容高度——cpui 横向滚动条画在滚动容器底边内 2px，容器止于内容底即压住最后一行。代码块 `rect = (origin_x, body_top, 卡片宽, 卡片底 − body_top)`、`content_w = code_left + line_w + code_right`（保留右侧内边距，条落在 `code_bottom` 留白并贴块下边）；宽表块底预留 12px（条最宽 10 + 距边 2）滚动条区；Mermaid 卡片正文 `height = body_h` 直抵卡片底。

### 4.3 折叠

- 状态：`BlockUiState.code_folded: u16`（0 = 完全展开，1000 = 完全折叠；量化进度进 `BlockCacheKey`，与媒体源码卡 `source_reveal` 同模式）；app 目标态集合 `code_collapsed: HashSet<BlockId>` 仅表示用户意图，不直接决定排版高度。
- 动效：app 每帧对「折叠目标块 ∪ 动画中块」调用 `ui::motion::fold(ui, ("code-fold", block.id), !collapsed)`（每块独立 key，支持多块同时动画、中途反向从当前进度继续、`reduce_motion` 直达终态），把 `open` 进度换算为 `code_folded = 1000 - round(progress × 1000)` 写入 `BlockUiState`；到终态后移出动画集合，不每帧重复调用稳定块。禁止在页面/业务模块手写 `Motion::new` / `animate_with`。
- 排版：按 `p = 1 - code_folded / 1000` 裁剪正文可见高：`可见卡高 = header_height + (body_pad_top + body_h + code_bottom) × p`；按可见高过滤正文绘制项（复用媒体源码卡裁剪口径），滚动区高度同步缩放；仅 `code_folded == 0`（完全展开）生成正文行盒/叶/文本区间/`ScrollRegion` 与可编辑命中，`code_folded ≥ 1` 隐藏正文；`code_folded == 1000` 时块高 = `header_height` 且不生成 `ScrollRegion`、忽略横向滚动偏移；顶栏 chrome（折叠、语言名、按钮）全程照常生成，复制仍可用。
- 复位：切换文档/重解析清空折叠集合与动画进度（与 `unwrapped` 同生命周期）；按块独立，不写配置。
- 编辑态：折叠（及动画中）不生成可落光标行/叶；点击折叠时若光标在该块内，先把光标移出该块（复用/扩展 `query::caret` 的移出逻辑）；键盘上下移动进入折叠代码块时自动展开（与媒体源码 `open_media_source_if_folded` 同口径），不把光标困在不可见位置。预览/译文/分栏无光标语义。
- Mermaid 折叠：同一条款（属于代码块范畴，同样接 `("code-fold", block.id)` 统一 fold 动效）；编辑页折叠 Mermaid 时若源码卡展开，一并收起源码卡，保持「只留顶栏一条」。

### 4.4 Mermaid 统一卡片

- 渲染入口统一：`LayoutFamily::Diagram { Mermaid }` 在预览与编辑都走同一个 Mermaid 卡片排版（替换原先阅读直接裸图、编辑单独 media 槽的分叉）；卡片骨架/顶栏/折叠/焦点环与代码块共用。
- 顶栏：语言名 `Mermaid`（常态无底色、悬停保留 `code_pill_hover` 底色）；按钮组 = 自动换行/横向滚动、复制、放大显示（`Expand` +「放大显示」，i18n 新 key `preview-code-zoom`）；编辑态追加源码按钮（`AngleBrackets` / 展开后 `Close`，payload `"0"`，点击进入下方卡片内联源码区）。预览不生成源码按钮/源码卡（维持 Phase-22 边界）。
- **编辑页内联源码区（验收修正）**：源码展开时卡片总高 = 顶栏 + 图体 + 1px 发丝分隔线 + 源码区（随 `source_reveal` 动画进度裁剪；图保持不动、卡片向下扩大）；分隔线颜色 `code_border`（常规灰，不随激活变蓝）；源码区复用 `layout_source_card(..., inline = true)` 只排文本/复制/关闭按钮与编辑映射，不画独立卡底/边框；`finish_block_chrome` 跳过 Mermaid 槽；整卡外框 `Border` 与 `LaidBlock.hover_ring` 均取总高，源码激活时外框用 `ui_accent`（整卡一个蓝框包住渲染 + 源码），源码区仍可编辑/复制/关闭。
- 图体：
  - 自动换行（默认）：按现有 `layout_mermaid(available = 卡片正文宽)` 等比缩小适配列宽（只缩不放），居中，上下留白 18z；
  - 横向滚动：按自然宽度布局（`scale = 1`），自然宽 ≤ 正文宽时仍居中，超宽时左对齐并登记 `ScrollRegion`（复用代码块横向滚动区/裁剪与 `scroll_x` 管线）；
  - 折叠时只保留顶栏，不排图体。
- 媒体槽：Mermaid 仍登记 `MediaSlot`（`kind = Mermaid`，rect = 图体实际矩形，供放大 viewer 定位资产；编辑态携带 `source` 供统一源码卡展开）。`finish_block_chrome` 对 `MediaKind::Mermaid` **不自动加媒体按钮**（按钮已统一到顶栏 chrome）；`query::media_hover_at` 跳过 `MediaKind::Mermaid`，编辑页悬停走 `interactive_block_at_editing`（`CodeBlock`）→ `block_hover`，与阅读一致。
- 放大：新 `ActionKind::CodeZoom`（payload = 媒体序号 `"0"`；标签 `preview-code-zoom`）或复用 `MediaZoom` 视实现清晰度定；阅读覆盖层与编辑动作分发都调用共享 lightbox 打开函数（按 `laid` + `scene` 定位 `DrawOp::Diagram` 资产），预览/编辑可用。图片/公式既有放大按钮与文案不变。
- 解析失败：保持现有「⚠ 错误提示 + 源回退卡」路径不变，不生成卡片头/按钮/焦点环。

### 4.5 悬停蓝色焦点环

- 排版期把卡片外框几何存 `LaidBlock.hover_ring: Option<HoverRing>`（`rect`、`radius = spec.radius`、`color = style.ui_accent`）；`UiState.block_hover` 命中该块时由场景 `build_chrome` 发射 1px 圆角描边（与媒体环同口径：先 round 坐标再 0.5 内缩，像素对齐最清晰），不依赖重排（悬停仍走瞬态通道，`LayoutCache.last_misses == 0`）。
- 覆盖范围：代码块与 Mermaid 卡片在预览/编辑/分栏/译文只要 `block_hover` 即显示；指针在卡片或其顶栏按钮上保持显示。表格/图片/公式既有 chrome 不因此改变（表格仍维持现静态外观）。

### 4.6 后端归属判定（standards/11）

| 能力 / 数据 | 归属 | 公开入口 / 数据所有者 |
|---|---|---|
| 卡片布局、顶栏几何、折叠/横滚变体、Mermaid 统一卡片、媒体槽登记 | `aimio-markdown::typeset` | `typeset/code.rs` 拆分出的卡片/顶栏模块；`typeset/types.rs::{BlockUiState, BlockChrome, LaidBlock, HoverRing}` |
| 折叠/横滚/复制/放大/源码动作契约与 a11y 名 | `aimio-markdown::scene` | `ActionKind::{CodeFold, CodeWrap, CodeCopy, CodeZoom, MediaSourceToggle}`；`build_chrome` / `build_items` |
| 悬停命中（Mermaid 走块命中而非媒体槽命中） | `aimio-markdown::query` | `query::page::interactive_block_at*`、`query/media_hover.rs`（跳过 Mermaid） |
| 折叠状态集合、`motion::fold` 逐帧进度推进、瞬态交互、动作分发、lightbox 打开 | app `richtext` / `reading_base` / `preview::lightbox` | 复用 `unwrapped`/`frontmatter_open` 与 `media_reveals` 模式新增 `code_collapsed` 集合与逐帧 `fold` 进度表；共享 `open_media_zoom_in(laid, scene, ...)` |
| i18n 文案 | `aimio-i18n` | `preview.ftl` 新增 `preview-code-fold` / `preview-code-unfold` / `preview-code-zoom`（zh/en） |
| 视觉规范与设计边界 | docs | `visual-baseline.md` §2 代码块/代码卡按钮/Mermaid；Phase-22 设计稿边界注记 |

### 4.7 体量预判（≤600 行硬卡）

受影响文件多已贴近上限：`typeset/code.rs`（573）、`media_card.rs`（583）、`layout.rs`（589）、`types.rs`（565）。实现时先在 `typeset` 内拆分：代码顶栏/卡片骨架拆到新模块（如 `typeset/code_chrome.rs`），Mermaid 卡片拆到独立模块（如 `typeset/diagram_card.rs`）；`media_card.rs` 不改大（只加 Mermaid 跳过分支，超限则外移源码卡渲染）；拆函数同步核对体量（P-072）。测试分文件新增，避免撑爆既有测试文件。

## 5. 里程碑与任务

| 编号 | 交付形态 | 自验方式 |
|---|---|---|
| Q-226-A 代码块卡片与顶栏 | 统一卡片骨架/去分隔线/去底色/文案图标互换/折叠按钮与状态/`motion::fold` 折叠动效/悬停焦点环；核心 + app 双端接线 | 核心排版单测（无 Fill、高度/行盒/滚动区断言、折叠进度 0/中间/1000 断言）、Harness 点击折叠/中途反向/`reduce_motion` 直达终态/切换横滚/复制全文/悬停不重排/焦点环；fmt/clippy/全量测试/check-size/check-secrets |
| Q-226-B Mermaid 统一卡片 | Mermaid 卡片头/折叠/悬停按钮/自动换行与横向滚动/预览与编辑放大/编辑源码入口与源码卡；跳过媒体槽自动按钮与媒体悬停 | Mermaid 排版/命中/文本宽度与横滚断言；预览/编辑 Harness 放大 lightbox、源码开关、复制、折叠；既有 Phase-22 Mermaid 测试按新口径更新 |
| Q-226-C 文档与验收 | `visual-baseline` / Phase-22 边界同步、i18n zh/en、roadmap/CHANGELOG/CONTEXT；所有者实机走查后重建安装版（不升版本） | 逐条验收场景全过；门禁全绿；实机走查通过 |

**交付形态汇总**：核心 `aimio-markdown` + app `aimio-app` + i18n + 文档 + 测试；不改依赖/模型/导出。自验以核心单测 + Harness + 门禁 + 所有者实机目测为准。

## 6. 验收方式（逐条可执行）

- [x] A1 代码块顶栏语言名左侧有三角折叠按钮；点击后走统一 fold 动效（≈0.2s，`reduce_motion` 下直切）收缩到只剩顶栏一条（正文/行号/滚动条不显示），展开同理且中途可反向；每块独立、切文档重置；折叠态复制仍复制完整代码。
- [x] A2 代码块语言名、自动换行/横向滚动、复制按钮常态无底色，悬停时显示悬停底色（`code_pill_hover`）；激活横向滚动为蓝色文字/图标（无常态激活底，悬停仍有悬停底），复制成功为绿色文字/图标（无常态复制底，悬停仍有悬停底）；代码块顶栏无发丝分隔线。
- [x] A3 自动换行态悬停显示 `Text` 图标 +「自动换行」；点击后进入横向滚动：按钮常显 `ArrowLeftRight` 图标 +「横向滚动」且为蓝色，代码不折行可横滚；再点回到自动换行；a11y/tooltip 文案一致。
- [x] A4 预览/编辑/分栏/译文中的代码块悬停整卡出现 1px 蓝色圆角发丝焦点环（像素对齐），悬停与按钮悬停切换不触发布局重排；移出即消失。
- [x] A5 Mermaid 图表卡片（预览与编辑）悬停显示顶栏：`Mermaid` 语言名、自动换行/横向滚动、复制、放大显示（编辑另有源码按钮）；复制复制源码；放大打开 lightbox 并可缩放/关闭。
- [x] A6 Mermaid 默认按列宽缩放适配；切换横向滚动后按自然宽度显示，超列宽时可横向滚动；折叠只留顶栏；预览/编辑均带蓝色悬停焦点环。
- [x] A7 编辑页代码块折叠后光标不落在不可见内容中（折叠移出光标 / 键盘跨块进入自动展开）；Mermaid 源码卡开关与折叠互不残留。
- [x] A8 既有表格/图片/公式/源码卡外观与交互不回归；亮暗主题、字号档位（z 缩放）下新几何正常。
- [x] A9 门禁全绿：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`、全量 `cargo test --workspace --locked --offline --no-fail-fast`、`scripts/check-size`、`scripts/check-secrets`；所有者实机走查通过后重建安装版（版本不升），同步 CHANGELOG / CONTEXT / roadmap。

## 7. 风险与开放问题（2026-12-28 随验收按默认口径确认）

| 项 | 本方案默认（推荐） | 需确认点 |
|---|---|---|
| Mermaid 的自动换行/横向滚动语义 | 自动换行 = 按列宽缩放适配；横向滚动 = 自然宽度 + 横向滚动区 | 是否认可此功能映射（按钮确实可用） |
| Mermaid 折叠 | 同代码块给折叠三角与顶栏 | 是否需要 Mermaid 也能折叠；不需要可去掉折叠按钮 |
| Mermaid 编辑页源码入口 | 保留源码按钮/源码卡，移到统一顶栏右侧；预览不生成 | 是否保留编辑态源码入口位置迁移 |
| 折叠状态持久化 | 不写配置（会话内按文档保留，切文档重置）；展开/收起动画按统一 `motion::fold` 执行 | 是否要求跨会话持久化折叠状态 |
| 语言名胶囊几何 | 保留原最小宽 56z 与内距，仅去底色并右移到折叠按钮后 | 是否要求去底色后文字左对齐/去掉最小宽 |

| 风险 | 应对 |
|---|---|
| 代码/M4 现有测试断言（代码卡头分隔线、pill 底色、Mermaid media 槽按钮/悬停）按旧口径写死 | 开工先全局搜 `code_header_divider`、`code_pill_fill`、`MediaZoom`、Mermaid 相关断言，按新设计逐项更新并保留回归 |
| `typeset/code.rs`/`media_card.rs` 贴 600 行上限 | 先拆 `code_chrome`/`diagram_card` 模块再扩展；拆函数同步核对体量；每个提交跑 check-size |
| Mermaid 预览放大需复用 lightbox 且 `reading_base` 当前无 `laid` 访问入口 | 共享 `open_media_zoom_in(laid, scene, ...)`，阅读侧传入 `last_layout`；编辑侧保持原入口；加双端 Harness 测试 |
| 折叠与编辑光标/选区/查找的交互 | 折叠块不生成行/叶；跨块键盘进入自动展开；点击折叠移出光标；补 Harness 回归 |
| 折叠动画帧逐帧重排与中途反向 | 沿用媒体源码卡 `source_reveal` 量化进度（u16 进缓存键）与 `motion::fold` 逐块 key；动画结束移出活动集合；Harness 断言行高变化、中途反向与 `reduce_motion` 直达终态 |
| 预览态新增 Mermaid hover/ring 与 Phase-22「仅编辑态生成 chrome」边界冲突 | 本任务明确扩展为代码家族（代码块/Mermaid）双端悬停；在同一批更新 Phase-22 设计稿边界注记并写进 CHANGELOG |
