# Phase-3 W3 设计稿：Mermaid 子集 + SVG 子集 + GIF 首帧 + 远程图片

- 状态：W3 实现完成（2026-12-15；自动化测试与 perf 通过，待所有者实机目测验收）
- 日期：2026-12-15
- 关联：[Phase-3 合同](../../plans/phase-3-markdown-upgrade.md) · [W0 设计稿](00-w0-foundation.md) · [W1 设计稿](01-w1-code-block.md) · [W2 设计稿](02-w2-math.md) · [ADR-0004](../../adr/ADR-0004-self-built-markdown-upgrade.md) · [02-app-modules](../../../architecture/02-app-modules.md) · [standards/02 附录 A](../../standards/02-coding.md) · [standards/03](../../standards/03-security.md) · [standards/10](../../standards/10-ui-delivery.md)
- 何时读：维护 Mermaid 图表渲染 / 本地图片（SVG/GIF）/ 远程图片下载缓存前

## 1. 范围与不变式

合同 W3：

1. 自研 Mermaid 高频子集（先 flowchart + sequence，可选 pie；参考/适配 plinth diagram 布局算法，
   Apache-2.0，直接画在 cpui `canvas`/文本上）；后台线程/按源码·亮暗·宽度缓存；失败显示
   错误原因 + 源码；不引 pele-rs / resvg。
2. 本地 SVG 图片：`roxmltree` 解析 + cpui canvas 基础元素子集（rect/circle/ellipse/line/
   polyline/polygon/path/text 与基础 fill/stroke/transform），外链/脚本/CSS 忽略，子集外回退
   占位提示。
3. GIF：`gif` 解码首帧 → `Bitmap::from_rgba`。
4. 远程图片：`aimio-update` 新增下载模块（复用 ureq 与代理检测；20s / 5 重定向 / 20MB 上限；
   仅 http/https），磁盘缓存 `<cache>/remote-images/<hash>.img` 原子写、30 天未用清理、200MB LRU、
   残片清理、会话去重失败不重试；进入可见块触发下载，完成唤醒重绘；alt 题注。

不变式：

- 不新增其他 crate；`gif` / `roxmltree` 从 `aimio-app [dev-dependencies]` 移入 `[dependencies]`
  （W0 已准入并锁 `Cargo.lock`）；不改配置 schema。
- **网络红线**：远程图片下载只在 `aimio-update`（ureq + 代理）；`aimio-app` 只消费缓存文件字节/
  位图，不直接发网络请求。仅 `http://` / `https://`。
- `aimio-md` 不改：Mermaid 仍是 `NodeKind::Code { lang: Some("mermaid") }`，图片仍是
  `NodeKind::Image` / 段落内图片。
- 颜色/尺寸只走 `document_theme`（新增 `DiagramSpec` / `DiagramColors`，亮暗两套）；公式与代码块
  现有行为零回归。
- 来源纪律：Mermaid 解析器适配自 plinth-markdown `src/mermaid.rs`（Apache-2.0，文件头保留
  声明，裁剪到 flowchart/sequence/pie 子集）；布局算法参考 plinth-typeset `diagram.rs` 思路
  自研（不复制其 plinth-render 模型）；若复制 helper 片段保留 Apache-2.0 文件头声明。

## 2. Mermaid 子集边界与错误

**支持图类型**（首行关键字，忽略 `%%` 注释与空行；支持 `---` front matter 的 `title:`）：

- `graph` / `flowchart`（`direction`: TD/TB/LR/RL/BT）；
- `sequenceDiagram`；
- `pie`（可选 `showData` / `title`）。

不支持图类型（`stateDiagram`/`classDiagram`/`erDiagram`/`gantt`/`mindmap`/`gitGraph`/
`sankey`/`xychart`/`quadrantChart`/`timeline`/`kanban`/`radar`/`packet`/`journey` 等）→
错误：不支持的图类型 + 源码回退。

**flowchart 语法**（自 plinth 解析器适配）：

- 节点：id + 形状 `[]` / `()` / `([])` / `[[]]` / `[()]` / `(())` / `((()))` / `{}` / `{{}}` /
  `>]` / `[/ /]` / `[\ \]` / `[/ \]` / `[\ /]`；标签支持 `"引号"`、`<br>`、`\n`、实体
  `#quot;` 等；`A & B --> C & D` 节点组；`:::class` 后缀忽略。
- 连线：`---` / `-->` / `-.->` / `==>` / `~~~`（隐藏）及反向线头 `<--`、`o--`、`x--`；
  标签 `-->|label|` 与 `-- label -->`；链式 `A --> B --> C`；同节点自环。
- `subgraph 标题`/`subgraph id [标题]` … `end`（分组框）；`classDef/class/style/linkStyle/click/
  direction/accTitle/accDescr` 指令忽略。
- 上限：连线数 > 500（`MAX_EDGES`）→ 错误回退；源码 > 64KB → 错误回退。

**sequenceDiagram 语法**（自 plinth 解析器适配）：

- `participant A as 名称` / `actor A as 名称`、`autonumber`、`title`；
- 消息：`->>` / `-->>` / `->` / `-->` / `-x` / `--x` / `-)` / `--)` / `<<->>` / `<<-->>`，
  `A->>+B: 文字`（激活）/ `-`（去激活），`activate/deactivate A`；
- 注释：`Note over A,B: 文字` / `Note left of A: …` / `Note right of A: …`（大小写不敏感）；
- 框：`loop|alt|opt|par|critical|break|rect` … `else|and|option` … `end`；
- 忽略 `box/create/destroy/links/link/properties/details`。

**pie 语法**：`pie [showData] [title …]`、`title …` / `showData`、`"名称" : 数值`（`>= 0`）。

**错误集合**（`MermaidError`，失败整块回退）：

- `Empty`（空内容）；
- `UnsupportedDiagram(String)`（图类型不在子集；附关键字）；
- `ParseFailed(String)`（首行无法识别/无有效图内容/结构缺失，附原因）；
- `TooManyEdges`（flowchart 连线 > 500）；
- `TooLong`（源码 > 64KB）。

失败 UI：一行错误提示（⚠ + 本地化原因，caption 色）+ `code::render_fallback` 源码卡片。
错误也进缓存（避免每帧重复解析）。

## 3. 文件结构

### 3.1 Mermaid（`preview/mermaid/` 目录取代 `mermaid.rs`）

| 文件 | 职责 |
|---|---|
| `mermaid/mod.rs` | `render_block(ui, source, colors, locale, cache)`：取可用宽度、缓存查找/布局、居中 canvas、失败显示错误 + 源码卡片；`MermaidCache`（LRU 64，键 = source + dark + 可用宽度 + 页面底色） |
| `mermaid/parse/` | 解析器（plinth-markdown `mermaid.rs` 适配，Apache-2.0 声明）：`mod.rs` 公共/错误/分派，`flow.rs`/`sequence.rs` 子集；`parse -> Result<Diagram, MermaidError>` |
| `mermaid/layout.rs` | 公共：`DiagramLayout { width, height, scale, items: Vec<DrawItem> }`、`DrawItem`（Fill/Outline/Polygon/Lines/Text）、标签测量与折行（用 `FontSystem`）、颜色取 `DocumentColors.diagram`、`layout(diagram, colors, available, system) -> DiagramLayout` 分派与自适应缩放 |
| `mermaid/flow.rs` | flowchart 布局与绘制项：分层（DAG 最长路径 rank，环/不可达节点安全处理）、层内排序、四方向坐标、子图框、节点形状绘制、连线裁剪 + 箭头/虚线/线标签、自环 |
| `mermaid/sequence.rs` | 时序图布局与绘制项：参与者框/生命线、消息箭头与文本、激活条、注释、loop/alt 等框与分隔线、autonumber、title |
| `mermaid/pie.rs` | 饼图布局与绘制项：扇区多边形、标题、图例（色块 + 名称 + showData 数值） |
| `mermaid/paint.rs` | `DiagramLayout` → cpui `Painter`（含缩放 `scale`：坐标 × scale、字号 × scale、线宽 × scale；文字 ascent 换算左上角） |
| `mermaid/tests.rs` | 解析/布局/缓存单测 |

颜色与尺寸（`preview/diagram_theme.rs` 新增，经 `document_theme` 重导出）：

- `DiagramSpec`（`TYPOGRAPHY.diagram`）：字号、边标签字号、节点 padding、圆角、间距、层间距、
  边距、线宽、子图 padding、标签折行宽、时序行高/激活条宽、饼图半径与图例色块等几何常量。
- `DiagramColors` 挂 `DocumentColors.diagram`（亮/暗两套）：`node_fill`、`node_border`、
  `edge`、`cluster_fill`、`cluster_border`、`note_fill`、`note_border`、`frame`、
  `palette: [Color; 6]`（饼图扇区）；文字复用 `DocumentColors.text` / `caption`。
- `DocumentColors` 增 `is_dark: bool`（供缓存键与文档主题判断使用）。

布局细节：

- **flowchart**：节点标签按最大宽 140px 折行（字宽用 `FontSystem::measure`，行高 =
  `size * 1.4`）；节点框尺寸按标签 + padding（形状按圆/菱形等略加宽）。层（rank）：
  去掉回边后按最长路径；无入边/不可达节点 rank 0；层内按首次出现顺序。垂直方向（TD/TB/BT）
  每层一行、水平居中排布；水平方向（LR/RL）每层一列。层间距 `layer_gap`、节点间距 `node_gap`。
  子图：成员节点包围盒 + `cluster_pad`，标题画在框内左上；外框在节点/连线之下。
  连线：从源节点矩形边界到目标节点矩形边界裁出锚点（沿中心连线方向），生成 1~2 段折线/平滑
  曲线（采样点 ≤ 24）；箭头按 `Head`（Arrow 实心三角 Polygon / Circle 空心圆 / Cross 叉）；
  线型 Solid/Dotted（dash 2-2）/Thick（宽度 2x）/Hidden（不画）；标签画在连线中点，带
  `page_bg` 小圆角底避免压线（`page_bg` 取 `ui.theme().background` 或由 `DocumentColors`
  提供页面底色字段，实现时定）。
- **sequence**：参与者框宽 = max(label_w + 24, 72)、高 = label_h + 16（actor 画小人/人形
  标记或不同底色）；列 x：相邻基线间距满足框宽，再按消息/注释文本宽度向右扩张列距（保证
  跨列消息文本 `text_w + 24` 放得下）。y 从上到下：title → 参与者框 → 事件行；消息行高 34，
  注释行高 28，frame 标签/分隔线占位。生命线为竖直虚线（从框底到底部）；涉及 `+`/`-` 或
  `activate` 的参与者画激活条（宽 8，窄圆角矩形）。消息箭头实线/虚线 + 箭头样式（Filled 实心
  三角、Open 开放箭头、Cross 叉、Plain 无箭头）；自消息画向右小环；`autonumber` 在消息文本
  前加序号。frame 包围事件范围（从 Begin 到匹配 End，按参与列范围取左右边界），左上角标签
  `[kind label]`，Divide 画水平虚线 + 标签。Note 按 side 画在对应列上方/左侧/右侧的填色框。
- **pie**：圆半径 72、中心左侧；扇区从 12 点顺时针按比例画多边形（每扇区弧段 ≤ 48 步）；
  右侧图例纵排：色块 10×10 + 名称（showData 时名称: 数值/百分比）；标题居中在顶部。

### 3.2 图片（`preview/md_image/` 目录取代 `md_image.rs`）

| 文件 | 职责 |
|---|---|
| `md_image/mod.rs` | `render_image(ui, base, url, alt, colors, remote, locale)`：解析来源（data URL / 本地 / 远程）；加载/缓存/绘制；`ImageCache`（本地/data，上限 32 / 64MB，文档目录变化清空）；`ImageContent { Bitmap(Bitmap), Svg(Rc<SvgDoc>) }` |
| `md_image/decode.rs` | base64、data URL 解析（png/jpeg/webp/gif/svg）、按魔数分派（PNG/JPEG/GIF/WebP/SVG）、GIF 首帧（`gif` crate → `Bitmap::from_rgba`）、本地文件读取（按扩展名/魔数，含 .gif/.svg） |
| `md_image/svg/` | `SvgDoc { width, height, items: Vec<SvgItem> }` 与 `parse(bytes) -> Result<SvgDoc, SvgError>`；`mod.rs` 类型/绘制/测试，`geom.rs` 颜色/长度/变换/路径解析，`parse.rs` 元素白名单/样式继承/输出项 |
| `md_image/remote.rs` | `RemoteImages` 会话（App 字段）：条目状态 `Pending/Ready/Failed`、后台线程 + `mpsc` + `ui.waker()`、失败去重不重试、缓存加载/解码、占位文案；`configure(proxy, cache_dir)` |

**来源与加载流程**：

1. `data:` → 解析 mime/base64 → 得到 bytes → 按魔数解码（SVG 走 `svg::parse`）；
2. 本地相对/绝对路径 → 读文件 bytes → 按魔数/扩展名解码（.gif 首帧、.svg 解析）；
   解码结果进 `ImageCache`（键 = 路径/URL 字符串；`base` 变化清空）；
3. `http://`/`https://` → `RemoteImages` 会话：
   - 先查磁盘缓存：`aimio_update::read_cached_remote_image(cache_dir, url) -> Option<Vec<u8>>`
     （命中即刷新 mtime 实现 30 天/LRU 语义）；命中则解码并置 `Ready`（坏数据 → `Failed`）；
   - 未命中且无会话条目 → 起后台线程（`std::thread`，禁 tokio）调用
     `aimio_update::fetch_remote_image(url, cache_dir, proxy)`；条目置 `Pending`，线程完成后
     发送 `Result<PathBuf, String>` 并 `waker.wake()`；
   - 渲染时 `Pending` 条目 `try_recv` 轮询：成功读文件解码 → `Ready`；失败/断开 → `Failed`，
     **本会话不再重试**；
   - `Ready` 绘制图片（与本地图片同样的居中、最大宽 680、等比缩放、alt 题注 12px）；
     `Pending` 显示「加载中…」占位；`Failed` 显示图标 + alt/url + 失败原因占位。
   - 仅当块进入可见渲染窗口（`render_image` 被调用）才触发下载；下载完成 `waker` 唤醒重绘。
   - 解码失败（非图片/超限/坏 SVG）统一走占位提示（`ImageLoadFailed`）。

**SVG 子集（`svg/`）**：

- 根 `<svg>`：取 `viewBox`（`min-x min-y w h`）或 `width`/`height`（剥离 `px`，支持裸数字；
  百分比/缺失回退 300×150）；绘制时按 `TYPOGRAPHY.image_max_width.min(available)` 等比缩放
  （只缩小不放大），canvas 居中绘制；alt 作 12px 题注。
- 支持元素：`svg`、`g`、`rect`、`circle`、`ellipse`、`line`、`polyline`、`polygon`、`path`、
  `text`（含 `tspan` 文本拼接；`text-anchor` 支持 start/middle/end 用测量宽度对齐）。
- `path` 子集：`M/m L/l H/h V/v C/c S/s Q/q T/t Z/z`（三次/二次贝塞尔采样折线 ≤ 24 段/曲线）；
  不支持 `A/a` 圆弧命令（遇到 → 回退占位）。
- 变换：`transform` 支持 `translate(tx[,ty])`、`scale(sx[,sy])`、`rotate(deg[,cx,cy])`、
  `matrix(a,b,c,d,e,f)`，沿 `<g>` 继承（2D 仿射矩阵；形状点变换后输出；线宽按平均缩放；
  文字支持平移/缩放，旋转角近似忽略或按矩阵位置定位，验收时调）。
- 样式：`fill`、`stroke`、`stroke-width`、`fill-opacity`、`stroke-opacity`、`opacity`、
  `fill-rule`（忽略，统一 NonZero）；支持内联 `style="fill:…;stroke:…"`；颜色解析
  `#rgb/#rrggbb`、`rgb(r,g,b)`、常用命名色、`none`/`transparent`/`currentColor`；继承沿 `<g>`；
  默认 `fill=black`、`stroke=none`、`stroke-width=1`。
- 忽略且安全：`title`、`desc`、`metadata`、`defs`、`linearGradient`/`radialGradient`/`stop`
  （仅定义，不引用）、`clipPath`/`mask`/`pattern`/`marker`/`filter`、`style`/`script`（不执行）、
  `symbol`；`<a>` 当分组透传子元素（忽略 href，不导航/不加载）。
- 子集外回退占位：`<image>`、`<use>`、`<foreignObject>`、未知元素，或
  fill/stroke 为 `url(...)` 渐变引用、存在 `A/a` 路径命令、坏 XML、超尺寸限制 →
  `SvgError::Unsupported(feature)`，`render_image` 回退占位提示（图标 + alt/url + 原因）。
- 已知简化：`<rect>` 的 `rx/ry` 圆角忽略（按直角框绘制）；路径曲线采样折线；文字不跟随旋转。
- 限制：元素数 ≤ 5000、总路径点数 ≤ 200_000、输入 bytes ≤ 4MB、viewBox/尺寸非正或 > 10000 回退；
  防病态文档。

**GIF 首帧（`decode.rs`）**：

- `gif::DecodeOptions::new()` + `set_color_output(ColorOutput::RGBA)`；`read_info(Cursor)`
  → 首帧 `read_next_frame()` → `frame.buffer`（RGBA）→ `Bitmap::from_rgba(frame.width,
  frame.height, rgba.to_vec())`（不播放动画，仅首帧；帧宽高 0 或 `w*h*4 > 64MB` 拒绝）。
- 支持本地 `.gif` 与 `data:image/gif;base64,...`（样本已含）。

**远程图片模块（`aimio-update/src/remote_image.rs`）**：

- 常量：`REMOTE_IMAGE_MAX_BYTES = 20MB`、`MAX_AGE = 30 天`、`MAX_CACHE_BYTES = 200MB`、
  `REMOTE_IMAGE_DIR = "remote-images"`；HTTP 用 `github::image_agent(proxy)`（全局 20s、
  5 重定向、应用代理）。
- `RemoteImageError { UnsupportedScheme, Http(String), Status(u16), TooLarge, Io(io::Error) }`。
- `cache_path(cache_root: &Path, url: &str) -> PathBuf`：`<root>/remote-images/<sha256(url) hex>.img`。
- `read_cached_remote_image(cache_root, url) -> Option<Vec<u8>>`：读文件成功则刷新 mtime 并返回
  bytes（文件 > 20MB 视为无效删除/忽略 → None）。
- `fetch_remote_image(url, cache_root, proxy) -> Result<PathBuf, RemoteImageError>`：
  校验仅 http/https（其他 `UnsupportedScheme`）；缓存命中直接返回；未命中：
  先 `prune_remote_image_cache(cache_root)`（清 `*.tmp*` 残片、删 mtime 超过 30 天的条目、
  按 mtime 从旧到新删到总量 ≤ 200MB）→ `create_dir_all` → `image_agent.get(url)` →
  校验 2xx（非 2xx 返回 Status）→ 检查 Content-Length > 20MB 直接 TooLarge → 流式读 + 写
  临时文件 `<hash>.img.tmp-<pid>-<seq>`，累计 > 20MB 中止 TooLarge → 写完后原子 rename
  到目标（覆盖旧缓存）→ 失败/中止删除临时文件；返回路径。
- `prune_remote_image_cache(cache_root)`（可带 `now` 参数的重载便于单测）：
  - 删除文件名含 `.tmp` 的残片（可能来自崩溃会话）；
  - 删除 `*.img` 中 mtime 早于 `now - 30 天` 的；
  - 剩余按 mtime 升序累计总量 > 200MB 时删最旧的。
  错误忽略（缓存清理永不影响渲染）。
- `aimio-app` 在 `RemoteImages` 首次使用/切换到某 URL 时只通过 `read_cached_remote_image` /
  `fetch_remote_image` 访问网络与缓存；`aimio-app` 不引入 ureq。

**会话与上下文接线**：

- `App` 新增：`mermaid_cache: mermaid::MermaidCache`、`remote_images: md_image::remote::RemoteImages`；
  `panes.rs` / `translate_view.rs` 与现有 `code_session`/`math_cache` 一起 take/restore。
- `CodeCtx` 新增字段：`mermaid: &'a mut MermaidCache`、`remote: &'a mut RemoteImages`；
  `CodeCtx::new` 增参；构造前 `remote.configure(effective_proxy(app), aimio_config::cache_dir())`。
- `md_view`：`mermaid::render_block(ui, value, colors, code.locale, &mut *code.mermaid)`；
  `md_image::render_image(ui, base, url, alt, colors, &mut *code.remote, code.locale)`（两处调用）。
- i18n 新增（zh/en 同步，含占位符）：
  `MermaidUnsupportedDiagram`（不支持的 Mermaid 图: {kind} / Unsupported Mermaid diagram: {kind}）、
  `MermaidParseFailed`（Mermaid 解析失败: {reason}）、
  `MermaidTooManyEdges`（Mermaid 连线过多）、
  `ImageLoading`（图片加载中…）、`ImageLoadFailed`（图片加载失败: {reason}）、
  `SvgUnsupported`（SVG 暂不支持: {feature}）。
- `md_window::estimate`：`Code { lang: mermaid }` 按 `DiagramSpec` 估高（约 240px 起），
  其余代码块不变。

## 4. 测试与验证

- **解析单测**（`mermaid/parse.rs` 或 tests）：flowchart 节点/形状/标签/边样式/`&`/subgraph；
  sequence 参与者/消息/注释/框/autonumber；pie 切片；不支持图类型 Err、空 Err、超长 Err、
  连线超 500 Err。
- **布局/缓存单测**（`mermaid` tests）：flowchart 宽高 > 0、4 方向、子图框与节点项数量、
  节点文字存在；sequence 事件越多高度越大、参与者列数；pie 扇区数 = 切片数；`MermaidCache`
  同键命中 `Rc::ptr_eq`、dark/width/source 分键、失败结果缓存、上限 LRU。
- **SVG 单测**（`md_image/svg.rs` tests）：rect/circle/ellipse/line/polyline/polygon/path/
  text 解析为项；transform translate/scale/rotate/matrix 坐标断言；style 属性与继承、
  颜色解析；忽略 script/style/defs；不支持元素/url 渐变/圆弧命令/坏 XML → Err；元素/点数上限。
- **GIF / 图片解码单测**（`md_image/decode.rs` tests，替换 W0 的依赖链接测试）：最小 GIF
  data URL 解码出 Bitmap 尺寸/像素；PNG/JPEG/WebP 魔数分派；SVG data URL base64 解析；
  非法 base64/未知 mime → None。
- **远程图片单测**（`aimio-update/src/remote_image.rs` tests，本地 TcpListener mock，不连外网）：
  - 非 http(s)（file/ftp/相对路径）→ `UnsupportedScheme`；
  - 200 成功 → 写入 `<hash>.img`、返回路径、内容一致；第二次命中缓存不再请求（mock 只监听一次）；
  - 响应 Content-Length 超限 → `TooLarge` 且不落盘；chunked 超限流式中止 → `TooLarge` 无残片；
  - 非 2xx → `Status`；重定向链（mock 302 → 目标）可用且最多 5 次由 `image_agent` 保证；
  - `prune_remote_image_cache`：清 `.tmp` 残片、删 30 天前旧条目、按 mtime LRU 删到 ≤200MB；
     - 原子写：缓存文件 rename 后无 `.tmp` 残留（超限/失败时清理残片）。
- **布局测试**（新 `tests/diagrams_images.rs`，离屏 Harness）：
  1. mermaid `flowchart LR`/`sequenceDiagram`/`pie` 块渲染为 canvas（aria label
     `mermaid: …`）且区域有墨迹；
  2. mermaid 不支持图（如 `classDiagram`）显示错误提示 + 源码文本（Label 含关键字/源码）；
  3. SVG data URL（rect+text）/本地 SVG 渲染 canvas 墨迹；不支持 SVG（如 `<image>`）显示占位
     提示文本；
  4. GIF data URL 渲染位图（`Role::Image` 或图像项存在）且不崩溃；
  5. 远程 URL 在无网络环境下显示占位且不崩溃（失败不重试：连续帧稳定）；如可行用本地
     TcpListener 在测试中走通下载→唤醒→显示。
- **样本与 shot**：更新 `xtask` 样本：图表段增 flowchart（形状/标签/subgraph）、
  sequenceDiagram、pie；图片段保持 SVG data URL/GIF data URL/远程占位；生成
  `tmp/shots/w3-mermaid-light.png` / `w3-mermaid-dark.png` / `w3-images.png` 供所有者目测。
- **性能**：`perf -- tmp/samples/long.md` 对比 W2（preview steady p50 1.2 / p95 1.8 / max 1.9ms），
  不破 16.7ms；Mermaid 缓存命中单测覆盖。
- **门禁**：fmt / clippy(`--offline --workspace --all-targets --locked -- -D warnings`) /
  check / test workspace / check-size / check-secrets（Git bash）。
- **文档同步**：本设计稿、architecture/02-app-modules、THIRD-PARTY-NOTICES（plinth diagram
  参考/适配）、roadmap、CHANGELOG、pages.md、CONTEXT；`gif`/`roxmltree` 迁移到 `[dependencies]`
  并在 standards/02 附录 A 确认已登记（无需改登记项）。

## 5. W3 验收记录

- [x] 单测 passed：Mermaid 解析/布局/缓存 5 例（`mermaid/tests.rs`）；SVG 5 例（9 类子集元素、
  transform/style 继承、相对路径命令与 matrix、子集外/坏 XML/上限）；图片解码 4 例（base64、
  GIF 首帧、SVG data URL base64/URL 编码、非法/子集外原因）；`aimio-update` 远程图片 5 例
  （非 http(s)、成功落盘+缓存命中不重复请求、Content-Length/流式超限无残片、非 2xx 与重定向、
  prune 残片/30 天/LRU）
- [x] 布局测试 `tests/diagrams_images.rs` 3 例 passed：Mermaid 三图 canvas 墨迹 + 不支持图
  错误原因与源码回退；本地 SVG 子集 canvas 墨迹 + GIF 首帧 + 子集外 SVG 占位；远程图片失败
  占位稳定、不崩溃
- [x] 离屏 shot：`tmp/shots/w3-mermaid-light.png` / `w3-mermaid-dark.png`（flowchart 形状/
  标签/subgraph、sequenceDiagram 消息/注释/loop 框、pie 图例与 showData、classDiagram 失败回退、
  本地 SVG 子集/GIF 首帧/远程占位）；`tmp/shots/w3-images.png`（图片段专项）
- [x] perf `long.md`（无图表）：preview open 17.8ms；steady p50 1.2 / p95 1.3 / max 1.5ms PASS
  （W2 基线 p50 1.2 / p95 1.8 / max 1.9；document open 18.0ms / steady p50 1.6 p95 3.1 max 4.0
  仍在预算内；Mermaid 缓存命中单测覆盖）
- [x] 门禁：fmt / clippy(`--offline --workspace --all-targets --locked -- -D warnings`) /
  check / test workspace / check-size / check-secrets 全绿
- [ ] 所有者实机目测（Mermaid 三图与失败回退、SVG/GIF、远程图片真实下载与代理链路、亮暗配色）
  — 待验收
- 证据分级：自动化测试 passed；perf passed；shot 已生成；远程图片真实网络/代理链路 not run
  （待所有者实机验证，模块级用本地 mock server 覆盖协议/超限/重定向/清理）；所有者实机目测
  not run（待验收）；`govern verify` 既有历史失败项与本轮无关。
