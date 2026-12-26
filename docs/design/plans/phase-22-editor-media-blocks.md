# 方案：Phase 22 编辑器媒体块交互（公式 / Mermaid 图表 / 图片：折叠源码 · 悬停控件 · 放大查看）

- 状态：**二十轮修订已落（2026-12-25；八~十一轮所有者实机验收通过并重建安装版 `dist\aimio-md-0.1.0-setup.exe` 8,321,305 B；二~十五轮见下 + **十二轮**：图片 / 徽标蓝色焦点环贴合媒体本体；**十三/十五轮**：公式 / 图表环上下外扩 8z → 4z → 2z（与源码卡顶 8z 留 6z 缝）；**十四轮**：展开源码框内源码按语言语法高亮；**十六轮**：表格复制图标（纯图标）移到表右上边外（编辑/阅读、GFM/HTML 统一）；HTML 表格源码钮在复制图标正下方堆叠；HTML 表格图片带可编辑 `<img>` 标签源码卡、表格单元格文字直接映射 raw 可原地编辑；**十七轮（验收反馈修复）**：HTML 表格 `<br>` 后 / 折行正文同样可原地编辑；表外复制/源码图标扩宽绘制画布到页边留白内真实绘制；**十八轮（页边距 24 + 滚动槽）**：表外复制/源码图标贴表右缘落入 24 留白；**十九轮（左右对称 24）**：撤回 `scrollbar_gutter()` 与 `SCROLLBAR_GUTTER` 扣减，列 + 左右页边对称；**二十轮（页边 38）**：24×24 图标 + 滚动条极限 12 + 保险 2 = 38，左右对称各留 38（`PAGE_MARGIN_X = 38`、`SCROLLBAR_OVERLAY = 14`；不加 `scrollbar_gutter`、不扣槽），预览/双栏/编辑/翻译四页同步；**十二~二十轮已由所有者实机验收通过（2026-12-26，编辑页提升到可用，本轮长工作收口），安装版已重建 `dist\aimio-md-0.1.0-setup.exe` 8,328,582 B（2026-12-26 00:43:50，0.1.0 未升）**；后续 Block 4+ 下次继续）**
- 日期：2026-12-25
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1/§3/§4 ·
  [设计稿 00](../specs/phase-22/00-media-blocks.md) ·
  [Phase-20 方案](phase-20-editor-strengthening.md) ·
  [Phase-13 设计稿 01 §3.4](../specs/phase-13/01-attribute-block-editing.md) ·
  [编辑功能闭环总表](../ui/editing-flow-checklist.md) ·
  [ADR-0013](../adr/ADR-0013-rich-document-model-wysiwyg.md) ·
  [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) ·
  [ADR-0017](../adr/ADR-0017-editor-display-uses-base.md) ·
  [standards/10](../standards/10-ui-delivery.md) · [standards/11](../standards/11-backend-first.md) ·
  [standards/12](../standards/12-interaction-first.md) ·
  [component-standards](../ui/component-standards.md) ·
  [motion-standards](../ui/motion-standards.md) · [icon-system](../ui/icon-system.md) ·
  [typography](../ui/typography.md) · [visual-baseline](../ui/visual-baseline.md)
- 何时读：确认下一轮范围 / 排期，或实现 Phase-22 任一里程碑前。

## 1. 目标

把编辑器内三类媒体块（块级公式、Mermaid 图表、块级图片）的编辑态交互收成一套统一形态：

1. **默认折叠源码**：进入编辑模式后，公式与图表的源码块不显示，只显示渲染结果（图片原本只显示图）；
   需要改源码时再显式展开。
2. **悬停轻量控件**：公式悬停右上角源码图标（`IconName::AngleBrackets` + 圆角方型高亮底）；
   图表 / 图片悬停外围加 1px 蓝色 accent 发丝焦点环，右上角显出放大（`IconName::Expand`）与源码图标。
   点击源码图标在当前媒体块**下方**展开源码块，图标变 `IconName::Close`（×），再点收起；
   源码块右上角带复制与关闭图标（复制点击变对号，1.5s 反馈）。
3. **展开动效**：源码块展开/收起走统一 `motion::fold` 动效；展开时媒体本体不变、不动，
   块高度向下展开、下方内容跟着滑动让位。
4. **放大查看**：图表 / 图片点击放大按钮，全窗放大查看，交互与既有图片 lightbox 一致
   （遮罩 / 缩放 / 平移 / Esc 或遮罩关闭）；图表用矢量按缩放重绘。
5. **悬停说明气泡**：本轮新增的所有图标按钮都有 tooltip（并同步作为无障碍名称）。
6. **链接图片 / 徽标（追加）**：带网络跳转链接（`http(s)://`）的图片或徽标，悬停右上角加
   `IconName::Link` 图标按钮；点击就地弹出锚定浮层面板——自上而下：标题「编辑链接」、
   链接名称输入框、链接地址输入框、底部右对齐三个并排按钮「打开链接 / 移除链接 / 应用链接」；
   默认弹出面板后光标落在「链接地址」输入框里；输入框统一复用 `ui::input::TextField`
   （聚焦 1px accent 蓝色发丝线边框）；所有链接图标带 tooltip。

- 给谁用：在所见即所得编辑页写作、需要改公式 / 图表 / 图片源码、查看大图，或编辑图片 / 徽标
  外层网络链接的用户。
- 解决什么问题：当前编辑页公式与 Mermaid 长期「源码卡 + 渲染」同显，占版面、干扰写作
  （backlog 顺延的「公式/图表编辑显示态细化」）；图表与图片在编辑页没有放大入口；
  三类媒体块缺少统一的悬停操作入口与焦点态；带链接的图片 / 徽标（如 README 徽章）没有就地
  编辑链接的入口。

## 2. 范围

### 做

- **M1 折叠显示态与源码块（核心排版 + 编辑页最小接线）**：公式 / Mermaid / 图片三类块在
  `editing=true` 下默认折叠源码（`source_reveal = 0`，不排源码卡、不产源码 spans），媒体渲染复用
  阅读态唯一路径；展开态在媒体下方追加统一源码卡（头部复制 / 关闭按钮 + mono 源码正文），
  媒体 rect 与位置不变，块高随 `source_reveal` 变化、下方块 tops 自然下移 / 上移；渲染失败保持
  错误 + 源码回退；核心单测 + 几何断言。
- **M2 悬停控件、焦点环与源码编辑闭环（编辑页覆盖层 + 核心场景）**：媒体悬停命中（只认媒体本体
  + 展开后的源码卡）；公式右上角源码图标按钮（展开后变 × 常显）；图表 / 图片外围 1px accent
  发丝焦点环 + 放大 / 源码按钮组；统一源码卡头部复制（对号 1.5s）与关闭；全部按钮走 `Item::Action`
  → `Scene.hits` 透明按钮 + `ui.tooltip` + aria 名；点击展开后光标落源码框首行、键盘上下进入折叠
  媒体块自动展开、关闭 / Esc 移出光标、切文档 / 退出编辑恢复默认折叠；展开进度经 `motion::fold`
  写入 `UiState`，可打断反向，`reduce_motion` 直达终态。
- **M3 放大查看**：`preview::lightbox` 扩为图片 / 图表共用 viewer（图表取
  `SceneAsset::Vector`，`paint_vector_asset` 支持缩放重绘）；图表放大按钮打开 viewer（遮罩 / 1x
  适配 / 滚轮与按钮缩放 / 拖动平移 / Esc·遮罩·关闭按钮退出 / tooltip）；图片放大按钮复用既有
  图片 lightbox。
- **M4 链接图片 / 徽标面板与收尾（追加）**：给带网络链接（`http(s)://`）的图片块与徽标在悬停
  右上角加 `IconName::Link` 按钮（如已有放大 / 源码按钮则并列；徽标只加链接钮）；点击就地弹出
  锚定浮层「编辑链接」面板：链接名称 / 链接地址两输入框 + 右对齐「打开链接 / 移除链接 / 应用链接」
  三按钮；默认光标落链接地址输入框；输入框走 `ui::input::TextField` 蓝色发丝线聚焦；打开走既有
  `open_in_browser` 安全协议白名单；移除 / 应用走核心一步撤销事务（名称写回图片 alt，地址写回
  外层链接，保留链接 title）；外点 / Esc 取消回焦；全量回归、性能基准、亮暗 shot、文档与阶段
  报告、所有者实机验收、安装版重建。
- **二轮修订（2026-12-25，所有者验收反馈）**：详见 §9。统一媒体域（`MediaSlot` / `BlockChrome`）、
  悬停瞬态化不重排（媒体 + 代码卡 / 表格 / 源码卡胶囊）、HTML `<a><img>` / `<picture>` / 行内
  `RawHtml` 图片链接编辑、1px 像素对齐发丝焦点环（公式 / 图表全内容列宽）、点击源码 / 放大不跳文首、
  编辑链接「移除链接」同底色、预览代码块 / 表格复制钮悬停卡顿修复。
- **三轮修订（2026-12-25，验收反馈）**：取消点击图片 / 引用图的顶部裸态编辑条；源码卡无发丝分隔线、
  距媒体视觉框 8px（当时暂不排编辑态 alt 题注；八轮已恢复为与阅读态同排，源码卡按统一卡位在块内容下 8px）；源码框点击激活蓝环。
- **四轮（ArcMD README 逐块案例）**：按 `F:\Warehouse\Github\ArcMD\README.md` 逐块实现；先做 Block 1（HTML 图片
  块：行悬停右侧源码钮展开完整 raw、图片悬停按钮旁源码钮展开解析后 `<img>` 标签）与 Block 2（HTML 属性文本块：
  默认渲染居中粗体，块行悬停右侧源码钮展开完整 raw 可编辑）；所有源码卡默认折叠，点击渲染文本不自动展开。

### 不做（明确排除；二轮修订后仍排除）

- 阅读态 / 译文 / 缩略图：行为不变（悬停控件、焦点环、放大按钮仅编辑态出现）。
- 行内公式 `$…$` 与行内图片编辑面板：保持既有就地浮层 / 顶部条（统一浮层归 Q-201）；行内图片
  仅有悬停环 + 放大 / `Link` 槽按钮，图片编辑表单仍随 Q-178 另开版。
- HTML 块（四轮）：块级完整 raw 与 HTML 独占图 `<img>` 标签只读/可编辑源码卡见 §10；GFM 表 / 行内 HTML 图 /
  徽标无媒体源码卡；HTML 表格单元格内的图片暂只有槽 + 环 + 放大，不含链接编辑。
- 只对 `http://` / `https://` 网络链接出现链接图标（Markdown `marks.link` 与 HTML 外层 `<a href>`）；
  相对链接、`#anchor`、`mailto:` 等不出现。
- 不新增渲染器 / 外部依赖、不改 cpui 快照、不改 ADR-0013 模型形状与 ADR-0017 显示层唯一基座；
  阅读态图表不提供放大；阅读态链接包图点击行为不变。

## 3. 方案要点

| 要点 | 做法 | 为什么 |
|---|---|---|
| 显示态统一走基座（ADR-0017） | 折叠 / 展开源码卡 / 悬停按钮 / 焦点环全部由核心 `typeset` 产出 `Item`（`UiState` 驱动），app 只在 `Scene.hits` 上叠透明按钮代理 + tooltip + 动作分发 | 不造第二套排版 / 几何；块级缓存可复用；与阅读态渲染一比一 |
| 默认折叠即阅读态媒体布局 | `layout_editing_block` 的公式 / Mermaid / 图片分支改为「复用阅读态媒体排版 + 可选下方源码卡」；`source_reveal = 0` 不排源码卡、不生成源码 spans | 折叠态公式 / 图表 / 图片外观与预览一致；正文不再被源码卡撑长 |
| 展开动效走 `UiState` 进度 | app 每帧对媒体块调用 `motion::fold(ui, ("media-source", id), open)` 取 0..1 进度，量化写入 `BlockUiState.source_reveal`（u16，0..=1000）；核心按进度裁剪源码卡高度并逐行显现文本、媒体 rect 不动、块高变化让后续 tops 位移；`reduce_motion` 直达终态 | 真相仍只有一份排版（G01）；不手写 Motion；可中途反向；无需 cpui 裁剪 API（`Painter` 无 clip，按进度裁 items） |
| 按钮 / 复制 / 焦点环复用既有 Action 管线 | `ActionKind` 新增 `MediaSourceToggle` / `MediaSourceClose` / `MediaSourceCopy` / `MediaZoom`；`IconName` 新增 `AngleBrackets` / `Expand` / `Close`（映射 cpui 同名图标）；`RenderStyle` 注入 `ui_accent`（`theme.accent`）画 1px 焦点环；复制复用 `copied` 1.5s 反馈 | 复用 `build_hits`、a11y、tooltip、`blocks.rs` 动作分发；颜色走主题 token，不写裸值 |
| 悬停命中只认媒体本体 | `query` 扩媒体块悬停命中（`Item::Math/Mermaid/Image` 的 rect；展开时并上源码卡 rect）；`refresh_hover` 不再只认代码 / 表格 | 图表 / 图片的整行空白不触发焦点环与按钮 |
| 源码编辑复用既有源码框 | 展开态复用 `append_source_card` 映射与 `input_source` → `edit_source_block` 事务；`source_context` / `editable_pos` 视 §6 决策扩到 `BlockKind::Image`；折叠态键盘进入自动展开并落光标，关闭时纯函数移出光标 | 一步撤销 / IME / 剪贴板不重造；图片源码事务 `edit_source_block` 已支持 `source_text(Image)` |
| 放大查看复用 lightbox | `preview::lightbox` 内容扩为 `Image | Diagram`；图表取当前 `Scene` 的 `SceneAsset::Vector`（Rc clone），`paint_vector_asset` 加 scale 参数按缩放重绘；遮罩 / 缩放 / 平移 / Esc / 关闭按钮与图片完全一致 | 一套 viewer 两用；矢量 3× 内保持清晰；不新开窗口 |
| 链接图片 / 徽标：模型 run 外层链接 + 就地锚定浮层 | 模型事实：链接包图是图片 run 的 `marks.link`（单图段落与徽标链同源）；核心新增 `image_link_context` / `set_image_link` / `remove_image_link` 纯事务（名称 = 图片 alt；保留链接 title；引用式链接应用转内联）；排版按「块内媒体序号」定位悬停的单个图片/徽标，只对带 `http(s)://` 链接的媒体生成 `Link` 按钮（`Item` 携带 `DocPos`/名称/地址 → `HitPayload::ImageLinkEdit`）；app 弹出锚定浮层（复用行内公式浮层样式与 `TextField`），三个按钮：打开走既有 `open_in_browser` 安全协议白名单、移除 / 应用走一步撤销事务 | 不在字符串上硬改 Markdown；链接名称与图片 alt 同源；沿用既有链接校验与安全外链口径；浮层不占正文流 |

## 4. 后端归属判定（standards/11）

| 能力 | 判定 | 归属 / 入口 |
|---|---|---|
| 编辑态媒体块显示态排版（折叠 / 展开源码卡高度与逐行显现、悬停 chrome 几何、焦点环 / 按钮绘制、`source_reveal` 进度裁剪） | 能脱离 UI 单测 → 后端 | `aimio-markdown::typeset`（`source_box.rs` / `blocks.rs` / `images.rs` / `types.rs`：`BlockUiState.source_reveal`）；公开入口为 `LayoutCache` 排版结果 `LaidDoc`/`Item` |
| 媒体块悬停命中（媒体本体 rect、展开态源码卡 rect） | 纯几何 → 后端 | `aimio-markdown::query`（扩 `interactive_block_at` 或新增 `media_block_at`） |
| 动作枚举 / a11y 文案 key / 语义图标 | 场景契约 → 后端 | `aimio-markdown::scene`（`ActionKind`、`IconName`；`action_label_key`/`build_hits`）；app `md_base/paint.rs::cpui_icon` 映射 cpui 与 `Strings::text` 本地化 |
| 渲染风格注入焦点环色 `ui_accent` | 主题适配 → app 注入、核心消费 | core `typeset::RenderStyle.ui_accent`；app `md_base/adapters.rs::render_style` 取 `ui::tokens::app_theme(...).accent` |
| 展开集合 / 动效进度采集 / hover / 复制反馈 / 动作分发 / 光标落入与移出 | 瞬态界面状态 + 编排 → App | `aimio-app::richtext`（`RichEditorState.source_open`、`blocks.rs`、`input.rs`、`mod.rs`）；动效只经 `ui::motion::fold` |
| 源码编辑纯逻辑（`BlockKind::Image` 纳入 `source_context`/`editable_pos`；关闭源码移出光标；折叠块上下导航落点） | 模型 + 几何纯逻辑 → 后端 | `aimio-editor::source_box`；`aimio-markdown::query::caret`；`aimio-markdown::document::source`（`edit_source_block` 已支持 `source_text(Image)`） |
| 放大 viewer（图表 / 图片统一遮罩、缩放、平移、关闭） | UI 绘制 / 交互 → App | `aimio-app::preview::lightbox`；`md_base/paint.rs::paint_vector_asset` 加 scale 重绘；图表资产仍是核心 `VectorAsset` |
| 链接图片 / 徽标查询与写回（名称、URL、移除、引用转内联、校验） | 模型纯逻辑 → 后端 | `aimio-markdown::document`（新增 `image_link_context` / `set_image_link` / `remove_image_link`；`RichEditor` 事务封装；复用 `apply_link` 的字段校验口径）；`aimio-editor` 源码框不涉及 |
| 链接按钮命中与悬停媒体身份（块内媒体序号 / `DocPos`） | 几何 / 场景契约 → 后端 | `aimio-markdown::typeset`（`BlockUiState.hover_media`、`Item::ImageLinkAction`）；`aimio-markdown::scene`（`HitPayload::ImageLinkEdit { pos, name, url }`、`IconName::Link`）；`query` 按块内媒体序号返回悬停命中 |
| 链接面板（锚定浮层 / 输入框 / 三按钮 / 外点 Esc / 打开浏览器） | UI 瞬态与交互 → App | `aimio-app::richtext`（新增 `media_link` 面板状态与渲染；`ui::input::TextField`；锚定/翻转/clamp 复用行内公式浮层做法）；打开浏览器复用既有 `workspace::reading_base::action::open_in_browser`（安全协议白名单） |
| 文案 key（展开源码 / 收起源码 / 复制源码 / 已复制 / 放大查看 / 编辑链接 / 链接名称 / 应用链接） | 文案 → i18n | `aimio-i18n` 双语 ftl + `Strings::text` 分支 |

## 5. 里程碑与任务

| 编号 | 交付形态 | 自验方式 | 看板 |
|---|---|---|---|
| M1 折叠显示态与源码块 | 核心编辑态排版改造（三类块默认折叠、媒体下方统一源码卡、`source_reveal` 进度高度与逐行显现、失败回退）+ 编辑页接线 | 核心单测（折叠无源码 items/spans、媒体 rect 不变、展开后下方块 tops 下移、进度中间值、失败回退）；app Harness 几何与截断断言 | [roadmap §1](../roadmap/00-roadmap.md) |
| M2 悬停控件与源码编辑闭环 | 媒体悬停命中 + 公式 / 图表 / 图片按钮与焦点环 + 源码卡复制（对号）/关闭 + tooltip/aria + `motion::fold` 动画 + 光标进入自动展开 / 关闭移出 / Esc / 生命周期；图片源码可编辑（按 §6 决策） | 核心命中 / 动作 / 光标纯函数单测；app Harness（悬停显隐、按钮点击切换、复制 1.5s 对号、动效进度与中途反向、`reduce_motion` 直切、tooltip/aria、键盘闭环、一步撤销）；亮暗走查 | 同上 |
| M3 放大查看 | 图表矢量 viewer + 图片放大按钮接既有 lightbox + `paint_vector_asset` 缩放 | 核心矢量缩放单测；app Harness（图表 / 图片放大打开、缩放平移、Esc/遮罩关闭、a11y 名称）；亮暗走查 | 同上 |
| M4 链接图片 / 徽标面板与收尾 | 核心图片链接查询 / 写回事务 + 悬停媒体身份与 `Link` 按钮（图片块与徽标链）+ 锚定「编辑链接」浮层（名称 / 地址 / 打开·移除·应用）+ 多徽标按悬停目标切换 + 全量回归 / 性能 / 文档 / 阶段报告 / 安装版 | 核心事务单测（名称→alt、URL、保留 title、移除、引用转内联、一步撤销、往返导出）；app Harness（悬停单徽标出钮、多徽标切换、面板预填/光标落地址/蓝色发丝聚焦、打开链接白名单、移除/应用、Esc/外点取消、tooltip/aria、不影响同排其它徽标）；全门禁 + 所有者实机验收 | 同上 |

- 节奏：按 **M1 → M2 → M3 → M4** 顺序，每批所有者实机验收后重建安装版（默认不升版本号，沿用 0.1.0）。
- 每批按「核心契约 / 单测 → app 接线 + Harness → 守卫 → 全门禁」收口；设计细则见
  [设计稿 00](../specs/phase-22/00-media-blocks.md)。

## 6. 决策点（所有者已确认，D1~D8 按推荐执行）

| # | 决策 | 推荐（默认） | 备选 |
|---|---|---|---|
| D1 | 任务轨 | **Phase-22（四里程碑）**：跨核心排版 / 场景 / 查询 + 编辑覆盖层 + lightbox + 链接浮层，值得设计稿与分批验收 | Q-217 单轮快迭代 |
| D2 | 块级图片源码框是否可编辑 | **可编辑**：展开后改 `![alt](url)` 文本，与公式 / 图表一致（`BlockKind::Image` 进 `source_context` / `editable_pos`；HTML 图片块仍只读） | 只读展示 + 复制（图片编辑完整面板仍随 Q-178 顺延） |
| D3 | 公式悬停是否加 1px accent 焦点环 | **统一加**：公式 / 图表 / 图片三类悬停外围一致 | 按字面仅图表 / 图片加，公式只出源码图标 |
| D4 | 键盘进入折叠媒体块 | **自动展开源码并落光标**（↑/↓ 移入即展开；点源码按钮展开后光标落源码框首行） | 必须点源码图标才能展开 / 落光标 |
| D5 | 点击媒体本体 | **不放大**（只经右上角放大按钮；编辑态点本体不抢编辑/不弹 viewer） | 同阅读态点图片本体也放大 |
| D6 | 收起时机 | **仅 × / 源码卡关闭 / Esc**；失焦不自动收起；展开态会话内保持，切文档 / 退出编辑恢复默认折叠 | 失焦自动收起 |
| D7 | 链接图片 / 徽标范围 | **Markdown 链接包图与徽标链 + 二轮修订扩展 HTML `<a><img>` / `<picture>` / 行内 `RawHtml`**（HTML 表格内图片仍只环 + 放大，不含链接编辑） | 只做 Markdown（原一轮范围，HTML 另开版） |
| D8 | 面板「链接名称」映射 | **写回图片 alt**：`[![alt](img)](url)` 的名称即 alt（也是无障碍名）；应用一步同时更新 alt 与外层 URL，保留链接 title | 名称只读展示（只允许改地址 / 移除 / 打开） |

## 7. 验收方式

> 逐条可执行；验收结果如实记录（passed / failed / skipped / not run，不混用）。详见设计稿 §9。

- [ ] A1 **默认折叠**：进入编辑模式，公式 / Mermaid 源码不显示；三类块渲染与阅读态一比一；
      阅读 / 译文 / 缩略图零变化；空公式 / 非法公式等失败态仍可见错误与源码回退。
- [ ] A2 **公式交互**：悬停块右上角显源码图标（`AngleBrackets`，圆角方型高亮底）；点击在公式下方
      展开源码块、图标变 ×；再点收起；展开时公式位置尺寸不变、下方内容动效让位；源码块头复制点击
      变对号 1.5s、关闭按钮收起；悬停说明气泡出现；亮暗主题一致。
- [ ] A3 **图表交互**：悬停外围现 1px 蓝色发丝焦点环与右上角放大 / 源码两按钮；点源码逻辑同 A2；
      点放大打开全窗 viewer（遮罩 / 1x 适配 / 滚轮与按钮缩放 / 拖动平移 / Esc·遮罩·关闭退出）；
      图表渲染图展开时不动。
- [ ] A4 **图片交互**：悬停焦点环 + 放大 / 源码按钮；源码展开逻辑同 A2/A3；放大按钮接既有图片
      lightbox（本地大图高清补解码仍生效）。
- [ ] A5 **动效与减少动画**：展开 / 收起 0.2s fold 档；中途反向可打断；媒体不动、下方内容滑动；
      设置开「减少动画」时直达终态。
- [ ] A6 **源码编辑闭环**（按 D2 / D4 定稿）：点源码按钮展开后可直接输入并一步撤销；↑/↓ 进入折叠
      媒体块自动展开；关闭 / Esc 移出光标且不丢文档；切文档 / 退出编辑再进入恢复默认折叠；
      图片源码（若可编辑）保存往返一致；复制内容是源码框原文。
- [ ] A7 **气泡与无障碍**：所有新图标按钮 Tab 可达、Enter/Space 激活、tooltip 文案与 aria 名一致；
      按钮命中不落光标 / 不触发拖选。
- [ ] A8 **链接图片 / 徽标面板**：带 `http(s)://` 外层链接的图片块 / 徽标悬停右上角显 `Link` 图标
      （圆角方型高亮底 + 悬停说明气泡）；点击就地弹出锚定浮层「编辑链接」：自上而下标题、链接名称
      输入框（预填该图片 alt）、链接地址输入框（预填该图片外层 URL）、底部右对齐三按钮
      「打开链接 / 移除链接 / 应用链接」；默认光标落在链接地址输入框里、聚焦为蓝色 1px 发丝线；
      打开链接走系统浏览器（仅 http/https/mailto，面板保持）；移除链接清掉外层链接并关闭面板；
      应用链接同时写回名称与地址（一步撤销）并关闭面板；外点 / Esc 取消回焦且不改文档；
      **一排多徽标共用同一段落源码块时**：悬停命中按单个徽标走，只有鼠标所在那个徽标显示 `Link`
      图标；点击后浮层的名称 / 地址是该徽标的，应用 / 移除只改该徽标，同排其它徽标不变；面板打开后
      点另一个徽标的 `Link` 图标切换目标并预填新徽标字段；鼠标离开徽标行图标消失。
- [ ] A9 **门禁与验收**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets
      --locked -- -D warnings`、`cargo test --workspace --locked`、`cargo xtask selfcheck --perf --shots`、
      `bash scripts/check-size`、`bash scripts/check-secrets` 全通过；长文档无性能劣化；亮暗走查；
      所有者实机验收通过并重建安装版。

## 8. 风险与开放问题

| 项 | 类型 | 应对 |
|---|---|---|
| 动效期间每帧 `UiState` 变化触发窗口化骨架重建（完整 `layout` 遍历） | 风险（性能） | 3000 块文档实测动画帧耗；超预算则把 `source_reveal` 从骨架签名拆出，只重排变化块并重算后续 tops（设计稿 §10 备选） |
| 动画中间进度生成多组 `BlockCacheKey` 变体 | 风险（内存） | 动画结束清理中间键或只保留当前进度键；`CACHE_LIMIT` 兜底；长文档连续开关回归 |
| cpui `Painter` 无裁剪 API，源码卡展开不能靠 clip | 风险（视觉） | 核心按进度裁剪卡片高度 + 逐行显现文本（不溢出、不压下方）；动画期间只读、进度到位后才可编辑 |
| 折叠后键盘光标落点（源码块未排版 → 无 spans） | 风险（交互） | 核心 `query::caret` 把折叠媒体块当可停留点并定向到源码 `offset 0`；app 自动展开；补上下导航与边界测试 |
| 放开 `BlockKind::Image` 源码编辑动摇原「独占图片只读」口径 | 风险（回归） | 只放开 `BlockKind::Image` 的源码框编辑（HTML 含图片仍只读）；补保存往返 / 撤销 / 导航回归；D2 由所有者裁定 |
| 图表矢量缩放绘制（字体 / 线宽 / 圆角 / 虚线） | 风险（清晰度） | `paint_vector_asset` 统一乘 scale（含 FontSpec 字号）；1x–3x 实机走查，不达标再评估预光栅化 |
| 悬停命中用上一帧 `laid` / 只认媒体 rect | 风险（手感） | 命中 = 媒体本体 rect ∪ 展开源码卡 rect；悬停进入 / 离开一帧内稳定，展开态按钮 / 焦点环常显不依赖 hover |
| 动画期间缓存键与光标编辑交互（进度未满不可编辑） | 风险 | 源码框仅在 `source_reveal == 1000` 后接收光标 / 选区 / 输入；展开点击先展开动画，完成后落光标 |
| 多徽标共用段落：悬停身份串项 / 面板改错目标 | 风险（交互） | 悬停按块内媒体序号 + 图片锚点 `DocPos` 双键，点击命中携带该图片的 `DocPos`/名称/地址；面板与写回事务只认 `DocPos`，不按块 ID 批量改；补「一排两三个徽标逐个悬停/编辑」Harness 回归 |
| 图片链接写回破坏同排其它徽标或丢失 title | 风险（数据） | 写回只改目标图片 run / 槽的 `marks.link` 与 alt（或 HTML `<a href>`/`<img alt>`），不重写整段源文本；保留既有 link title；引用式链接应用转内联；导出往返 + 一步撤销测试 |
| HTML 表格内图片暂不能编辑链接 | 边界（D7） | 只出环 + 放大；表格 `<img>` 序号已从 HTML 块图片序列排除（`skip_tables`），不出现错误入口 |

## 9. 二轮 / 三轮修订记录（2026-12-25，所有者验收反馈）

1. **统一媒体域**：`typeset::media_card::{register_media, finish_block_chrome}` 为每个媒体出现位置登记
   唯一 `MediaSlot`（种类 / rect / `chrome_rect` / `hit_rect` / `ring_rect` / 按钮 / `zoomable` / source /
   `MediaLink`）；公式、Mermaid、Markdown 独占 / 单图段落 / 徽标、HTML 块 `<img>`/`<picture>`、行内
   `RawHtml` `<a><img>`（run 拆分）、表格内图片全部共用；场景按槽统一发射媒体 chrome 命中 / A11y，
   app `paint_media_chrome` 统一绘制环与按钮（`richtext` 与 `md_base/paint.rs` 在图片之后声明画布）。
2. **悬停瞬态化（不重排）**：`UiState` 顶层新增 `media_hover` / `media_action_hover` / `block_hover` /
   `block_hover_action`，从 `BlockUiState` / `BlockCacheKey` 移除 `hovered` / `hover_action`；代码卡 /
   表格 / 源码卡胶囊改由 `LaidBlock.chrome`（静态 `BlockChrome`）+ `scene/build_chrome.rs::emit_block_chrome`
   按瞬态显隐 / 换色；媒体 chrome 与代码 / 表格悬停均零重排（`cache.last_misses == 0` 回归）。
   `LayoutCache` 整窗缓存命中清 `last_misses` 并回填 `last_hits`/`last_estimated`（`record_window_hit`）。
   主画布 `.track_pointer()` 保证每帧收到 CursorMoved。
3. **焦点环与按钮规格**：1px 像素对齐发丝线（`StrokeStyle::new(1.0)`，坐标取整 + 0.5）；公式 /
   图表环横向取内容列全宽（无水平 pad），图片环外扩 8z；`button_rects` 默认右上内缩 8z，放不下时
   水平 / 垂直居中避免叠到相邻小图；`media_hover_at` 命中顺序 body→buttons→hit_rect；编辑链接「移除
   链接」改为与「打开链接」同底色。
4. **滚动与焦点修复**：移除按下时 `ui.focus(canvas)`；仅动作激活且未打开面板时置 `refocus`；
   `toggle_source` 不再 `follow`；`open_media_zoom(app, scene, block, media_index)` 按槽 rect 找资产
   （递归 `Clip` / `ImageLightbox`），滚轮缩放保持滚动位置。
5. **HTML 图片链接编辑**：`document/image_link.rs` 扩 `(DocPos, index)` 与 `_at` API；新增
   `image_link_html.rs`（原始标签扫描、`skip_tables`、href/alt 写回与实体解码、包裹 / 去 `<a>`）与
   `image_link_runs.rs`（行内 `RawHtml` run 级配对）；`html_bridge` 把块级图片序号写入
   `LayoutBlock.object_anchor`；`HitPayload::ImageLinkEdit` 携带 `index`；相对链接仍不出现入口。
6. **测试**：核心 `phase22_html_media.rs`（行内拆分 run 编辑/移除、`<picture>` 保留 source、裸块
   `<img>` 序号与槽映射）、`m2_code_table.rs::code_hover_chrome_is_ephemeral_and_recolors_in_scene`、
   更新 `phase22_media_blocks.rs`（全宽公式环 / 槽命中）；app `richtext/tests_phase22.rs` 增
   `html_inline_link_panel_edits_html_run_and_removes_link`、`scrolled_media_zoom_keeps_scroll` 与
   `cache.last_misses == 0` 断言；`workspace/reading_base/tests.rs` 阅读页代码 / 表格悬停不重排断言。
7. **三轮修订（2026-12-25，验收反馈）**：
   - 取消点击图片 / 引用图弹出的顶部裸态编辑条：移除 `ImageEdit` 状态、渲染与触发，`inline_edit::open_at`
     仅对行内公式打开锚定浮层（返回 bool；图片分支返回 false 让点击走落光标）；`structure_guard` 反向锁定。
   - 源码卡：删除卡头上端 `code_header_divider` 发丝分隔线；`MediaSlot.content_bottom` 记录媒体视觉框底，
     源码卡顶 = `content_bottom + 8z * progress`（公式 / 图表 = 媒体绘制框底、图片 = 图片本体底）；编辑态独占
     图片当时不排 alt 题注（阅读态保留；八轮已恢复两态同排，见 §14），块高 = `max(media_h, card_y + visible_h)`。
   - 源码框点击激活编辑：`BlockUiState.source_active`（app `ui_state` 按「编辑页聚焦且光标在源码块」置位）为真
     且 `reveal == 1000` 时源码卡边框改 1px `ui_accent` 发丝线（`inside: true` 像素对齐），失焦 / 外部点击恢复
     `code_border`。
   - 三轮曾临时锁定 HTML 图片 / 徽标 / 行内图 / 表格无 source 槽（仅公式 / Mermaid / Markdown 独占图片可展开）；
     四轮按 ArcMD README 逐块案例改写为 HTML 块级 raw + HTML 独占图 `<img>` 标签源码，见 §10。
   - 测试：`phase22_media_blocks.rs::source_card_is_8px_below_media_without_divider_and_uses_accent_when_active`、
     `phase22_source_card.rs::image_source_card_is_8px_below_image_without_caption_and_accents_when_active`、
     `image_block_source_card_is_editable`（蓝环开关断言）；HTML 源码回归见 §10。

## 10. 四轮修订记录（2026-12-25，ArcMD README 逐块案例：Block 1 / Block 2）

所有者改为案例驱动逐块实现：以 `F:\Warehouse\Github\ArcMD\README.md` 为验收样本，先实现前两块（源码第 1、3 行，
第 2 行空行），验收后再续块。

1. **块级源码统一走 HTML 组**：`layout_html_group` 删除编辑态整块替换源码框；编辑态始终按渲染外观，记录
   `BuiltBlock.block_source`（raw + 可编辑性 = `!html_block_has_image(raw)`；纯文本 HTML 可编辑，含图只读）→
   `LaidBlock.block_source`。`finish_block_chrome` 在编辑态为块生成右侧纯图标 `BlockChrome(MediaSourceToggle,
   payload="")`（`visible=false`，`ui.block_hover` 显隐；x = width − 24 − 4z，高块 y = 4z，单行垂直居中）。
2. **源码卡目标互斥**：`BlockUiState.source_media: Option<u32>`（`None` = 块级 raw / 唯一媒体槽；`Some(i)` = 第 i
   媒体槽）；`BlockUiState::{source_open_block, source_open_media}`；`LaidBlock.block_source` 区分 HTML 块级目标与
   普通媒体块默认槽。`finish_block_chrome` 仅展开当前目标的卡：媒体卡基 `MediaSlot.content_bottom`，HTML 块级卡基 =
   块内容底 `height`（均 +8z 动画间距，整列宽）。app `RichEditorState.source_media: HashMap<BlockId, Option<u32>>`
   （收起后保留到关闭动画结束，`media_reveals` retain）；`toggle_source(app, block, target)` 同目标再点收起、
   不同目标切换（块级 raw ↔ `<img>` 标签）；只读目标不移动光标；`source_card_editable` 判定可编辑性。
3. **HTML 独占图片 `<img>` 标签源码**：`LayoutBlock.image_tag`，`html_bridge` 用 `document::html_image_tag(raw, ordinal)`
   提取有效 `<img ...>` 原文（不含外层 `<p>`/`<a>`，`skip_tables` 与语义图序对齐）；`layout_image_row` 增加并行
   `sources` 参数，登记媒体槽时写入只读 `source`（整列宽）；`layout_html_group` 为连续同对齐图片组收集 `image_tag`。
   媒体按钮顺序保持「放大 → 源码」（源码钮在放大旁）；媒体按钮 `MediaSourceToggle` 的 payload 改为槽序号字符串。
4. **悬停与场景**：`query::interactive_kind` 纳入 `BlockKind::HtmlBlock`（块行空白 → `block_hover` → 块级源码钮）；
   `query::media_hover_at` 第 3 步改用 `ring_rect`（不再用与源码卡合并后的 `hit_rect` bounding box），避免 HTML 图片
   源码卡展开后整列卡区吞掉块行悬停（否则无法在卡上显示块级钮切回 raw）；`emit_media_chrome` / `emit_block_chrome` /
   `paint_media_chrome` 按当前目标计算 open 状态、图标与 open/close 标签；删除 app `html_head_at`（点击渲染文本不再
   自动落块首显源码）；HTML 块不进入键盘自动展开（默认折叠保持不变）。
5. **测试**：核心新增 `tests/phase22_html_source.rs`（ArcMD Block 1：默认折叠 / 块级按钮右侧几何 / 场景命中 payload /
   块级完整 raw 只读卡 8px / 图片级 `<img>` 标签卡 / 图标与 a11y 随目标切换 / loaded 图按钮顺序 zoom→source；
   Block 2：默认渲染文本 / 点击渲染文本不落光标 / 展开可编辑 raw 卡 8px / Consecutive 模型映射 + 可点击源码卡）；
   旧 core `m2_containers` / `m4_edit_display` / `phase22_html_media` 按新行为更新（HTML 表格内图无媒体源码，独占图
   保留可编辑）；app 新增 `tests_phase22_html.rs`（Block 1 行悬停 → 块级 raw、图片悬停 → `<img>`、切回与再点收起、
   悬停 `last_misses == 0`；Block 2 默认渲染、点渲染不展开、右侧按钮展开可编辑 raw、输入写回/撤销、Esc 收起移出到
   下一块；GFM 表无源码）；更新 `tests_m2b` / `tests_m3` HTML 段（先展开再点源码卡编辑）与 `tests_phase22`（移除旧
   “HTML 图无源码”测试）。
6. **验证**：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
   `cargo test --workspace --locked --no-fail-fast`（见 CHANGELOG 计数）、`scripts/check-size`、`scripts/check-secrets`；
   待所有者按 ArcMD README Block 1/2 实机验收，未验收不重建安装版。

## 11. 五轮修订记录（2026-12-25，Block 1/2 验收反馈 5 项）

1. **焦点环上缘不裁**（九轮已撤销该顶留，见 §15）：`LayoutCache::layout` 编辑态首块 `running_y = media_card::top_inset(editing, style)`
   （`8z`；阅读态 0）；首块媒体 `ring_rect` 顶部落在画布 y≥0；`selection_toolbar` 首行选区上方可容纳工具条
   （测试改为不遮挡选区断言）。
2. **源码卡自适应 + 首行按钮同行**：`media_card::layout_source_card` 删固定 `28z` 卡头与分隔线；卡高
   `full_h = pad_y * 2 + content_h`（至少 `BTN + RING_PAD*z`）；复制 / 关闭按钮 `btn_y` 与首行垂直居中、
   固定右上角（`close = x + card_w - 4z - BTN`、`copy = close - BTN_GAP - BTN`）；首行正文宽
   `first_line_width = copy_x - 8z - text_x`，后续行满宽；`typeset::wrap::wrap_styled` 增加 `Option<f32>`
   首行宽参数，`typeset::inline::{layout, layout_built}` 透传并按 `\n` 分段只在第一段首行生效。
3. **全页单源码框**：`RichEditorState.source_open: Option<BlockId>`、`source_fading: Option<BlockId>`；
   `blocks::media_reveals` 用全页单 key `motion::fold(ui, "media-source", source_open.is_some())`，reveal 只给
   `source_open.or(source_fading)`；`toggle_source` / `open_media_source_if_folded` 打开时清 `source_fading`、
   `source_media` 只留新块；`close_source` 置 `source_open = None` + `source_fading = Some(block)` 保留渐退，
   reveal 归 0 后清；`focus_reset` / `clear` / `blur()` 一并清空。
4. **只读卡禁光标**：`aimio-editor::source_box::source_context` 对 `html_block_has_image(raw)` 的 `HtmlBlock`
   返回 `None`；`source_card_editable` 移入 `richtext/state.rs` 并 re-export（`ui_state` `source_active` 只在
   可编辑目标置位）；只读卡不写 spans/lines，点击不落光标、键入不改 raw。
5. **卡位公式统一**：`finish_block_chrome` 媒体卡与 HTML 块级卡均 `card_y = height + source_gap(ctx) * progress`
   （当前块内容下边向下 8px；删 `MediaSlot.content_bottom` / `MediaSpec::content_bottom` 与 `source_box` 调用）。
6. **测试**：核心新增 `phase22_media_blocks.rs::source_card_buttons_share_first_line_and_text_wraps_before_them`、
   `phase22_source_card.rs::editing_top_inset_keeps_first_image_focus_ring_unclipped`；app 新增
   `tests_phase22_html.rs::opening_another_block_source_replaces_the_previous_card_only` 与
   `image_block_source_cards_are_read_only_and_reject_caret_entry`；旧 `tests_m1c` 工具栏断言调整。
7. **验证**：fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast`（**1154 通过 0 失败 1 ignored**）/ `check-size` / `check-secrets` 全通过；待所有者复验 5 项反馈，未验收不重建安装版。

## 12. 六轮修订记录（2026-12-25，全局不锁只读 + 悬停胶囊不透明底色）

1. **取消只读锁定，源码卡内可编辑**：编辑页内全部源码卡可编辑——HTML 块级 raw（含含图 / `<table>` 表格块）与 HTML
   独占图 `<img>` 标签源码一并放开；`aimio-editor::source_context` 对 `HtmlBlock` 返回整块 raw，`query::caret::
   {editable_pos, block_is_editable_area}` 放行全部 `HtmlBlock`，`layout_html_group` 块级 `editable=true`，
   `images.rs` 的 HTML `<img>` 标签源码 `editable=true`；app `source_card_editable` 对全部源码类型返回 true。
2. **`<img>` 标签卡映射回整块 raw**：`document::html_image_tag_at(raw, ordinal)` 返回标签文本 + raw 起始字节偏移；
   `LayoutBlock.image_tag_offset` → `layout_image_row` sources `(String, usize)` → `MediaSlot.source_offset`；
   `inline_flat::synthetic_text_at(source, base_offset)` 生成偏移锚点，源码卡排版/命中/编辑持整块 raw 偏移；`blocks::
   toggle_source` 将光标落到目标源码起点（`<img>` 卡 = `source_offset`），输入经 `source_context` 写回整块 raw。
3. **渲染外观不可所见即所得编辑**：编辑态 `layout_html_group` 末尾把 HTML 渲染外观 spans 模型置 `ModelMap::Synthetic`
   （阅读态保持模型映射）；`LaidLine.source_card` 标记源码卡 raw 行；`hit_editable_pos` 对 HtmlBlock 仅接受
   `source_card` 行（渲染文本/表格预览/图片点击不落光标、不改 raw），折叠与展开态一致。
4. **媒体悬停胶囊不透明底色**：`overlay::paint_media_chrome` 按钮底色改 `colors.code_fill`（常态）/ `colors.code_border_hover`
   （悬停）；`media_card::push_block_source_chrome` 的 `fill` / `hover_fill` 同步不透明，防徽标/图片透底导致图标不可见。
5. **测试**：核心新增 `phase22_html_source::html_table_with_images_keeps_preview_non_editable_and_source_card_editable`、
   `phase22_media_blocks::media_hover_button_tokens_are_opaque`；更新 `m2_containers` / `m4_edit_display` /
   `phase22_html_source` / `phase22_html_media`；app 新增 `tests_phase22_html_edit.rs::html_table_with_images_expands_editable_raw_and_writes_back`，
   `tests_phase22_html::html_image_block_sources_are_editable_including_img_tag` 替换旧只读测试。
6. **验证**：fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast`（**1158 通过 0 失败 1 ignored**）/ `check-size` / `check-secrets` 全通过；待所有者复验，未验收不重建安装版。

## 13. 七轮修订记录（2026-12-25，统一链接浮层 + 徽标链接识别）

1. **统一链接浮层（编辑页全局标准）**：点击文字链接 / 图片徽标 / HTML 表格徽标 / 行内 HTML 文本链接，统一弹 `richtext/media_link.rs` 的同一「编辑链接」浮层（链接名称 + 链接地址 + 右对齐 打开链接 / 移除链接 / 应用链接；默认聚焦地址、外点/Esc 取消、一步撤销）。本地相对/锚点链接与网络链接一视同仁：本地相对「打开链接」走 `App::handle_link_click(LinkClick::Link)`（文档/锚点解析），网络仍走 `open_in_browser` 安全协议白名单；旧「仅 `http(s)://` 出 Link 钮、相对链接不出现」限制由本条取代。
2. **编辑目标与命中**：核心新增 `typeset::LinkEditTarget::{Text(DocPos), InlineHtml(DocPos), HtmlText { block, ordinal }}`；`Item::Link.edit` → `HitPayload::Link { edit }`；`Scene` 新增 `HitPayload::ImageLinkOpen { pos, index, name, url }`（编辑态全部带链接图片/徽标槽，含占位图本体）。`inline_query` 按 `Span.link_anchor` / `Span.inline_html_link` / `ModelMap::Consecutive` 生成目标（偏移取链接文字首字符后的 UTF-8 字符边界，避免跨 block 字符边界/相邻 run 撞界）。`InlineNode::Link.{anchor, raw_html}` 经 `inline_flat` 展平传入 `Span`，`LayoutBlock::to_semantic` 剥离布局编辑元字段保持语义归一（`semantic_normalize` 全绿）。
3. **点击消费与右键兼容**：`richtext/hits.rs::{hit_link_target, link_cursor, handle_link_click}` 由主画布 `input.rs` 的 `canvas.clicked()` / hover cursor 调用（不在文字/图片上盖透明 overlay，右键菜单与文本选区不再被遮挡）；`blocks::point_on_action` 纳入 `ImageLinkOpen`、带 `edit` 的 `Link` 与 `ImageLinkEdit`（点击不落光标不拖选）；`Action`（放大/源码/语言等）按钮优先，胶囊 Link 钮覆盖区与图片本体结果一致；`ImageLinkEdit` 按钮仍由 `hits::render_hits` overlay 渲染。`Ctrl+K` 顶部条保留且 `open_link_shortcut` 在链接浮层打开时仍可切换顶部条（`links::open_panel` 清 `image_link_edit`）。
4. **徽标链接识别修复**：`media_card::network_url` → `linked_url`（非空 `LinkTarget::Url` 全识别：本地相对/绝对、网络、锚点）；`layout_paragraph` 与 `blocks_table` 把 `FlatInline.link` 合并回 `ImageNode.link`（混合段落 / Markdown 表格徽标）；HTML 表格图接入整块 raw 全图序——`html_bridge::html_table_to_layout` 分配 `LayoutCell.image_ordinals`，`image_link_html::{images/info/edit/image_tag_at}` 不再 `skip_tables`（全 `<img>` 顺序），`blocks_table` 为表格单元格图传 `(DocPos, ordinal)` 锚点，`layout_image_row` 产出 `MediaLink`；`image_link_context_at/set_image_link_at/remove_image_link_at` HTML 分支改 `skip_tables=false`，`object_run_at` 边界改 `< end`；HTML 表格徽标现可点弹浮层并写回/移除外层 `<a>`。
5. **HTML 文本链接事务**：`document/html_text_link.rs` 新增 `html_text_link_context` / `set_html_text_link` / `remove_html_text_link`（`HtmlBlock.raw` 按出现顺序扫描带 href 的 `<a>`，无 href 的 `<a>` 参与嵌套配对；ordinal 含空文本 `<a>` 占位；读取名称/href/title，改写 href 与纯文本内文或移除 `<a>` 保留文字与邻居）；`inline_html_link_context` / `set_inline_html_link` / `remove_inline_html_link`（行内 RawHtml `<a href>` 包裹 Markdown 文本：`image_link_runs` 扫描 RawHtml run 配对开/闭 `<a>`，改 href / 替换单一纯文本 run 名称 / 移除标签；`image_link_html::anchor_attrs` 解码 href/title）。`RichEditor` 包装为一步撤销；`document/mod.rs` 导出。
6. **面板泛化与测试**：`media_link::ImageLinkEdit.target: LinkPanelTarget::{Image, Text, InlineHtml, HtmlText}`，`open/open_text/open_inline_html/open_html_text` 与 `apply_edit/remove_edit` 按目标分发到 `set/remove_image_link_at`、`select_caret + apply_link`、`set/remove_inline_html_link`、`set/remove_html_text_link`。核心新增 `tests/phase22_links.rs` 6 条（第 3 块 4 链接本地/网络编辑目标与写回、徽标本地/网络/Markdown/表格识别与写回移除、混合段落本地徽标、`<sub>` 行内 HTML 链接写回/移除、表格正文链接 ordinal 含空文本 `<a>`、场景命中与 Smart）；app 新增 `richtext/tests_phase22_links.rs` 4 条（第 3 块点击弹同一浮层并改写/移除、徽标与表格链接点击写回、`<sub>` 行内 HTML 链接改名/移除、普通文本点击仍落光标）；`phase22_html_media::inline_html_bare_image_...` 本地徽标断言更新；`structure_guard` 随 `hits.rs` 拆分调整（`blocks::render_hits` → `hits::render_hits`、新增 `hits.rs` 守卫），`block` 结构守卫结构不变。
7. **验证**：fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast`（**1168 通过 0 失败 1 ignored**）/ `check-size` / `check-secrets` 全通过；设计稿保持 500 行；待所有者复验，未验收不重建安装版。七轮已验收（2026-12-25）并重建安装版 `dist\aimio-md-0.1.0-setup.exe` 8,348,399 B。

## 14. 八轮修订记录（2026-12-25，编辑态独占图片恢复 alt 题注）

1. **问题**：所有者截图对比 ArcMD README 预览页与编辑页——第 15 行 `[![Listed on Awesome MyGo](https://awesomemygo.dev/badge.svg)](https://awesomemygo.dev/apps/arcmd)` 徽标下方在预览页显示 alt 题注 "Listed on Awesome MyGo"，切到编辑页后消失（质疑编辑页自造基座）。
2. **根因**：三轮为实现「源码卡距图片本体 8px」，在编辑态独占图片 `typeset/source_box.rs::layout_image_editing` 调 `layout_image_block(..., show_caption=false)`，而阅读态 `layout.rs` 传 `true`；两态排版分叉导致 alt 题注只在阅读态出现。六轮已定「渲染外观不另造一套」的口径，本处属遗留分叉。
3. **修复**：`layout_image_editing` 改传 `show_caption=true`，编辑态独占图片（Markdown 独占图、链接包图徽标、HTML 独占图块）与阅读态同排 alt 题注；媒体槽 / 焦点环仍围绕图片本体（`MediaSpec.rect` = 图片 rect），题注计入块内容高，源码卡沿用五轮统一卡位公式在块内容（含题注）下 8px（`height + 8z * progress`），不再追求「距图片本体 8px」而隐藏题注。
4. **测试**：`m4_edit_display::image_stays_preview_and_html_frontmatter_sources_in_editing` 改断言编辑态保留 `Alt text` 题注且块高与阅读一致；`phase22_source_card.rs` 测试更名 `image_source_card_sits_8px_below_caption_and_accents_when_active`（题注存在、源码卡顶 = 折叠块高 + 8、位于图片与源码卡之间、题注在图片下）；新增 `linked_badge_caption_shows_in_editing_like_reading`（链接包图徽标两态同排题注、块高一致、媒体槽仍带链接）。
5. **验证**：fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast`（**1169 通过 0 失败 1 ignored**）/ `check-size` / `check-secrets` 全通过；设计稿 484 行；待所有者复验，验收前不重建安装版。

## 15. 九轮修订记录（2026-12-25，两页同坐标 + 默认对齐跟随文档）

1. **编辑页不再整体下移（P-062）**：所有者反馈预览 / 编辑切换高度不一致——五轮为避免首块焦点环被裁，在 `LayoutCache::layout` 给编辑态 `running_y` 加 `top_inset = 8z`（阅读态 0）。实际焦点环上溢在共用 `page.top = 48px` 内且 cpui 画布不裁剪自身矩形（P-015），顶留多余。修复：删除 `media_card::top_inset` 与 `cache.rs` 的编辑态顶留，两态 `running_y` 都从 0 起，共用 `tops`/`total_height`；`phase22_source_card::editing_top_inset_keeps_first_image_focus_ring_unclipped` 改为 `editing_and_reading_share_same_top_without_ring_inset`（两态顶为 0、总高相等、`ring_rect.y < 0` 仍可外溢）。
2. **图片 / 徽标默认对齐跟随文档（P-063）**：所有者反馈无 align 文档（`F:\Warehouse\Github\gpui-kit\README.md` 第 9 行徽标）徽标被统一居中；根因是 `layout_flow.rs` 段落图片流 `flow_align`、`layout_html_group` 连续 HTML 图片组、`layout.rs` / `source_box.rs` 独占 `ImageBlock` 共五处 `unwrap_or(Align::Center)` 覆盖了文档默认 `env.align`（Left）。修复：全部改 `block.align.unwrap_or(env.align)`（段落图片流直接用已算出的 `align`）；`layout_image_block` 的 alt 题注也跟随 `align` 不再硬编码居中；显式 `<div align="center">` / `<p align="center">` / `<center>` 继承仍居中且闭合后不泄漏。
3. **测试**：新增 `tests/phase22_align.rs` 4 条（无 align 文档：段落徽标行 / 独占徽标 / HTML 徽标行左对齐；`<div align=center>` 居中；`<p align=center>` 居中且不泄漏到后续 Markdown；**统一基座守卫** `editing_and_reading_share_block_heights_for_baseline_blocks`：段落/标题/列表/引用/代码/GFM 表格（含空行）/HTML 块/公式/Mermaid/HTML 图/独占图/链接包图徽标/callout/任务/脚注定义逐块断言编辑态与阅读态 `height`、`top`、`total_height` 一致）；`m3_image_pipeline::paragraph_mixed_images_share_single_wrapping_flow` 的段落图片流居中断言改为左对齐；`phase22_source_card` 两条题注/顶留测试同步。
4. **记坑**：`.agents/pitfalls/P-062-editing-reading-must-share-layout-coordinates.md`（含守卫测试）、`P-063-default-alignment-follows-document-not-hardcoded-center.md`。
5. **统一基座边界复查**：确认八轮 `layout_image_editing` 覆盖 `show_caption=false` 与九轮编辑态 `top_inset` 是两处编辑页专用破口，均已收敛；其余 `editing` 分支只加命中区/模型映射（callout 标题、代码语言胶囊、空段/空单元格零宽锚点、`keep_trailing`）或走同一阅读媒体函数；`show_markup` 默认关，开启后仅光标所在元素 Smart 显示标记（既有编辑功能）。
6. **验证**：fmt / clippy `-D warnings` / `cargo test --workspace --locked --no-fail-fast`（**1173 通过 0 失败 1 ignored**）/ `check-size` / `check-secrets` 全通过；设计稿保持在 500 行内；待所有者复验，验收前不重建安装版。

## 16. 十轮修订记录（2026-12-25，移除链接浮层 + Ctrl 点击/气泡 + 行内徽标源码卡）

1. **移除链接浮层（P-064）**：所有者反馈文字链接 → 徽标 → 图片反复点击时浮层乱跳/不显示、光标滞留在旧文字链接（多目标浮层全窗遮罩只认胶囊 `ImageLinkEdit`、主画布 `handle_input` 在浮层打开时 early-return、外点取消 `refocus` 旧光标、七轮 `handle_link_click` 主动 `select_caret`）。确认难治后按要求整体去掉：删除 `richtext/media_link.rs`、`RichEditorState.image_link_edit`、胶囊 `Link` 按钮（`media_card` 不再 push `MediaLinkEdit`）、`hits.rs` 的 `ImageLinkEdit` 渲染与 `pending_link`；`blocks::point_on_action` 只保留 `Action`（链接文字/图片普通点击照常落光标、拖选、双击选词）；`HitPayload::ImageLinkOpen`/`Link.url` 保留供新交互。
2. **新链接交互**：`hits::{hit_link_target, link_cursor, open_link_at, render_link_hint}`——普通点击链接文字/图片/徽标直接编辑不弹面板；悬停链接文字或带链接图片/徽标显示气泡（链接地址 13px 单行截断 + 小字 `richtext-link-ctrl-hint`「按住 Ctrl 键可点击进入链接的地址」，锚定链接下方 8px，放不下翻上方，clamp 窗口，无响应不挡点击）；按住 Ctrl/Command（`ui.input().command`）悬停变 `Pointer`、按下不落光标，Ctrl+点击打开链接（`http(s)/mailto` 走 `open_in_browser` 白名单，本地相对/`#anchor` 走 `handle_link_click(LinkClick::Link)`，不支持协议静默消费）；`Ctrl+K`/右键顶部条继续编辑文字链接；`input.rs` `ctrl_on_link` 跳过按下落光标，`opened_link` 跳过普通点击处理；`render_link_hint` 在 `handle_input` 后每帧调用。
3. **行内徽标 / 图片源码卡**：新增 `typeset/source_scan.rs::markdown_image_sources`（扫描段落原文的 Markdown 图片、链接包图 `[![alt](src)](url)`、引用式、行内 HTML `<a><img></a>`/`<img>` 片段，跳过 code span）；`images::RowSource { text, offset, editable }` 取代 `(String, usize)`；`layout_paragraph` 用 `LayoutBlock.source` 原文扫描给每图只读源码（`editable=false`，不进源码框 spans、不可落光标），`layout_html_group` 的 `<img>` 标签源保持 `editable=true`（映射整块 raw 可编辑）；`blocks::{is_source_fold_block, media_reveals}` 放行 `Paragraph`/`Table` 以允许行内槽折叠；`toggle_source` 对只读槽不 `select_caret`。同段多徽标共用块下卡位（`height + 8z * progress`）与 `source_media = Some(index)`：切徽标只换源码内容、位置与块高不变，同目标再点收起。仅 `MediaSourceToggle` 源码按钮随悬停显示（`Slot.link` 仍在但不再出 `Link` 按钮）。行内源码编辑（原文子串写回）与表格内图片源码卡留后续。
4. **i18n**：`editor.ftl` 中英新增 `richtext-link-ctrl-hint`（`按住 Ctrl 键可点击进入链接的地址` / `Hold Ctrl and click to open the link address`）；旧 `richtext-media-link-*` 保留未用。
5. **测试**：核心新增 `tests/phase22_badge_sources.rs` 2 条（两 Markdown 徽标 + 行内 HTML 徽标源码原文/只读/源码按钮/同段卡位与内容切换；HTML 块 `<img>` 标签仍可编辑）、`source_scan` 单测 1 条；`phase22_media_blocks` 徽标测试改为无胶囊按钮 + 整块 `ImageLinkOpen`；app `tests_phase22_links.rs` 重写 3 条（悬停气泡 + 普通点击编辑 + `Ctrl+K` 顶部条 + 普通点击徽标不跳转 + Ctrl+点击本地徽标打开目标文档；徽标源码按钮/共用卡位/按槽切换/再点收起；普通文本点击落光标），删除 `tests_phase22.rs` 两条旧浮层胶囊测试；全量 **1173 通过 0 失败 1 ignored**。
6. **记坑**：`.agents/pitfalls/P-064-multi-target-link-popover-conflicts-removed.md`。验证：fmt / clippy `-D warnings` / 全量测试 / `check-size` / `check-secrets` 全通过；设计稿 438 行；待所有者复验八~十轮，未重建安装版。

## 17. 十一轮修订记录（2026-12-25，编辑页 Ctrl+点击：本地 md 新窗口 / 其它本地文件系统默认程序）

1. **链接打开分类（后端纯逻辑）**：`aimio-workspace::links::open_target(raw, current_document: Option<&Path>) -> OpenTarget`——`Url`（`http(s)/mailto` 白名单）/ `Anchor`（同文档 `#slug`）/ `Document { path, anchor }`（存在的相对 Markdown）/ `LocalFile(path)`（存在的其它本地文件，如 PDF、图片）/ `Ignored`（空、其它协议 `javascript:`/`file:`、指向不存在文件、无当前文档路径时的本地链接、绝对盘符路径）。相对路径解析复用 `resolve_link` 与 `percent_decode`；本地文件仅 `is_file()` 且非 Markdown 才返回 `LocalFile`。现有 `resolve_link` 行为与测试不变。
2. **系统默认程序打开**：`workspace/reading_base/action.rs::open_in_default_app(path)`——Windows 直接 `extern "system"` 调 `shell32::ShellExecuteW(null, "open", path, null, null, SW_SHOWNORMAL)`（不经 shell，无命令注入；不新增依赖）；macOS `open <path>`、Linux `xdg-open <path>`；`reading_base` 重导出；`open_in_browser` 白名单不变。
3. **编辑页 Ctrl/Command+点击**（`richtext/hits.rs::open_link_at`）：`open_target` 结果分派——`Url` → `open_in_browser`；`Anchor` → `handle_link_click(LinkClick::Link("#anchor"))`（当前窗口跳锚点）；`Document { path, anchor }` → `app.doc_windows.queue(path, anchor)`（新窗口，不改当前窗口文档/光标）；`LocalFile(path)` → `open_in_default_app`；`Ignored` → 静默消费点击。悬停气泡 / 悬停变手型判定仍按 `HitPayload::Link.url` / `ImageLinkOpen.url`（文案「按住 Ctrl 键可点击进入链接的地址」保持）。
4. **多窗口独立会话（新模块 `crates/aimio-app/src/doc_windows.rs`）**：`DocWindows { next_id, pending: Vec<PendingDoc>, sessions: HashMap<Window, Box<App>> }`；`drain` 在主窗口 `ui_frame` 末尾兑现队列——`ui.open_window(Window::named(("doc", id)), Options::new(标题).size(...).min_size(...).centered().decorations(false).app_id("Aimio-MD").icon(...))`（独立窗口，非 `parent`，尺寸/最小尺寸复用 `boot` 常量）+ 子会话 `App::new(None, mock, config.clone(), None, None, provider.clone())`：`config_file=None`（子窗口不写配置，避免与主窗口并发覆盖；`remember_document`/`save_config` 自动 no-op）、`startup_done=true`（跳过启动维护/规范写回/未配置提示）、`open_document(path)` 后 `layout=Preview`、`pending_anchor=anchor`、`offscreen_unlock=true`（文档解析就绪后 `poll_offscreen_unlock` → `toggle_lock()` 进入所见即所得编辑页，与来源编辑页一致）、`provider` Arc 共享。`App::ui` 入口按 `ui.window()` 分派：非 `Window::MAIN` 且命中 `sessions` → 子会话 `ui_frame(ui)` 并 return；主窗口走原 `ui_frame` 后在末尾 `drain`。`App::update` 增加 `doc_windows.retain(app.windows())` 回收已关闭窗口会话（保留原「最后窗口关闭即退出」）。`close_requested(window)` 按窗口分派 `handle_close_request`（子窗口脏 → 复用 `unsaved_dialog`，确认后 `ui.request_close()` 只关当前窗口；无脏 → 落盘缓存后放行）。
5. **边界**：主窗口关闭后若仍有子窗口，单实例 IPC（双击/文件关联转交）仍落在主 App 且 `focus_window(MAIN)` 不会显示已关闭主窗口（保留现状，记边界）；子窗口不参与主窗口「最近打开」/配置持久化与设置即时同步；同一文件重复 Ctrl+点击每次开新窗口（无按路径去重）；阅读页普通点击仍同窗口打开 Markdown（本轮仅编辑页 Ctrl+点击）；子窗口转场快照 `custom_area` 的 `App::paint` 仍取主 App 状态（子窗口导航转场不绘制快照，不影响文档渲染）。
6. **测试**：`aimio-workspace::links` 单测覆盖 `open_target` 全部类别（http/https/mailto、其它协议忽略、锚点、md 含 anchor、PDF/图片本地文件、不存在忽略、无当前文档路径忽略）；app `tests_phase22_links.rs` 新测试——编辑页 Ctrl+点击本地 `target.md#intro` 后主窗口 `document_path`/`editor`/`source` 保持不变、`doc_windows.sessions` 出现 1 个独立会话（`layout=Preview`、`offscreen_unlock=true`、`pending_anchor=Some("intro")`、`document_path=target.md`），把该子会话交给 `Harness::with` 驱动直到 `is_editing_page()` 且内容为 `Target doc`，证明新窗口独立进入编辑页。
7. 验证：fmt / clippy `-D warnings` / 全量测试 **1175 通过 0 失败 1 ignored** / `check-size` / `check-secrets` 全通过；文档（设计稿 §1/§7、方案 §17、roadmap、checklist C02、CHANGELOG、CONTEXT、P-065）同步；八~十一轮已由所有者实机验收通过（2026-12-25）并重建安装版 `dist\aimio-md-0.1.0-setup.exe` 8,321,305 B。

## 17b. 审计 36 修复记录（2026-12-26，Q-217 全量修复）

1. **多窗口会话（Must 2）**：`DocWindows.sessions` 只挂根 `App`，跨会话共享 `DocWindowQueue`（`Arc<Mutex<{next_id, pending}>>`）由根 `drain` 分配全局唯一 id；`App::ui` 分派命中后走 `ui_inner`（不重入 trait `ui`）；子会话构造先注入共享队列与 `ui.waker()`；`paint_window` 让 `paint_layer::plans_for` 按窗口取 `paint_plans`；`single_instance::incoming_route` 在主窗口关闭后把外部打开路由到存活子窗口。子窗口再 Ctrl+点击不再串会话，关窗按真实会话检查脏状态。
2. **本地文件链接收紧（Must 6）**：`aimio-workspace::links::resolve_local_file` 限定目标在文档目录内（canonicalize 前缀校验）且扩展名属于安全白名单（pdf / 图片 / 纯文本等）；可执行、脚本、快捷方式（exe/bat/cmd/ps1/vbs/js/lnk/msi/scr 等）与 `..`/UNC/绝对路径/百分号逃逸一律 `Ignored`；`open_in_default_app` 只消费 `open_target` 放行的 `LocalFile`。
3. **导出覆盖保护（Must 5）**：`aimio-translate::export::{is_source_target, export_is_expected}` 改统一路径判定（精确 → `normalized_path_text` → 两侧 `canonicalize`），`../` 与大小写别名不能绕过原文保护。
4. **排版/编辑正确性（Must 1/4、Should 7/9~13）**：`source_scan` 字节域比较防 UTF-8 切片 panic、跳注释/行内公式并线性扫描；`SourcePiece/Span.raw_len` 映射 HTML 实体保持 raw 完整；HTML 扫描器与语义层同忽略规则；`move_block_to` 去重复段且原位不改选区；宽表横滚平移媒体槽与滚动区 chrome；表格多图换行与列宽合计；空渲染 HTML 块占位与源码入口。
5. **状态/路径/清理（Should 8/14~20、Nice）**：路径归一统一（`normalized_path_text` + app `path_norm`）；`forget_dir_cache_under` 清 `sidebar_loaded`/`expanded`；只读源码卡收起不弹光标；子窗口 waker；远程图帧末收割与离页清 watch；`Document::Loaded` 才解锁；SSE 实际消费计数；`gallery::same_path` 不再把两缺失路径判等；`suppress_sidebar_sync` 早退清理；删休眠链接写回 API/死菜单；源码卡静态缓存；`bg_pool` 共享 4 worker；`DirNode.dir_mtime_nanos` 与失败读不持久化；慢盘骨架；异常线程清在途；越界 `source_media` 清理；选中链接可移除；子窗口转场位图层。
6. **测试 / 验收**：全量 **1222 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / check-size / check-secrets 通过（明细见 CHANGELOG Q-217 与调研 36）。所有者 2026-12-26 实机验收通过；安装版已重建（0.1.0 未升）。

## 18. 十二轮修订记录（2026-12-25，图片 / 徽标蓝色焦点环贴合媒体本体）

1. **问题**：所有者反馈图片的蓝色焦点环比图片大出一圈（外扩 8z），视觉难看，要求环跟着图片大小走。根因是二轮为统一媒体域，`typeset/media_card.rs::register_media` 对非公式/图表媒体 `ring_rect = chrome_rect` 四边外扩 `RING_PAD * z`（8z），且 `ring_radius = max(spec.radius, 8z)`；图片槽 `chrome_rect == rect`（图片本体）本可直接贴合。
2. **改动**：`register_media` 把图片 / 徽标 / 表格图槽的 `ring_rect` 改为 `spec.chrome_rect`（不加减 pad）；`ring_radius` 改为 `spec.radius`（图片 = 图片自身圆角 `image_corner_radius`，小徽标圆角随短边缩放；公式 / 图表 `spec.radius = 8z` 与原一致）；删除不再使用的 `RING_RADIUS` 常量。公式 / 图表 `ring_rect`（横向内容列全宽、上下外扩 8z）与按钮组 `button_rects(chrome_rect, …, RING_PAD * z)` 位置均不变。`hit_rect` = `rect ∪ ring_rect ∪ buttons` 随之收紧为图片本体 ∪ 按钮；`media_hover_at` 第 3 步（`ring_rect.contains`）对图片不再有外扩容差（悬停更精确，不会因图片外 8px 空白出环），源码卡展开态环仍贴合图片本体。
3. **测试**：`phase22_source_card::editing_and_reading_share_same_top_without_ring_inset` 改断言独占图片 `ring_rect == rect`（x/y/宽/高）、`ring_rect.y >= 0` 不再上溢、`ring_radius == Item::Image.radius`；`phase22_badge_sources::paragraph_badges_have_read_only_sources_and_shared_switchable_card` 加行内两徽标槽 `ring_rect == rect` 且圆角跟随徽标圆角；`phase22_media_blocks` 公式槽断言（环横向 = 400 列宽、上下 8z）不变且通过；全量 **1175 通过 0 失败 1 ignored**。
4. **文档**：设计稿 §1/§4/§9/§10、方案 §18、roadmap、checklist D09、CHANGELOG、CONTEXT 同步。待所有者复验十二轮，验收后再重建安装版；未重建前 `dist` 仍为十一轮验收包。

## 19. 十三轮修订记录（2026-12-25，公式 / 图表焦点环上下外扩 8z → 4z）

1. **问题**：所有者反馈公式 / 图表焦点环上下外扩 8z 太大，环下边正好与展开的源码卡上边（内容底 + 8z）重叠，两条 1px 边叠在一起视觉变粗；要求上下外扩 4（即 4z），正好与源码框留 4 间距。
2. **改动**：`typeset/media_card.rs` 新增 `FORMULA_RING_PAD = 4.0`（z 尺度）；`register_media` 对 `MediaKind::Math | MediaKind::Mermaid` 的 `ring_rect` 上下 pad 由 `RING_PAD * z`（8z）改为 `FORMULA_RING_PAD * z`（4z）：横向仍贴合内容列全宽、环底 = 内容底 + 4z、环顶 = 内容顶 - 4z；环圆角仍 `spec.radius`（8z）。`RING_PAD = 8.0` 继续用于按钮组内缩 `button_rects(..., RING_PAD * z)` 与源码卡最小高 `BTN + RING_PAD * z`，不动；图片 / 徽标环（十二轮）仍贴合本体；源码卡位置 `source_gap = CARD_GAP * z`（8z）不变 → 环底与卡顶留 4z 缝。`media_hover_at` 第 3 步对公式 / 图表的上下容差随之从 8z 变 4z。
3. **测试**：`phase22_media_blocks` 公式槽断言加 `ring_rect.y = chrome_rect.y - 4`、`ring_rect.height = chrome_rect.height + 8`；`source_card_is_8px_below_media_without_divider_and_uses_accent_when_active` 断言 `ring_bottom = math_bottom + 4` 且 `border.y - ring_bottom = 4`（不重叠）。全量 **1175 通过 0 失败 1 ignored**。
4. **文档**：设计稿 §1/§3/§9/§10、方案 §19、roadmap、checklist D06/D07、CHANGELOG、CONTEXT 同步；待所有者复验十二~十三轮，验收后再重建安装版（`dist` 仍为十一轮包 8,321,305 B）。

## 20. 十四轮修订记录（2026-12-25，展开源码框内源码加语法高亮）

1. **需求**：所有者要求「展开的源码框里的源码要加上源码语法高亮」——覆盖全部可展开源码卡：公式（LaTeX）、Mermaid 图、Markdown 独占图片 `![alt](url)` / 行内徽标只读源码、HTML 块级 raw、HTML `<img>` 标签 / 行内 `<a><img>` 标签源码。
2. **语言表补齐**：`render/highlight/lang` 原本只有 Python/Rust/TS/JS/Go/C/C++/Java/Shell/TOML/YAML/JSON/HTML/CSS/SQL/Markdown（无 Mermaid、无 LaTeX）。新增 `MERMAID`（关键字 graph/flowchart/sequenceDiagram/classDiagram/subgraph/end/participant/note/loop/alt/classDef/style/click/direction…、方向 builtin TB/TD/BT/RL/LR、`%%` 行注释）与 `LATEX`（`%` 行注释、`\cmd` 命令）；`Language` 新增 `backslash_commands: bool`（BASE=false；`lexer/more1.rs::token` 遇 `\` 扫描字母命令推 `Keyword`，`\%`/`\\`/`\,` 等转义成对跳过防 `\%` 误判注释）；`ALL` 末尾追加两者（保持既有 `fence_language` u8 索引不变）、`FENCE_ALIASES` 加 `mmd → mermaid`（`tex`/`ltx` 由 extensions 命中），未知语言仍回退纯文本。
3. **带色合成原子**：`typeset/inline_flat.rs::FlatInline` 新增 `color: Option<Color>`（普通文本原子恒 None）；新增 `synthetic_highlighted_at(text, offset, language, syntax, base)`：`highlight_source` 按行 token 切片段，`TokenKind::Text` 与间隙用 `colors.code_text`，其余 `syntax.of(kind)`，每片段 `SourcePiece { len, offset: Some(offset + 字节位置) }` 保持模型偏移连续，行末连同换行并入基础色原子（空行保留换行）；`typeset/inline_spans.rs::text_atom_style` 在 kbd > link > code 之后、base_color 之前用 `atom.color` 覆盖颜色。
4. **源码卡接入**：`media_card.rs::layout_source_card` 新增 `language: Option<&'static Language>` 参数，内部改用 `synthetic_highlighted_at(..., &colors.syntax, colors.code_text)`；`source_language(kind, source)` 判定：公式 → `latex`、Mermaid → `mermaid`、图片槽源码 trim 开头 `<` → `html`（`<img>` / 行内 `<a><img>`）否则 `markdown`（`![alt](url)` / 徽标源码）；HTML 块级 raw（`block_source`）固定 `html`。颜色随 `DocumentColors.syntax` 亮/暗主题；高亮只改 `Item::Text` 颜色，`temp.text`/spans/leaves/模型偏移/源码编辑、选区、撤销、写回全部不变。
5. **测试**：新增 `phase22_media_blocks::source_cards_highlight_syntax_with_theme_colors`（公式 `\frac` = keyword 色、`% note` = comment 色且原文完整；Mermaid `graph` = keyword 色、`%% note` = comment 色；HTML 块 raw 含 `<div` 且出现非 `code_text` 语法色）；`phase22_source_card` 展开态断言 Markdown 图片源码卡出现非 `code_text` 语法色；`render::highlight::common_languages_produce_tokens` 更新为断言 Mermaid/LaTeX 词法、`\%` 转义不成注释、未知语言仍 `None`。全量 **1176 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / `check-size` / `check-secrets` 通过。
6. **文档**：设计稿 §1/§2/§6.3/§9/§10、方案 §20、roadmap、checklist D06/D07/D08/D09/D14、CHANGELOG、CONTEXT、`crates/aimio-markdown/README.md` 同步；待所有者复验十二~十四轮，验收后再重建安装版（`dist` 仍为十一轮包 8,321,305 B）。

## 21. 十五轮修订记录（2026-12-25，公式 / 图表焦点环上下外扩 4z → 2z）

1. **调整**：所有者要求公式 / 图表环再改小到 2。`typeset/media_card.rs` 的 `FORMULA_RING_PAD` 由 `4.0` 改为 `2.0`（z 尺度）；公式 / 图表 `ring_rect` 上下各外扩 2z（环顶 = 内容顶 - 2z、环底 = 内容底 + 2z），横向仍内容列全宽、圆角仍 8z；源码卡顶仍内容底 + 8z → 环底与卡顶留 6z 缝不叠边；图片 / 徽标环（十二轮）仍贴合本体；按钮组 / 源码卡最小高仍用 `RING_PAD = 8.0`；`media_hover_at` 第 3 步对公式 / 图表上下容差随之 2z。
2. **测试**：`phase22_media_blocks` 公式槽断言改 `ring_rect.y = chrome_rect.y - 2`、`ring_rect.height = chrome_rect.height + 4`；源码卡测试改 `ring_bottom = math_bottom + 2` 且 `border.y - ring_bottom = 6`；全量仍 **1176 通过 0 失败 1 ignored**。
3. **文档**：设计稿 §1/§3/§9/§10、方案 §21、roadmap、checklist D06/D07、CHANGELOG、CONTEXT 同步；待所有者复验十二~十五轮，验收后再重建安装版（`dist` 仍为十一轮包 8,321,305 B）。

## 22. 十六轮修订记录（2026-12-25，表外操作列 + HTML 表格图片源码与文字原地编辑）

1. **需求**：所有者给出完整 Kestray 条款 HTML `<table>`（`<td width=76>` 小头像 `<a><img>` + 第二列 `<strong>...<a>Kestray</a></strong><br>... 徽标 <a><img>`）并要求：① 最外层表格右上角的复制按钮与源码按钮移到表格右边以外，复制按钮去掉文字，图标与源码上下排列在表格右上边外；② 表格内的徽标和小头像图片加源码按钮，表格内文字需可编辑（内部多层嵌套链接/图片/徽标/文字要梳理好）；③ 表外复制按钮适用所有表格（常规表格与阅读页表格），表格内放复制按钮会和表头/标题重叠，必须移出表外。
2. **表格复制图标外移（核心 `typeset/blocks_table.rs` + `media_card.rs`）**：`TableCopy` 由表内右上文字胶囊改为 24×24 纯图标 `BlockChrome`（`text` 空，底 `code_fill` / 悬停 `code_border_hover` / 图标 `code_header_ink`，`copied` 期 `Check` + `code_copied_fill/ink`），位置 `x = origin_x + min(total, width) + 4z`、`y = origin_y`（表右上边外，GFM/HTML 与编辑/阅读同一路径；payload TSV 不变）。`push_block_source_chrome` 若发现本块已有 `TableCopy`，把 HTML 块级源码钮放在其正下方同列（`x = copy.x`, `y = copy.y + 24 + 4z`）；非表格 HTML 块仍在内容列右缘。`query::interactive_block_at_inner` 放宽到 `width.max(chrome 最右缘)` 且识别 chrome 命中（含低于短块高度的堆叠源码钮），阅读态 `interactive_block_at` 对带 chrome 的 HTML 表格（表外复制）也返回块，使阅读页 HTML 表悬停显复制图标并可点击；`blocks_table::table_tsv` 迁入 `typeset/table.rs::tsv` 保持单文件 ≤600 行。
3. **HTML 表格图片源码卡**：`semantic::source::LayoutCell` 新增 `image_tags: Vec<Option<(String, usize)>>`（`html_bridge::html_table_to_layout(raw, ...)` 用 `document::html_image_tag_at(raw, ordinal)` 取 raw `<img ...>` 标签与起始偏移）；`blocks_table::layout_table` 将其转为 `RowSource { text, offset, editable: true }` 传给 `layout_image_row`，并将槽的 `source_x/source_width` 改为表 `origin_x/width`（源码卡整表宽落在表下，不挤在 76px 窄列里折行）。槽按钮 = 放大（就绪）/源码；源码卡 HTML 高亮、可编辑映射整块 raw 标签偏移（`toggle_source` 光标落 tag 起点）。
4. **HTML 表格单元格文字原地编辑**：`semantic/html/parse.rs` 的 `Node::Text` 改为 `TextNode { text, source }`，`decode_text(raw, base)` 解码实体时记录逐段 raw 偏移（实体独立段）；`tree::Piece` 新增 `source: Vec<SourcePiece>`，`push_text` 空白折叠时逐字保留 raw 偏移（分隔空格合成 = `None`），`flush_runs` 裁尾同步裁源片段。`html_bridge::html_table_to_layout` 把 HTML 表单元格 `path` 由 `PlacePath::Cell` 改为 `PlacePath::Text`、`inlines` 改用 `table_pieces_to_sourced`（保留每 Piece 源片段，链接包 `Children`）；`layout_table` 给单元格 `push_inline` 后的 `LaidLine` 标 `html_table: true`（`LaidLine` 新增字段；HTML 表格空单元格不再生成锚点行）；`layout_html_group` 编辑态仅把非 `html_table` 行的 spans 置 `Synthetic`；`query::caret::hit_editable_pos` 对 HtmlBlock 接受 `source_card || html_table` 行。点击单元格文字即落 raw 偏移光标，键入/删除/撤销经现有 `source_context` + `edit_source_block` 整体写回 `HtmlBlock.raw`（嵌套标签/链接/实体/空白折叠映射不漂移）；非表格 HTML 渲染文字仍 `Synthetic` 不可落光标。
5. **测试**：核心新增 `tests/phase22_table_actions.rs` 3 条（HTML 表外复制/源码纯图标堆叠与越列悬停；GFM 表外复制 + 阅读态悬停/copied 标签；HTML 表格文字嵌套链接/实体逐字映射 raw 且非表格 HTML 不可落光标）；`phase22_html_source` 表格测试改为断言渲染表格文字直接可落光标（raw 偏移）且展开 raw 卡后仍可编辑；`phase22_html_media` 改为断言 HTML 表格图有可编辑 `<img>` 标签源码槽、整表宽源码卡与源码钮；app `tests_phase22_html_edit` 新增 `kestray_table_text_edits_in_place_and_images_and_outside_buttons_work`（完整 Kestray 表：表外复制/源码悬停点击、表格文字键入写回撤销、头像/徽标图片源码卡按槽切换并落 tag 偏移）；`reading_base/tests.rs` 新增 `base_html_table_copy_icon_outside_table_still_copies_in_reading`。全量 **1181 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / `check-size` / `check-secrets` 通过。
6. **边界 / 文档**：GFM 表格内图片仍无源码卡（本轮只覆盖 HTML 表内图片）；表格文字写入走 raw 偏移（映射边界退格/跨单元格删除按源码编辑语义可能触及 raw 标签）；表外按钮在极窄全宽窗口可能越过右侧页边距；非表格 HTML 渲染外观仍不可落光标。设计稿 §1/§2/§4/§5/§6/§7/§9/§10、方案 §22、roadmap、checklist D06/D07/D08/D09/D14、CHANGELOG、CONTEXT 同步；待所有者复验十二~十六轮，验收后再重建安装版（`dist` 仍为十一轮包 8,321,305 B）。

## 23. 十七轮修订记录（2026-12-25，验收反馈修复：表格链接后文字可编辑 + 表外图标真实绘制）

1. **所有者反馈**：十六轮实机测试后「表格内 Kestray 这个链接文字之前的可以激活光标编辑。这个链接之后的文字无法点击进光标。然后表格外的复制和源码按钮也有气泡、可点击功能，但是不显示图标。其它没问题通过」。
2. **链接后文字不可点（根因与修复）**：`<br>` 在 `semantic/html/table.rs::cell_pieces` 变成合成空格 Piece（`source: Vec::new()`），`tree.rs::push_text` 把 `<br>` 后的正文与同样式 Piece 合并时未给缺额补 `SourcePiece`，导致 `Piece.text.len() != source 总长` → `inline_spans::source_pieces` 整段退化为 `(len, None)` → 整段 `Synthetic`（链接之前与 `<strong>` 后单独成段的 `"一句话…毫秒直达。"` 不受影响，故表现为链接后正文要点不可点）。修复：① `table.rs::push_space` 合成空格带 `SourcePiece { len: 1, offset: None }`；② `tree.rs::push_text` 合并前补齐 `last.text.len() - covered` 的 `None` 片段保持 text/source 等长；③ `typeset/layout_flow.rs` 编辑态清理非表格 spans 时逐行覆盖判断 `html_table` 行（跨行折行 span 不再因整段不落入单行而 `Synthetic`；非表格渲染行仍 Synthetic）。Kestray 表格 `<br>` 后正文 span 恢复 `Consecutive(raw "按下…")`，点击落光标到 raw 偏移并可写回/撤销。
3. **表外图标不显示（根因与修复）**：编辑页 `ui.canvas(Sizing::FILL, total_h)` 与阅读页 `CpuiPaint` 的 canvas 宽度都等于内容列宽（`geo.column` / `width`），cpui 只绘制节点 `clip ∩ rect` 内命令；`TableCopy` 与 HTML 表块源码钮在列右缘外（x = 列右缘 + 4z，右缘最多 +28~32px），整块被 canvas 裁剪 → 命中与 tooltip 正常但图标（和底色）不可见。修复：`typeset/types.rs::LaidDoc::chrome_overhang(column)` 求块级 chrome 右缘超出列宽最大值；编辑页 `richtext/mod.rs` 与阅读页 `reading_base/mod.rs` 以 `width + overhang.min(side_space)` 作为 `PaintConfig.width` 与 `ui.canvas` 宽（列内 `column` 容器固定宽、画布左对齐向右延伸进页边留白，限幅不超 pane 不出横向滚动）；`render_document` 增 `side_space: f32` 参数，`panes.rs` 与 `translate_base.rs` 传 `geo.side_space()`。
4. **测试**：核心 `phase22_table_actions.rs` 新增 `html_table_br_separated_text_keeps_raw_mapping_across_wrapped_lines`（Kestray `<br>` 后跨行 span 映射 raw、点击命中、`chrome_overhang` 等于表外图标溢出）；app `kestray_table_text_edits_in_place_and_images_and_outside_buttons_work` 增 `<br>` 后正文点击写回撤销 + 悬停复制图标后快照中心 16×16 有深色图标像素（反证：画布不扩宽时 0 像素失败）；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 增同款深色像素断言（反证有效）。全量 **1181 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / check-size / check-secrets 通过。
5. **边界 / 文档**：极窄全宽窗口（页边留白 < 按钮外溢）仍可能裁最右几像素（标准列宽留白内完整）；设计稿 §1/§2/§4/§5/§6/§7/§9/§10、方案 §23、roadmap、checklist、CHANGELOG、CONTEXT、markdown README 同步；未重建安装版（十二~十七轮待复验）。

## 24. 十八轮修订记录（2026-12-25，全宽/窄窗左右页边固定 24 + 滚动槽 + 表外图标不碰滚动条）

1. **所有者反馈**：「都修复，只有微弱遐思。实际为当初一开始就要求过正文全宽状态下，左右页边距留 24 的目的就是现在的左右要放图标的。后来不知道怎么被你们做着做着又把页边距给缩到默认状态了，现在的遐思就是，窗口拉窄，正文压到宽度极限或全宽时，图标就和滚动条打架了。页边距留少了。但是这个页边距要调到 24，不止一个页面，预览页/双栏页/编辑页/翻译页都要同步的。好不好调，不好调不要勉强，别把其它页面都又跟着调坏就麻烦了」。
2. **根因**：`typography.from_reading` 的页面框固定 24 本身没问题；但文档页滚动容器未启用官方滚动槽（cpui `GUTTER = BAR_WIDE 10 + 2*BAR_INSET 2 = 14`），竖向滚动条出现时 cpui 给 scroll 内容加 `padding.right = 14`，而 `geometry(pane)` 仍按 `pane - 2*24` 算列宽并让列在 `pane - 14` 内居中 → 全宽/窄窗（列宽封顶到可用宽）时左右实际留白变成 `24 - 7 = 17`（列右到滚动条只有 17），且表外复制/源码图标从列右缘 `+4z` 起占 28px，既超出 24 页边又压入滚动槽/滚动条。宽窗时因列有上限、侧留白大，问题不显。
3. **改动**：① `render/reading.rs` 新增 `pub const SCROLLBAR_GUTTER: f32 = 14.`；`geometry()` 先 `usable = (pane - 14).max(1.)`，再 `available = (usable - margin*2).max(1.)` 得列宽；`side_space = ((pane - 14 - column)/2).max(margin)`（列左缘与列右到槽左均为此值；`pane` 仍为未扣槽的可用宽）。② `reading_base/shell.rs::reading_scroll_shell` 与编辑页 `richtext/mod.rs` 的 `ui.scroll()` 均加 `.scrollbar_gutter()`：始终预留右侧 14 槽，滚动条显隐不跳动；预览页（单栏阅读）、双栏右栏（`reading(app,ui,false)` + `render_document`）、编辑页、翻译页（`translate_base` 共用 `reading_scroll_shell` 与 `panes` 传入的 `geo`）四页同步。③ `typeset/blocks_table.rs` 表复制图标 `btn_x = right_edge`（去掉 `+ 4z`）：24×24 按钮正好占满右侧 24px 页边，图标 16 居中自带视觉 4px 间距；HTML 表块级源码钮仍 `x = copy.x` 堆叠。④ 不改 `Typography::scaled`（那仅缩略图内部按比例缩放用），不改源码编辑器页（`editor/view` 不在本次范围）。
4. **测试**：core `geometry_tests` 更新扣槽期望（标准 1400 → side 283；full 1400 → col 1338/side 24；窄 600 → col 538；split 700 → col 638；小 pane 仍 side 24）；`phase22_table_actions.rs` 断言表外复制贴表右缘且右缘 ≤ 列宽 + 24；app `kestray_table_...` 增 `BodyWidth::Full` 后 `col_x == 24` 与复制按钮右缘 ≤ `col_w + 24`（及 `copy.rect.x >= col_w`）；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 增窄窗复制图标右缘 ≤ `窗口宽 − 14`（反证：临时去掉 `.scrollbar_gutter()` 时 copy 右缘 993 > 986 失败，已恢复验证）。全量 **1182 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / check-size / check-secrets 通过。
5. **文档**：设计稿 §1/§2/§5/§9/§10、方案 §24、roadmap、checklist D08/D14、`layout-standards.md` §3、CHANGELOG、CONTEXT 同步；未重建安装版（十二~十八轮待复验）。

## 25. 十九轮修订记录（2026-12-25，撤回滚动槽让位：左右页边对称 24）

1. **所有者反馈**：「现在还是不行，左小又大，不对称，你只计算右边滚动条让位。实际上不用计算滚动条，支给左右数值一样」。
2. **根因**：十八轮在滚动容器启用 `.scrollbar_gutter()`（右侧固定 14 padding）并让 `geometry()` 先扣 14 再算列宽；列居中于 `pane − 14`，全宽/窄窗时列左到 pane 左 24、列右到 pane 右 38（差 14）→ 左小右大。
3. **改动（撤回十九轮）**：① `render/reading.rs` 删除 `SCROLLBAR_GUTTER` 常量；`geometry()` 恢复 `available = (pane - margin*2).max(1.)`，`side_space = ((pane - column)/2).max(margin)`（不扣滚动条，左右对称；全宽/窄窗左右各 24）；② `reading_base/shell.rs::reading_scroll_shell` 与编辑页 `richtext/mod.rs` 的 `ui.scroll()` 移除 `.scrollbar_gutter()`（滚动条 overlay 不参与列居中）；③ 保留十八轮的表外图标贴表右缘（`btn_x = right_edge`，24 宽正好落入右侧 24 页边，图标 16 居中自带视觉 4）；④ 预览/双栏右栏/编辑/翻译仍共用 `geometry` 与滚动壳，四页同步；`Typography::scaled` 与源码编辑器页不动。
4. **测试**：core `geometry_tests` 恢复不扣槽期望（标准 1400 side 290；full 1400 col 1352/side 24；窄 600 col 552；split 700 col 652）并增左右对称断言 `2*side_space + column == pane`；app `kestray_table_...` 全宽段增对称断言 `2*col_x + col_w == 窗口宽 − 侧栏宽`（带槽时右差 14 会失败）；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 去掉槽左断言，改断言复制图标不越出窗口右缘。全量 **1182 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / check-size / check-secrets 通过。
5. **文档 / 风险**：设计稿 §1/§2/§5/§9/§10、方案 §25、roadmap、checklist D08/D14、`layout-standards.md` §3、CHANGELOG、CONTEXT、`crates/aimio-markdown/README.md` 同步；滚动条 overlay 显示时与右侧 24 页边（表外图标）可能轻微重叠——按所有者口径不为滚动条让位；源码编辑器页不在四页口径内；未重建安装版（十二~十九轮待复验）。

## 26. 二十轮修订记录（2026-12-25，页边 38 = 24 图标 + 12 滚动条极限 + 2 保险，左右对称）

1. **所有者反馈**：「忘了你图标底色就是 24×24 的了。这样计算就是 24 加滚动条极限 12 预留保险余量 2 等于 38，左右都留 38。你之前右边留对了，左边小了。之前最早定 24 是按 18 小图标 4 滚动条的。现在滚动条用默认图标又加大到 24 了，所以页边距也要加的」。
2. **口径**：表外操作图标底色 24×24（贴列右占内侧 24）；右侧滚动条 overlay 极限宽 12（条最宽 10 + 距边 2）+ 保险 2 → 右侧共需 24+12+2=38；左右对称，左侧也留 38。滚动条 overlay 不参与列居中、不启用 `scrollbar_gutter`（不加右侧 14 padding，避免左右再不对称），列 + 两侧 38 在整块 pane 内居中。
3. **改动**：① `render/reading.rs` 新增 `pub const SCROLLBAR_OVERLAY: f32 = 14.`（极限 12 + 保险 2）与 `pub const PAGE_MARGIN_X: f32 = 38.`（24 + 14）；`geometry()` 取 `let margin = typo.page.margin_x.max(PAGE_MARGIN_X)`（`typography` 基础 `page.margin_x` 仍 24，缩略图 `scaled` 内部继续按比例）；`available = (pane - margin×2).max(1.)`，`side_space = ((pane - column)/2).max(margin)`（全宽/窄窗左右各 38；capped 档列窄居中留白更大）。② 不加 `.scrollbar_gutter()`（十九轮已移除；保持不占列居中区）；表外复制/HTML 表源码图标仍贴表右缘（`btn_x = right_edge`，24 宽落右侧 38 的内侧 24，外侧 14 留给滚动条 overlay 与保险）。③ 四页（预览/双栏右栏/编辑/翻译）共用 `geometry` 与滚动壳同步；`Typography::scaled`（缩略图）与源码编辑器页不动。
4. **测试**：core `geometry_tests`：标准 1400 side 290（capped 820 居中，对称 `2*290+820=1400`）、full 1400 列 1324/side 38、窄 600 列 524/side 38、split 700 列 624/side 38、小 pane side 38；另在 app 断言 `PAGE_MARGIN_X == 38`、`SCROLLBAR_OVERLAY == 14`；app `kestray_table_...` 全宽段断言 `col_x == 38`、`2*col_x + col_w == 窗口宽 − 侧栏宽`、复制右缘 ≤ `col_w + 24`；阅读 `base_html_table_copy_icon_outside_table_still_copies_in_reading` 断言复制右缘 ≤ `窗口宽 − SCROLLBAR_OVERLAY(14)`（外侧 12 极限 + 2 保险留给 overlay；若 margin 回 24 则 copy 右缘 = 窗宽，失败）。全量 **1182 通过 0 失败 1 ignored**；fmt / clippy `-D warnings` / check-size / check-secrets 通过。
5. **文档**：设计稿 §1/§2/§5/§9/§10、方案 §26、roadmap、checklist D08/D14、`layout-standards.md` §3、`visual-baseline.md` 页面框口径、CHANGELOG、CONTEXT、`crates/aimio-markdown/README.md` 同步；源码编辑器页不在四页口径内；未重建安装版（十二~二十轮待复验）。
