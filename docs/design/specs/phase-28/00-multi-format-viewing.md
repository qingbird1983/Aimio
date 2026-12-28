# Phase-28 多格式内容查看设计稿

- 状态：已验收（2026-12-29 所有者实机验收通过；Q-227~Q-229 于 2026-12-28 实现完成并自测通过）
- 日期：2026-12-28
- 关联：[Phase-28 方案](../../plans/phase-28-multi-format-viewing.md) · [ADR-0025](../../adr/ADR-0025-multi-format-viewing-content-categories.md) · [Q-156 方案](../../plans/q-156-section-display-filter.md) · [standards/11](../../standards/11-backend-first.md) · [standards/12](../../standards/12-interaction-first.md) · [layout-standards](../../ui/layout-standards.md)
- 何时读：实现/验收 Phase-28（Q-227~Q-229）、扩展 `ContentFormat` 或新增查看器之前

## 背景

现状（2026-12-28）：

- `aimio-config::display` 的 `ContentFormat` 只有 `Md`（`AVAILABLE = [Md]`，`SectionDisplay::default()` 取 `AVAILABLE` 全选）。
- `aimio-workspace::scan` / `dir_view` 只收 `.md` / `.markdown`；`filter::format_of` 与 `scan::is_markdown` 同口径；可见树、宫格、列表按显示格式剪枝与计数（Q-156）。
- `aimio-gallery` 卡片以 Markdown 为假设：显示名去 `.md`（`markdown_stem`）、文件夹纸源/叠层只取 `.md`、缩略图是正文同管线的矢量微缩（ADR-0009）；列表行已有 `FileKind` 图标（Q-213）。
- 打开链路 `App::open_document`/`switch_to` 一律按 Markdown 读盘（`Document::{None,Loading,Loaded,Failed}` + `RichDoc` 活文档）；源码编辑器视图已有 `source_editor.readonly` 与软折行（`aimio-editor::layout`）；图片解码在 `aimio-markdown::media::image::decode`（PNG/JPEG/WebP/GIF/SVG，端口 `RasterCodec`），全窗 lightbox 已有适应/缩放/平移/高清补解码先例。
- 设置 › 显示只有一行 `.md` 勾选；Q-156 验收时已定「多格式落地时改为按钮 → 弹窗分类列表（文档类/代码类/图片类）」。

所有者 2026-12-28 五项确认（本设计依据）：① 首轮格式 = 文本类 + 图片类（PDF 拆下一轮）；② 文本类打开为只读查看器（不编辑保存）；③ 图片卡显示缩略图，文本/代码用类型占位卡；④ 新格式默认不勾选（全新与老配置均只默认 `.md`）；⑤ 设置 › 显示按类别勾选。

## 目标

覆盖 Q-227（格式模型 + 多格式浏览面 + 设置显示弹窗）、Q-228（文本/代码只读查看器）、Q-229（图片只读查看器）。不覆盖 PDF、任何编辑/写回、文本前几行预览/纸源、图片编辑/多图切换。

## 方案

### D1 格式按类别建模（单一真源在 `aimio-config`）

| 配置值 | 类别 `FormatCategory` | 扩展名（大小写不敏感） | 打开形态 |
|---|---|---|---|
| `md` | Document（文档类） | `md` `markdown` | Markdown 文档（现状四态管线） |
| `txt` | Document（文档类） | `txt` `text` `log` `rst` `adoc` `org` | 文本只读查看器 |
| `code` | Code（代码类） | 代码/脚本/配置/数据扩展名（与 `file_kind` 的 Code/Shell/Config/Json/Data 并集一致，见下） | 文本只读查看器（按语言高亮） |
| `image` | Image（图片类） | `png` `jpg` `jpeg` `webp` `gif` `svg` | 图片只读查看器 |

- 扩展名表：`code` = `rs ts tsx js jsx mjs cjs py go java kt kts c h cc cpp cxx hpp hh cs rb php swift lua html htm css scss sass less vue svelte sql dart scala r m mm pl ex exs`（Code）+ `sh bash zsh fish ps1 bat cmd`（Shell）+ `yaml yml toml ini cfg conf env properties xml plist editorconfig`（Config）+ `json jsonc json5`（Json）+ `csv tsv`（Data）；`txt` = `txt text log rst adoc org`（Text）。
- `ContentFormat` 增 `Txt`/`Code`/`Image`（serde 小写）；`AVAILABLE = &[Md, Txt, Code, Image]`；新增 `DEFAULT_DISPLAY = &[Md]`（设置默认与缺省回退用，替代取 `AVAILABLE`）。
- 提供 `category(self) -> FormatCategory`、`extensions(self) -> &'static [&'static str]`、`of_path(path) -> Option<ContentFormat>`（按扩展名）。`aimio-workspace::filter::format_of` 改为转发 `ContentFormat::of_path`；`scan` / `dir_view` 收文件判定改为 `ContentFormat::of_path(path).is_some()`（已开放格式全集）。未开放格式（`file_kind::Image` 的 bmp/ico/avif/tif/tiff/heic、mdx、音视频/压缩包等）不扫描、不显示、设置不列。
- `file_kind` 仍只管图标分类（更宽，不变）；在 workspace 加测试锁：本表所有扩展名经 `file_kind` 落对应大类（Txt→Text；Code→Code/Shell/Config/Json/Data；Image→Image；Md→Markdown），防两表漂移。
- 未来扩展（含 `Pdf`）：加变体并加入 `AVAILABLE`、给 `extensions`/`category`、`document_kind` 增分支；浏览面/过滤/设置弹窗自动跟随。**不预建 `Pdf`**。

### D2 默认显示与新格式

- `SectionDisplay::default()` 与 `lenient_formats` 非数组回退都改为 `DEFAULT_DISPLAY`（`[Md]`）；不升 `FORMAT_VERSION`（`config.display.library.formats` 存值不变，缺字段按默认补齐；旧版程序读新值按既有宽容跳过未知项）。
- 生效：老配置没有新格式 → 只勾 md；全新配置 → 只勾 md；缺字段 → 只勾 md。用户在设置弹窗勾选后写入配置并 `scan_epoch += 1`（沿用现有失效路径）。

### D3 设置 › 显示：按钮 + 弹窗分类列表

- `settings_display.rs` 卡片改为：`setting_row`（标题「显示的文件格式」+ 现有说明）+ 触发按钮（文本显示摘要：已勾选类别显示名以「、」连接；空选显示「未选择」），点击打开居中弹窗面板。
- 弹窗内容：三组（文档类：`.md` Markdown 文档、`.txt` 纯文本；代码类：代码与配置文件；图片类：图片），每项 `ui.checkbox` + 名称 + 一行说明（示例扩展名）；底部既有注释；空选时显示提示行。勾选即写配置并生效（即时，无确定/取消）；「完成」按钮 / 点遮罩 / Esc 关闭。动效走 `ui::motion::panel`（`reduce_motion` 直显）；颜色/字号/间距/圆角走 theme/token；a11y 标签齐全。
- 卡片空选提示沿用；`--page settings/display` 离屏页与 `+formats-empty` 保留，shot 加弹窗打开态。

### D4 浏览面（Q-227）

- **扫描/目录**：`scan.rs`、`dir_view.rs`（`NODE_VERSION` 4→5 让旧节点作废）收已开放格式；`markdown_stem` 只对 md 去扩展名，其它保留全名。
- **可见树**：`filter` / `WorkspaceFilter` 算法不改（按 `format_of` 返回类别匹配勾选集合），空选空态沿用；未勾选类别的目录照旧隐藏，定位/新建例外照旧。
- **侧栏**：文件行按 `file_kind` 图标（沿用 Q-213），非 md 名字保留扩展名。
- **宫格/列表**：
  - 文件卡显示名：md 去 `.md`（现状）；其它格式保留完整文件名。
  - 图片卡：缩略区绘制图片缩略图（contain 适配卡框居中、不裁切、不播放动图取首帧），文件名照常；缩略图独立于 md 矢量微缩管线：后台解码（`decode_bytes_scaled_raw` 以卡显示尺寸为 `ScaleTo`，SVG 光栅到目标尺寸），按（路径、mtime/size、目标宽）缓存，限可见行 + 下一行预取，切换目录/改设置按既有代次失效，内存预算沿用缩略缓存上限。
  - 文本/代码卡：类型占位卡（复用 Phase-7 占位卡结构：`file_kind` 图标 + 文件名），不做内容预览。
  - 列表：图标列沿用 `file_kind`；四列不变。
  - 排序、悬停、菜单、转场照旧；文件夹「项数」= 当前层所选格式文件数（含图片/文本），纸源/纸叠仍只取 `.md`（不动）；工作区根视图计数/摘要按已开放格式全集统计、应用层按所选格式过滤（与现有列表过滤同路）。
- **快速打开**：`quick_open.rs` 改收已开放格式（不受显示勾选影响，同 Q-156「打开链路不经显示过滤」口径），非 md 文件显示名保留扩展名。
- **最近打开/主页最近**：多格式路径照常记录与打开；主页最近条目显示文件名。
- **系统「打开文件」对话框**：过滤器改为「已开放格式」一个筛选（md/markdown/txt/…/code 扩展名/png/jpg/jpeg/webp/gif/svg），加「所有文件 (*.*)」；选到未开放格式按现状拒绝打开。`FileRequest::OpenMarkdown` 更名（如 `OpenSupported`）。
- **单实例转发/命令行/多窗口**：已开放格式可被转发打开（走统一 `open_document`）；未开放格式拒绝。
- **文件动作**：重命名/移动/删除/复制等现有通用逻辑对多格式文件照常（核对 md 专属假设处改为格式无关）；新建文档/另存仍只产出/接受 `.md`。

### D5 文档类型分派与会话

- `aimio-workspace::document` 新增纯逻辑：

  ```rust
  pub enum DocumentKind { Markdown, Text, Image } // Md→Markdown；Txt|Code→Text；Image→Image
  pub fn document_kind(path: &Path) -> Option<DocumentKind>
  ```

  识别 = `ContentFormat::of_path`；未知格式返回 `None`（拒绝打开）。
- `Document` 枚举增加只读查看器态：

  ```rust
  pub enum Document {
      Loaded { name: String }, Loading { name: String }, Failed { name: String, error: String },
      Viewer { name: String },   // 非 md 只读查看器（文本/图片），加载/成功/失败由 app.viewer 承载
      None,
  }
  ```

  app 新增 `viewer: Option<ViewerSession>`（会话状态：kind、文本模型/图片内容、加载/错误、缩放平移）。`open_document(path)` 按 `document_kind` 分派：Markdown → 现有 `switch_to`；Text/Image → `open_viewer(path)`（复用 `switch_to` 的清理序列：取消翻译/释放活文档与图片会话/重置缓存，再进入查看器态，不启动 Markdown 读盘/解析、不记 dirty、不读译文缓存）；`None` → 忽略/提示不支持。
- 页面分派（`workspace/panes.rs::render_body`）：`Document::Viewer` 时不看 `layout`/`page_locked`，只渲染查看器页（文本或图片）+ 只读状态栏；不挂大纲；文本查看器的只读查找走现有查找条。`main_view = Document`、`document_path = Some(path)` 照常（侧栏联动/面包屑/最近/标题栏走现有）。
- 只读门控：新增查询 `App::is_read_only_viewer()` / `Document::is_markdown()`。所有 Markdown 专属入口按它隐藏或拒绝：更多菜单（源码/分栏/预览/编辑/翻译/导出）、顶栏锁/布局控件、保存/另存为/新建等（按现有菜单门控代码收口一个谓词）、快捷键（Ctrl+1/2/3、Ctrl+S、Ctrl+T、锁切换等）、未保存确认（查看器永不 dirty）、新建/块快捷键、右键菜单、大纲/状态栏字数与翻译进度。窗口标题：`文件名 — Aimio`（不加 `*`）。
- 切换离开查看器：清理查看器会话与图片缓存（同 `switch_to` 清理项），回到其他页面不遗留。

### D6 文本/代码只读查看器（Q-228）

- **加载**（后端 `aimio-workspace::viewer` 或 `document` 扩展，零 UI）：`load_text_view(path) -> Result<String, ViewerError>`；上限 `TEXT_VIEW_MAX_BYTES = 5 MiB`（超限 `TooLarge`），严格 UTF-8（失败 `NotUtf8`，提示可换默认程序打开），去 UTF-8 BOM；`\r\n` 保留原文按现有源码编辑器方式布局，错误分类 `Io(String)`。后台线程读盘 + `ui.waker()`，先出骨架；切文档按代次丢弃在途结果（规范 12）。
- **视图**：复用源码编辑器只读路径（`editor/view`：`source_editor.readonly` 已有）：行号槽 + 等宽字体（代码字体，随 Phase-27 的代码字体设置）+ 软折行（`aimio-editor::layout` 现有）+ 窗口化可见行 + 选区/复制 + 只读查找（Ctrl+F 复用源码查找条，不提供替换）。
- **内容与高亮**：文本装入只读 `EditorState`；高亮语言按扩展名映射（核心 `render::highlight` 语言表：已知语言按语言词法；md 仅走 Markdown 文档不在此；未知纯文本色）；行号/折行/滚动与现有一致。不启用任何编辑/撤销/IME 输入命令；只读模式下 `Ctrl+C`/`Ctrl+A`/查找/滚动/选择可用。
- **页面外壳**：查看器页不挂大纲/翻译/预览布局切换；底部状态栏由查看器页自绘只读分支（显示「只读 · N 行」，不显示字数/翻译进度；实现期定稿）。
- **错误态**：读失败/过大/非 UTF-8 → 既有错误页样式 + 说明 + 「用默认程序打开」按钮（复用 `open_in_default_app`）+ 返回；不 panic。

### D7 图片只读查看器（Q-229）

- **加载**：后台读字节（上限 `IMAGE_VIEW_MAX_BYTES = 256 MiB`，参照 Winc/plinth）→ `decode_bytes_scaled_raw(..., Some(ScaleTo{长边上限}), &CpuiCodec)`（PNG/JPEG/WebP/GIF/SVG；SVG 光栅；GIF 保留多帧）；错误分类 `TooLarge`/`Decode`/`Io` → 错误页（同 D6 带「用默认程序打开」）。大图按视口/长边上限（约 2560，参照 lightbox）缩解码，放大超清晰度时后台按新尺寸重解码（沿用 lightbox 高清策略，单张 ≤ 约 26 MB）。
- **视图**：整页主题画布（无遮罩，文档页而非浮层）；图片居中绘制（扁平、无阴影/底色，沿用 ADR-0021）；初始「适应窗口」：`fit = min((vw−96)/w, (vh−96)/h)` 且不超过 1.0（小图 100% 居中）；缩放范围 10%~800%（滚轮/Ctrl+滚轮/`+`/`-`/`0` 复位），`Ctrl+0`/双击恢复适应；放大超视口可按住拖动平移（滚轮缩放或平移按现有 lightbox 口径）；缩放/平移几何为纯函数放后端（`aimio-markdown::media::image::viewer` 或 `aimio-workspace::viewer`，零 UI、单测覆盖）；GIF 播放（复用 `GifPlayer`，`reduce_motion` 停首帧）；SVG 放大按需重光栅。
- **状态栏**：显示图片尺寸/缩放比例（如 `1920×1080 · 100%`）与「只读」；隐藏 md 状态栏项。
- **不做**：旋转/裁剪/上一张下一张/幻灯片/远程图片/缩略图条。

### D8 后端归属（standards/11）

| 能力 | 归属 |
|---|---|
| 格式类别/扩展名/`of_path`/默认显示 | `aimio-config::display` |
| 扫描/目录/过滤/可见树/计数 | `aimio-workspace`（`scan`/`dir_view`/`filter`/`document`） |
| 文档类型分派、文本查看读取与上限、图片字节读取与上限 | `aimio-workspace::document` / 新增 `viewer` 模块（纯函数 + 文件 IO；不碰 UI） |
| 文本只读模型/折行/高亮/查找 | `aimio-editor`（已有；补只读语言选择与只读查找） |
| 图片解码/缩放适配/GIF | `aimio-markdown::media::image`（已有；补 fit/zoom/pan 纯几何与本地字节入口如缺） |
| 设置弹窗、查看器页绘制、门控、缩略缓存会话 | `aimio-app`（UI 适配与编排） |
| 卡片/列表/根视图/快速打开/最近 | `aimio-gallery` / `aimio-workspace`（已有模块扩展） |

不新增 crate、不新增第三方依赖（PDF 留待下一轮评估）。

### D9 缓存与失效

- 显示格式变更：`scan_epoch += 1` → 可见树、宫格卡/列表/快照/预取按既有代次重建（缩略图内容缓存可保留）。
- `dir_view` 节点版本升 5，旧目录缓存自动重读。
- 图片缩略缓存键含 mtime/size/目标宽；离开目录或工作集回收时按既有回收策略释放。
- 切换文档（含进入/离开查看器）清查看器会话/图片会话缓存（同 `switch_to` 清理）。

### D10 实现后记（2026-12-28，Q-227~Q-229，2026-12-29 所有者验收通过）

- 所有后端纯逻辑落点与 D8 一致：`aimio-config::display`（`ContentFormat`/`FormatCategory`/`DEFAULT_DISPLAY`/`of_path`）、`aimio-workspace::{scan, dir_view, filter, quick_open, viewer, document}`（`DocumentKind`/`ViewerError`/`load_text_view`/`load_image_view_bytes`；`dir_view` 节点版本 5）、`aimio-gallery::{index, workspace_view}`（多格式卡片/列表/计数、纸源仅 md、`entries_from_listing` 等带 `formats`）、`aimio-editor::{highlight, model}`（`Highlights::sync_for` 语言切换整份重算、`EditorState::highlight_language`/`set_highlight_language`）、`aimio-markdown::media::image::viewer`（fit/zoom/pan 纯几何与单测）。
- app 适配：设置 › 显示按钮 + 弹窗（`settings_display.rs`，弹窗 key `settings-display-formats`，勾选即写配置并 `scan_epoch += 1`）；图片卡缩略 `gallery/thumb/image.rs`（后台解码 + `ScaleTo::Width(卡宽)`、缓存随 `ThumbStore`、失败/未就绪画图片类型占位）；文本/代码占位卡复用 `render_placeholder_kind`。
- 查看器：`workspace/viewer/{mod,text,image}.rs`——`open_document`/`switch_to` 按 `document_kind` 分派；`ViewerSession { kind, state: Loading|Text|Image{content, scale, fit, pan, drag, last_click}|Failed }` 后台读盘+解码走 `ui.waker()`，帧首 `poll_viewer_load` 校验代次/路径；同路径短路对查看器失败态不短路（可重试）；切换文档清理会话并关闭查找条；文本查看器复用 `render_editor_pane` + `source_editor.readonly`（只读查找不显示替换开关：`render_find_bar` 增加 `allow_replace`）；图片查看器自绘视口画布（图片元素为装饰，按下/滚轮/键盘用原始输入判定）、以指针为锚缩放、双击自计时（图片层遮挡点击归属）或 `Ctrl+0`/`0` 复位、`+`/`-` 步进；底部只读状态栏自绘。
- 只读门控：`App::is_read_only_viewer()` / `is_text_viewer()`；顶栏隐藏锁与翻译组；`more_menu` 仅保留「打开文件」；`shortcuts::handle_actions` 对查看器仅放行打开/添加文件夹/侧栏/设置/文本查找，其余（保存/另存/新建/导出/布局/翻译/替换/块命令等）忽略；`editor_visible` 与右键命令门控保持不变（查看器不进入）；`unsaved` 不会触发（dirty 恒 false）；不影响 Markdown 页面行为。
- 偏差与取舍：① 图片初始即按 `ScaleTo::Edge(2560)` 单档解码（与 lightbox 高清档同口径），未实现「放大超过清晰度再后台二次重解码」——SVG 核心光栅自身封顶 2× 固有尺寸/单边 4096/8M 像素，查看器放大到 800% 时按该档绘制；② 图片状态栏按 `宽 × 高 · 缩放%`（D7 示例一致）；③ 文本状态栏显示行数而非文件大小；④ 图片查看器不做按钮缩放控件（滚轮/键盘 `+`/`-`/双击/`Ctrl+0`）；⑤ 「用默认程序打开」按钮复用 `workspace::reading_base::open_in_default_app`；⑥ 图片滚轮/拖动/键盘以窗口原始输入判定（不依赖被图片层遮挡的 hover 归属）。

## 数据与接口定义

```rust
// aimio-config::display
pub enum ContentFormat { Md, Txt, Code, Image }
pub enum FormatCategory { Document, Code, Image }
impl ContentFormat {
    pub const AVAILABLE: &'static [ContentFormat] = &[Md, Txt, Code, Image];
    pub const DEFAULT_DISPLAY: &'static [ContentFormat] = &[Md];
    pub fn category(self) -> FormatCategory;
    pub fn extensions(self) -> &'static [&'static str];
    pub fn of_path(path: &Path) -> Option<ContentFormat>;
}

// aimio-workspace::document | viewer
pub enum DocumentKind { Markdown, Text, Image }
pub fn document_kind(path: &Path) -> Option<DocumentKind>;
pub const TEXT_VIEW_MAX_BYTES: usize = 5 * 1024 * 1024;
pub const IMAGE_VIEW_MAX_BYTES: usize = 256 * 1024 * 1024;
pub enum ViewerError { TooLarge { limit: usize }, NotUtf8, Io(String), Decode(String) }
pub fn load_text_view(path: &Path) -> Result<String, ViewerError>;
pub fn load_image_view_bytes(path: &Path) -> Result<Vec<u8>, ViewerError>;

// aimio-markdown::media::image::viewer（图片查看几何纯函数）
pub const MIN_SCALE: f32 = 0.1;  pub const MAX_SCALE: f32 = 8.0;  pub const FIT_MARGIN: f32 = 48.0;
pub fn fit_scale(content: (f32, f32), viewport: (f32, f32)) -> f32;
pub fn clamp_scale(scale: f32) -> f32;
pub fn wheel_scale(scale: f32, scroll: f32) -> f32;
pub fn zoom_around(scale: f32, pan: (f32, f32), pointer_rel: (f32, f32), next_scale: f32) -> (f32, f32);
pub fn clamp_pan(pan: (f32, f32), content: (f32, f32), viewport: (f32, f32), scale: f32) -> (f32, f32);
pub fn image_rect(content: (f32, f32), viewport: (f32, f32), scale: f32, pan: (f32, f32)) -> (f32, f32, f32, f32);
```

（实现期定稿：`ViewerError::Unsupported` 改为 `Decode(String)`——未开放格式在 `document_kind` 已返回 `None` 拒绝，图片解码失败原因归 `Decode`；图片读取入口按「读字节 + 查看前上限校验」命名 `load_image_view_bytes`，解码仍走核心 `decode_bytes_scaled_raw`。）

## 验收

- 核心/后端单测：`ContentFormat` 序列化/宽容/`of_path` 全表；默认 `[Md]`；`document_kind`；filter/scan/dir_view 多格式树与计数；quick_open/recent 多格式；文本加载上限/UTF-8；图片 fit/zoom/pan；字表与 `file_kind` 一致。
- app Harness：设置弹窗打开/分组/勾选写配置并刷新树与卡片；空选空态仍工作；多格式侧栏/宫格/列表（图片卡缩略图、文本占位卡、计数、纸源只 md）；快速打开/最近/对话框过滤；打开 txt/code 为只读查看器（不可编辑、可选复制、Ctrl+F 查找、高亮按语言）；打开图片为查看器（适应、缩放、平移、GIF、错误态）；只读门控（更多菜单/快捷键/保存/翻译/布局/大纲不出现不响应）；切回 md 正常；错误态（过大/非 UTF-8/坏图片）。
- 对应 Phase-28 验收场景 A1~A12 逐条执行，结果记 `report.md`。

## 风险

- 扫描口径放宽会改变既有 md 工作区的扫描树/目录缓存/纸源/计数与多个既有测试断言（全量测试回归 + 先改断言口径）；可见树中被取消勾选格式的文件不得泄漏进侧栏/宫格/计数。
- 图片缩略图内存/性能：限可见行 + 下一行、后台解码、尺寸限额、代次失效；不能阻塞 UI 帧（规范 12）。
- 文本大文件/编码：上限与骨架先出；非法 UTF-8 错误态；行号/折行沿用现有编辑器。
- 只读门控遗漏会误触保存/编辑：集中谓词 + 菜单/快捷键/状态栏行为测试。
- 向后兼容：新配置值被旧版本读取按宽容跳过；`NODE_VERSION` 使旧目录缓存重建（可重建）；新格式默认不勾避免升级后资料库突增文件。
- 图片解码器无 BMP/AVIF/HEIC/TIFF：这些不在图片类、不显示，防止「显示了打不开」。

## 待决问题

- 无（所有者 2026-12-28 五项已确认；实现期细节按本稿默认，超出范围记 backlog）。
- 后续：PDF 查看下一轮单独立项（系统渲染器/依赖/书签/缩放/搜索等）；图片查看器多图切换、文本缩略预览、纸源纳入图片另行评估。
