# Q-245 预览页图片交互、放大查看器升级与预览右键菜单（方案设计）

- 状态：实现完成（2026-12-30，待所有者实机验收；批注已拆 Q-246，本轮不做）
- 触发：所有者 2026-12-30 点名 8 条需求 + 6 张参考截图（Quiet 风格行为参考；实际功能对照参考 ArcMD
  `internal/editor/imageviewer*.go` / `imagemenu_test.go` / `contextmenu.go` / `copyplain_test.go`，
  只参考规格思路、不搬 Go 代码）；明确本轮做**预览页**，所见即所得编辑页在其上再加编辑功能，后期另设计。
- 关联：[00-roadmap.md](../roadmap/00-roadmap.md) §1.1 ·
  [standards/11](../standards/11-backend-first.md) · [standards/12](../standards/12-interaction-first.md) ·
  [visual-baseline](../ui/visual-baseline.md) · [icon-system](../ui/icon-system.md) ·
  [action-standards](../ui/action-standards.md) ·
  [Phase-28 设计稿 §D7](../specs/phase-28/00-multi-format-viewing.md)（图片查看器几何纯函数先例）·
  [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md) · [ADR-0021](../adr/ADR-0021-resvg-svg-rendering.md)

## 1. 范围（所有者点名 8 条）

| # | 需求 | 本轮落点 |
|---|---|---|
| 1 | 预览页图片类悬停：图片右上角加放大图标；可同时双击图片放大 | Q-245 |
| 2 | 修复放大查看器滚轮缩放了图片却让底下正文跟着上下滚动 | Q-245（根因修复 + 真复现测试） |
| 3 | 放大查看器缩放范围最小 10%、最大 800% | Q-245 |
| 4 | 放大查看器功能条：上一张 / 下一张 / 当前比例 / 缩放 / 适应 / 旋转与翻转 / 批注 / 打开源文件 / 关闭移到工具条 | Q-245（除批注按钮外）；**批注拆 Q-246**，待确认 |
| 5 | 查看器中上位置显示当前图片名等信息（文件名 · alt，顶部胶囊） | Q-245 |
| 6 | Mermaid 图表类放大后加一层白色底色 | Q-245 |
| 7 | 带链接的图片：点击打开链接；右键菜单加「放大查看」 | Q-245 |
| 8 | 预览页右键菜单：空白区域=全选；框选文字=复制 / 复制为纯文本 / 全选；图片上=图片菜单（参考截图） | Q-245 |

**不在本轮**：编辑页（所见即所得）的右键菜单/图片编辑交互（所有者明确后期再设计；查看器本身
预览/编辑共用，查看器升级对编辑页入口自然生效）；「创建知识卡片」（Aimio 无知识卡片能力，属知识库分组 backlog）；
「编辑图片说明 / 大小与对齐 / 替换图片 / 上传图床」等编辑类菜单项；批注编辑器（Q-246，见 §D10）。

## 2. 现状与根因

### 2.1 放大查看器（`crates/aimio-app/src/preview/lightbox.rs`）

- 单一 `Item`（`ViewerContent::Image | Diagram`），无图集、无文件名/来源信息。
- 缩放 `MIN_ZOOM=1.0`、`MAX_ZOOM=3.0`、`ZOOM_STEP=0.25`，`draw_scale = fit_scale(min 1.0) * zoom`
  ——**相对适配窗口的倍率**，与 Phase-28 图片查看器（`aimio_markdown::media::image::viewer`：
  `MIN_SCALE=0.1 / MAX_SCALE=8.0`，相对原图 1:1 像素、`fit_scale` / `clamp_scale` / `wheel_scale` /
  `zoom_around` / `clamp_pan` / `image_rect`）口径不一致；滚轮缩放不锚定指针。
- 工具条仅 `− / 比例 / + / 1x` 于底部；关闭按钮在右上角；无旋转/翻转、无上一张/下一张、无打开源文件。
- `ViewerContent::Diagram` 直接画矢量，无底色；深色遮罩下 Mermaid 透明底图难辨。
- 预览页 `reading_base/overlay.rs` 对 `ActionKind::MediaZoom` 是空操作（编辑页独占入口）。

### 2.2 预览页悬停与链接图

- 编辑页：`richtext/blocks.rs` 设 `ui.media_hover`；`richtext/render.rs:196` 在画布内调用
  `overlay::paint_media_chrome`（1px accent 焦点环 + 16px 图标按钮 `Expand`）；场景 `emit_media_chrome`
  仅在 `ui.media_hover == Some((block, index))` 时登记按钮命中（`ActionKind::MediaZoom`）。
- 预览页：`render_document` 构造 `UiState` 时从未设置 `media_hover`；主画布 `md_base::CpuiPaint` 不调用
  `paint_media_chrome` → 图片无悬停放大按钮。
- 普通图：`HitPayload::ImageLightbox` 单击直接打开 lightbox（现状保留）。双击无图片语义（画布双击只做选词）。
- 带链接图：`emit_media_chrome` 先登记 `HitPayload::ImageLinkOpen`，随后 `emit_image_item` 登记
  `HitPayload::ImageLightbox`（后声明在上层 → 点击落到放大）；预览覆盖层未处理 `ImageLinkOpen`
  → 现在点击是放大而不是打开链接（需求 7 要改）。

### 2.3 滚轮穿透正文（需求 2）

- 渲染顺序：正文 `ui.scroll()` 在 `panes.rs`/`translate_base.rs` 里先渲染；`lightbox::render` 在
  `app.rs:558` 最后渲染。cpui 滚轮滚谁由**上一帧**命中的 scroll 区域决定（`context.rs` `scroll_hits` /
  `hot_scroll`），正文滚动容器在查看器打开期间仍持有滚轮 → 同一滚轮既滚正文（外壳先消费）又缩放查看器
  （查看器读 `ui.input().scroll`）。
- 现有回归 `tests/w5_table_lightbox.rs::lightbox_wheel_does_not_scroll_document_behind_it` 是**假阳性**：
  它断言 `Role::Label` 的 a11y `rect.y` 不变，而阅读覆盖层 a11y 节点用内容坐标声明（`page_top + rect.y`，
  本身不随滚动变化），不能证明正文没滚。

### 2.4 预览页右键与选择

- 预览页无右键菜单；编辑页有 `richtext/context_menu.rs`（`ui::menu_system::context` + `Item` +
  `MenuGroup` 子菜单），源码编辑器亦有先例；菜单系统已支持 `Submenu`/`disabled`/`danger`/`icon`/`shortcut`。
- 文本选择已有（`reading_base/overlay.rs::handle_selection_and_clipboard`：拖选/双击选词/三击选叶/
  `Ctrl+C` 复制文本）；`Ctrl+A` 只做 `leaf_range_hit`（单叶），不是全文全选。
- 图片可用的原始信息：`HitPayload::ImageLightbox { asset, alt, source: Option<PathBuf>, anchor }`；
  原始 url/引用式定义/`title` 需经 `RichDoc`（`document::meta`）或排版时回填，当前 hit 未携带。

## 3. 设计

### D1 预览页图片悬停放大 + 双击/单击/链接图点击口径

- 预览页媒体悬停：
  - `ReadingBase` 新增 `media_hover: Option<(BlockId, u32)>`，用上一帧 `LaidDoc`/origin + 指针经
    `query::media_hover_at` 计算（与 `richtext/blocks.rs` 同源），变化时 `request_repaint`；渲染前写入
    `UiState.media_hover`。
  - 把 `richtext/overlay.rs::paint_media_chrome` 抽成共享绘制（`md_base` 或 `preview` 公共函数），
    阅读页主画布 `CpuiPaint::paint` 与编辑页一样在 `paint_ops` 之后调用（几何全部来自排版槽
    `slot.ring_rect`/`slot.buttons`，不新增布局；视觉沿用 `icon-system`/`visual-baseline`：不透明
    `code_fill` 底、16px `Expand` 图标、1px accent 悬停环）。
  - `ActionKind::MediaZoom` 在阅读覆盖层接入 `open_media_zoom_in`（与 Mermaid `CodeZoom` 同入口）。
- 点击语义（预览页）：
  - 普通图片：**仅双击放大**（单击不动作，2026-12-30 所有者复核修订：双击才是放大）；
    悬停右上角放大按钮、右键「放大查看」也可放大。
  - 链接图片：**左键单击打开链接**（复用 `click_link` 语义：外链浏览器 / 内链跳转 / 相对链接打开文档）；
    悬停放大按钮仍可放大；右键菜单提供「放大查看」。双击与单击同语义（打开链接），不放大。
    实现要点：`ImageLinkOpen` 命中须优先于 `ImageLightbox`（当前命中顺序相反：改为处理时优先链接图，
    或对链接图不把 `ImageLightbox` 作左键命中，仅保留资产/右键数据）。
  - Mermaid 图表：维持顶栏放大按钮（`CodeZoom`），不新增悬停按钮；双击不响应。
- 双击实现：图片命中区（`HitPayload::ImageLightbox`/`ImageLinkOpen` 的图片矩形）读取点击次数
  （cpui response `clicks()` 或指针连续按下判定）；命中图片时画布选词逻辑已由 `on_control` 排除
  （`hit_is_control` 需把 `ImageLightbox`/`ImageLinkOpen` 纳入控件）。首击打开后第二击不得触发遮罩关闭
  （同帧/相邻帧由查看器接管，补回归）。

### D2 查看器缩放 10%~800%（统一口径）

- **口径**：`scale` = 相对原图 1:1 像素的绝对比例（100% = 原图像素大小），范围 `[0.1, 8.0]`
  ——与 Phase-28 图片查看器一致，直接复用 `aimio_markdown::media::image::viewer` 几何：
  `fit_scale`（初始 fit，只缩不放，小图 100%）、`clamp_scale`、`wheel_scale`（指数 0.002）、
  `zoom_around`（以指针为锚）、`clamp_pan`（图不大于视口居中，大于视口才可移）、`image_rect`；
  删除 lightbox 私有 `draw_scale`/`MIN_ZOOM`/`MAX_ZOOM` 与旧 `fit*zoom` 双乘。
- 顶部胶囊 / 底部工具条 / 旋转面板使用深色玻璃底（`tokens::lightbox_panel`，68% 黑 + 1px 浅边），
  图片放大到 800% 铺满窗口时仍压在图片之上且可读（2026-12-30 所有者反馈修订）。
- 初始：打开 / 切换图片 = `scale = fit_scale(content, window)`、`pan=(0,0)`；比例显示
  `round(scale*100)%`（如大图 fit 后 53%）；视口变化若用户未手动缩放（`scale == fit`）跟随重算 fit
  （沿用 Phase-28 `ViewerState::Image{scale, fit}` 机制）；否则保持 scale 并 clamp pan。
- 交互：滚轮 = 指针锚定缩放（10%~800% 夹取）；`−`/`+` = `scale * / 1.25`（中心锚定，夹取）；
  `0` / `Ctrl+0` / 「适应」按钮 = 适应窗口；双击图片 = 适应窗口 ↔ 100% 切换（参考 ArcMD/常见查看器）；
  放大后拖动平移（沿用现有 drag/pan，完整收界）。
- 比例文本：只读显示（可做"点击 = 100%"快捷，tooltip 提示；不另开菜单）；测试断言 `%` 文案。

### D3 图集（上一张 / 下一张）与顶部信息

- **后端数据**：核心新增纯函数（`aimio-markdown`，放 `document::meta` 或新 `media::gallery`），从
  `RichDoc` + 定义表按文档顺序收集**可放大图片项**：
  `GalleryItem { anchor: Option<DocPos>, block: Option<BlockId>, ordinal: u32, url, alt, title, source: Option<PathBuf>, kind }`
  覆盖块图、行内图、引用图、链接包裹图、表格/HTML 图（`ImageMeta` 同源规则）；原地解析本地源路径与
  远程/data URL 分类。**Mermaid 图表不入图片图集**（图表查看无翻页；见待确认 Q5）。
- **会话**：`Lightbox` 持 `gallery: Vec<GalleryItem>` + `index`；打开入口（`md_base::open_image_lightbox` /
  `open_media_zoom_in` / 图片右键「放大查看」）传入图集与当前项；顶部信息、翻页、切换都只依赖此数据。
- **切换加载**：
  - 当前已解码项直接用；
  - 其它本地源文件：后台线程 `decode::load_file_scaled_raw(..., ScaleTo::Edge(2560), &CpuiCodec)`
    （与现有高清补解码同管线/上限），加载中显示骨架占位，失败显示错误占位文案；
  - data URL：解码入口后台解码；远程 URL：若已有已解码内容（布局/媒体缓存）直接用，否则后台下载解码
    （复用/抽取现有远程图片下载适配，不新建网络栈；失败/超时占位，不阻塞翻页）；
  - GIF：按解码结果绘制（本轮保持现有查看器取首帧口径，不扩动画播放）；
  - 切换即重置 `scale=fit`、`pan=0`、`orientation` 默认；不保留上一张的缩放状态。
- **顶部信息胶囊**（中上）：`文件名 · alt`；本地源取 `source.file_name()`，远程取 URL 末段文件名，
  都没有取 alt/"图片"；alt 空则只显示文件名；Mermaid 为 `Mermaid · <label>`；过长省略 + 完整 tooltip；
  胶囊半透明底 + `lightbox_fg` 文字、圆角、水平居中（`top ≈ 16`），非交互（不拦截指针）。
- **计数与按钮**：`‹ 1/5 ›`（单图时禁用 + 计数可隐藏为 1/1 或保持禁用态）；两端循环翻页（参考 ArcMD）；
  键盘 `←`/`→`。

### D4 旋转与翻转

- 纯逻辑：`aimio_markdown::media::image::viewer` 增 `Orientation`（`quarter_turns: u8` + `flip_h`/`flip_v`，
  按 90° 步进归一）与变换后尺寸；新增 `media/image/transform.rs` 做 RGBA 位图 90°/180°/270° 旋转与
  水平/垂直翻转（纯函数 + 单测）。app 缓存变换后的 `Bitmap`（按内容与 orientation 键），只在变换时重算，
  不每帧转置。
- **适用范围**：静态位图（PNG/JPEG/WebP 以及光栅化后的 SVG——统一走 `ImageContent::Bitmap` 路径）；
  **GIF 动图与 Mermaid 图表不提供旋转/翻转**（工具条菜单项禁用并注明原因）；旋转/翻转仅查看会话内
  显示，不写原图（退出即弃）。
- **交互**：工具条「旋转与翻转」按钮点击弹出五项菜单（`ui::menu_system` 小面板）：顺时针旋转 90° /
  逆时针旋转 90° / 旋转 180° / 水平翻转 / 垂直翻转；快捷键 `R` = 顺时针 90°。变换后保持当前绝对 scale、
  `pan` 重置居中、按新宽高 clamp；旋转 90°/270° 时宽高交换。

### D5 查看器工具条

- 布局（底部居中悬浮胶囊，沿用 lightbox token / 圆角 / 半透明底，分隔线 1px fg alpha）：
  `‹  1/5  ›` | `−  100%  +  [适应]` | `[旋转与翻转 ▾]`（Q-246 追加 `[批注]`） | `[打开源文件]  [关闭]`
- 按钮沿用 `overlay_button`（圆形命中、hover、tooltip、`Role::Button` + `aria_label`、Enter/Space 激活）；
  禁用态（单图翻页、无本地 source 的打开源文件）置灰不可点、可读屏说明；按钮点击不触发遮罩关闭。
- 关闭按钮从右上角移入工具条最右；`Esc`、点遮罩仍关闭（拖动平移后的抬起不误关，保持现有判定）。
- 「打开源文件」：本地 `source` 存在 → `reading_base::open_in_default_app(path)`；无本地源
  （远程/data URL/Mermaid）禁用，tooltip 说明。右键菜单另有「在文件夹中显示」与「用默认应用打开」。
- 键盘（查看器模态内，全局动作在 lightbox 打开时已被门控跳过，见 `app.rs:565`）：`Esc` 关、`←/→` 翻页、
  `+/−` 缩放、`0`/`Ctrl+0` 适应、`R` 旋转、双击图片切换 fit/100%；`A` 预留批注（Q-246）。窗口缩放时
  fit 跟随规则见 D2。

### D6 Mermaid 图表放大白底

- 仅 `ViewerContent::Diagram`：绘制矢量前在其内容矩形铺白色圆角底（`#FFFFFF`，圆角 6~8，四周可留
  8~12px 内边距使连线/标签不贴边），再 `paint_vector_asset`。只作用于查看器，不改正文 Mermaid 卡片配色；
  亮/暗主题一致白底。位图保持无底色。

### D7 预览页右键菜单（三分支）

复用 `ui::menu_system::context`（同一 `App.menu` 会话，target 为阅读画布；关闭后保持阅读滚动位置）。
打开时按指针落点定上下文（优先级）：

1. **图片命中**（`ImageLightbox` 或链接图的 `ImageLinkOpen` 矩形内，且能解析图片上下文）→ 图片菜单；
2. **文本选区命中**（`state.selection` 非空且落点在 `query::text_selection_rects` 任一矩形内）→ 选区菜单；
3. **其他（空白/无选区）** → 空白菜单。

- 空白菜单：`全选`（显示快捷键提示 `Ctrl+A`）。
- 选区菜单：`复制` / `复制为纯文本` / 分隔线 / `全选`（选区为空不会进入此分支）。
  - 预览页选区来自渲染文本（`query::selection_text`），`Ctrl+C` 已是纯文本；「复制」复用同一路径。
    「复制为纯文本」见待确认 Q2（建议先同源纯文本；若需区分则「复制」改为复制选中范围的 Markdown 源）。
- 全选：核心 `query` 新增文档全选范围（首可复制位置..末可复制位置），`Selection` 支持跨块全文；
  菜单「全选」与 `Ctrl+A` 统一改为全文选择（替换现有 `leaf_range_hit` 单叶口径；补跨块/代码块/表格/空文档
  回归）。复制/复制为纯文本走该选区文本。
- 图片菜单（参考截图 6，裁剪为 Aimio 已有能力；命中 `ImageLightbox` 或链接图）：

  | 菜单项 | 行为 | 可用条件 |
  |---|---|---|
  | 放大查看（或「放大图片」） | 打开查看器并定位该项（含图集） | 图片已加载 |
  | 打开链接 | 打开图片包裹的链接（`click_link` 语义） | 仅链接图 |
  | 复制图片 | 位图 PNG 写入系统剪贴板（`ui.copy_image` + `ClipboardImage::from_png`）；后台编码，失败 toast | 图片已解码 |
  | 复制更多 ▸ | 子菜单（`Entry::Submenu`） | — |
  | · 复制相对路径 | 相对当前文档目录的源文件路径 | 本地源且文档有目录 |
  | · 复制绝对路径 | 本地源文件绝对路径 | 本地源 |
  | · 复制 Markdown | `![alt](url "title")`（按原文/元信息重建） | 有 url |
  | 另存为… | 系统保存对话框；本地源保存原始字节，远程/data 存已解码 PNG | 图片已解码 |
  | 在文件夹中显示 | `explorer /select,` 选中文件（复用 `shell/menu_actions.rs` 现实现） | 本地源 |
  | 用默认应用打开 | `open_in_default_app` | 本地源 |

  - 不可用项置灰（`disabled`）而不是隐藏（复制更多里保留子菜单结构）；远程图无本地路径项禁用。
  - 菜单数据（条目、可用性、复制文本、默认文件名）由后端纯函数产出（见 D8），app 只渲染与执行。
  - 排除：`创建知识卡片`、`编辑图片说明…`、`大小与对齐`、`替换图片`、`上传图床`、`删除` 等（编辑类后期
    再设计；知识卡片无此能力）。
- 菜单在多栏/译文视图同样可用：入口挂在阅读基座覆盖层（`reading_base/overlay.rs` 的 `layers`，覆盖层已
  收到 `canvas_response` 与 `lightbox`），由 `App.menu` 统一渲染；图片上下文数据随 `HitPayload`/`GalleryItem`
  取得。图片菜单与选区菜单打开前记录上下文（目标图片/选区文本），避免菜单期间指针移动丢上下文。

### D8 后端归属（standards/11）

| 能力 | 归属（crate / 模块） |
|---|---|
| 缩放/适配/锚点/平移/旋转翻转几何与位图变换 | `aimio-markdown::media::image::viewer`（扩展）+ 新 `media/image/transform.rs` |
| PNG 编码（复制图片 / 批注导出） | 新 `aimio-markdown::media::image::encode.rs`（直接依赖 `png`，已在 `Cargo.lock`，resvg 传递） |
| 文档可放大图片图集（顺序/url/alt/title/本地源/分类） | `aimio-markdown`（`document::meta` 扩展或 `media::gallery`，复用 `ImageMeta` 规则） |
| 全文选区范围 / 选区文本 / 跨块复制 | `aimio-markdown::query`（新增文档全选范围；现有 `selection_text` 扩展或覆盖） |
| 图片菜单数据模型（条目/可用性/相对路径/绝对路径/复制 Markdown/默认文件名） | 纯逻辑归 `aimio-markdown` 与 `aimio-workspace`（路径相对、文件名、另存目标规则，复用 `relative_under` 等） |
| 另存为/写盘规则与外部修改检查 | `aimio-workspace::save`（扩展图片另存目标） |
| 查看器会话状态（scale/pan/orientation/图集索引/加载态） | `aimio-app`（immediate-mode 会话语义，几何计算调核心纯函数；图片内容加载走 app 线程 + 既有解码/远程适配） |
| 悬停 chrome、查看器绘制、工具条、右键菜单、快捷键分发、系统剪贴板/对话框调用 | `aimio-app` |
| 批注模型与压平（Q-246） | `aimio-markdown::media::image::annotate` + `aimio-workspace` 写盘 + app 绘制 |

不新增 crate；`png` 仅从传递依赖改为直接依赖（登记依赖准入/第三方声明核对）。所有新文案进
`aimio-i18n`（zh-CN / en-US）；用户可执行动作按 [action-standards](../ui/action-standards.md) 评估登记
（查看器模态内操作与右键菜单项统一 label，避免重复实现）。

### D9 滚轮穿透修复（需求 2）实现要求

- 先写**真复现测试**（替换现有假阳性断言）：用真实滚动偏移或屏幕位置断言：长文档滚动到中段 → 打开
  查看器 → 在查看器上滚轮 → 关查看器 → 正文滚动位置与打开前一致；查看器缩放按滚轮变化；译文/双栏同验。
- 修复（实现时按 cpui 机制核对后择一，方案要求达成下列行为）：
  1. 查看器打开期间，正文（原文/译文/双栏两侧）不接收滚轮：渲染前拦截或渲染后冻结/回写滚动偏移，
     或让查看器声明顶层滚轮归属并吞掉（cpui 按上一帧 scroll 命中派发，注意打开当帧的手感）；
  2. 禁止/收敛正文惯性 glide 在查看器期间继续滚动；
  3. 关闭查看器后正文滚动位置保持打开前值，滚轮恢复正常；
  4. 正文滚动外壳（`reading_base::reading_scroll_shell`）与译文外壳共用同一拦截点，不逐页打补丁。
- 现有 `lightbox_wheel_does_not_scroll_document_behind_it` 改为真实断言（不再依赖内容坐标 a11y rect）。

### D10 批注（Q-246，独立方案，待确认是否本轮一起）

- 工具条「批注」按钮进入批注模式；工具条切换为批注工具条（参考截图 3）：自由画笔 / 箭头 / 矩形 / 圆 /
  线段 / 文字 + 颜色（红/橙/绿/蓝/白/黑等）与粗细档 + 撤销 / 重做 / 删除 + 「保存副本」/「覆盖原图」/ 关闭。
- 标注对象以原图像素坐标建模（缩放/平移/旋转时叠加显示）；导出在后台线程按当前旋转/翻转压平到原图像素
  （文字光栅化需要字体；方案在 Q-246 细化），PNG 编码：
  - 保存副本：文档同目录 `<stem>-annotated.png`（不覆盖原图、不改文档、不改引用）；
  - 覆盖原图：仅本地源；覆盖前外部修改检查 + 确认框；写盘成功后刷新当前文档图片缓存/缩略缓存与引用
    （共享源文件的所有引用同步更新）；**触及「原文仅保存动作写回」红线，需 ADR 立项**；
  - 有未保存标注关闭/退出需确认放弃；Esc/关闭。
- 体量较大（绘制交互+像素合成+写盘+引用刷新+ADR），建议 Q-245 先交付其余 7 条与工具条，Q-246 紧接批注。

### D11 测试与验收

- 核心单测：viewer 几何（10%/800% 夹取、fit 只缩不放、指针锚定缩放、平移收界、旋转翻转尺寸与像素变换）、
  图集收集（块/行内/引用/链接/远程/表格顺序）、文档全选范围与跨块文本、图片菜单数据（相对/绝对路径、
  复制 Markdown、默认另存名、可用性）、PNG 编码往返。
- app Harness：
  1. 预览悬停出现放大按钮 → 点击打开；双击打开；链接图左键开链接、右键含「放大查看」并能打开；
  2. 查看器滚轮只缩放、正文滚动偏移不变（原文/译文/双栏）；关闭后位置保持；
  3. 缩放下限 10%、上限 800%；比例文案；拖动平移；适应窗口/100%；
  4. 工具条：上一张/下一张（计数 `1/5`、边界循环、切换重置）、旋转与翻转（尺寸/像素/重置）、
     打开源文件（有源可用/无源禁用）、关闭（工具条/ Esc / 遮罩）；
  5. 顶部信息显示 `文件名 · alt`（本地/远程/无 alt/图表）；
  6. Mermaid 放大白底（深色主题像素断言）；
  7. 右键菜单三分支：空白→全选；选区→复制/复制为纯文本/全选；图片→放大查看/复制图片（剪贴板 PNG 可读）/
     复制更多三项/另存为/在文件夹显示/用默认应用打开；禁用态；`Ctrl+A` 也改全选全文；
  8. 现有 lightbox 测试按新口径修订（w5 等）。
- 视觉：`/shot` 常亮/暗两主题查看器与图片右键菜单自查；同步更新 `visual-baseline`/`pages.md`/`icon-system`
  相关行（新工具条/信息胶囊/菜单）。
- 门禁：`cargo test --workspace`、`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、
  `scripts/check-size`、`scripts/check-secrets`；所有者为实机验收（UI 类走 standards/10 交付循环）。

## 4. 待所有者确认（推荐默认）

| # | 问题 | 推荐默认 |
|---|---|---|
| Q1 | 缩放比例口径：绝对（相对原图 1:1，大图适配后显示如 53%）vs 相对适配（现有 100%=适配） | **绝对**（与 Phase-28 图片查看器统一，10%~800% 有意义） |
| Q2 | 预览选区「复制」与「复制为纯文本」当前都只有渲染文本 | 本轮两者同源纯文本（`Ctrl+C` 口径）；如需区分，「复制」改为复制选中范围的 Markdown 源（需映射模型） |
| Q3 | 批注是否本轮一起交付 | **拆 Q-246**（Q-245 先交付其余 7 条+工具条；Q-246 批注+ADR） |
| Q4 | 旋转/翻转范围 | 仅静态位图（PNG/JPEG/WebP/光栅 SVG）；GIF 与 Mermaid 禁用；仅会话显示不写原图 |
| Q5 | 上一张/下一张是否含 Mermaid 图表 | 仅文档图片；图表打开无翻页（如要含图表需切图重渲染，成本另算） |
| Q6 | 链接图双击行为 | 与单击一致=打开链接；放大走悬停按钮/右键菜单；悬停放大按钮对所有图片（含链接图）显示 |
| Q7 | 工具条「打开源文件」语义 | 本地源文件用默认应用打开；「在文件夹中显示」在右键菜单 |
| Q8 | 图片右键菜单裁剪 | 按上表；不做「创建知识卡片」与编辑类项（后期 WYSIWYG 专项） |
