# Q-244 宫格缩略图统一管线（缩略图部门）

- 状态：已完成并合入 `main`（2026-12-30；所有者实机验收通过「可以用，像素够用了」；含前纸横版档位修正）
- 触发：Q-243 修预算口径后，所有者实测「窗口拉大拉小后全部显示不出、鼠标走过仍闪烁、静止 CPU 狂转」，
  要求从根上梳理缩略图卡片实现，设统一「缩略图部门」：所有卡片缩略内容经它压成低清小位图再上屏。
- 上下文：[Q-243](../roadmap/00-roadmap.md)、[gallery-cards](../ui/gallery-cards.md)、
  [规范 12](../standards/12-interaction-first.md)、[ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md)

## 1. 现状问题（为什么不是补丁能了结）

1. **两套缩略实现**：文档卡/文件夹前纸每帧在卡片里用 `LayoutCache`+`Scene`+`CpuiPaint` 重排重绘矢量缩略
   （CPU 重、常驻 `RichDoc`+`LayoutCache`、含图片时每帧新建 `cpui::Bitmap` key）；图片卡另走 `ImageThumbs`
   后台解码（目标宽按卡片宽最多 1024，窗口缩放就重解码）。
2. **预算与生命周期失控**：图片卡覆盖旧 `content` 时不扣旧字节（缩放一次漏一笔 → 假超预算 → 逐出↔重解码死循环，
   CPU 多线程狂转、卡片闪烁）；GIF 缩略走全帧解码（如 110 帧 × 每帧 RGBA，拖慢且内存暴涨）；
   尺寸随卡片宽浮动导致窗口拖动反复全量重解码。
3. **每帧重活**：缩略图是展示用低清内容，却按正文尺寸/矢量逐帧排版，窗口缩放还触发重排/冻结/补帧预算等补丁链。

## 2. 目标（统一缩略图部门）

一个模块（`crates/aimio-app/src/gallery/thumb/`）独占「卡片缩略图」的全部职责，卡片只贴图：

- **统一产物**：所有卡片缩略内容（Markdown/文档、文件夹前纸、图片、GIF、SVG、未来的新类型）统一产出
  **低清 RGBA 小位图**（`cpui::Bitmap`）；卡片缩略区只 `contain` 贴这张位图 + 骨架/占位。
- **固定低清档**：文档卡位图固定 `256×288`、文件夹前纸横版条带 `256×160`（贴图时按可见条带宽等比缩放、
  顶对齐裁切）、图片位图按宽 `256` 等比缩放（GIF 只取首帧）。
  与卡片显示尺寸、窗口宽度、DPI 解耦：**窗口拉大拉小只缩放这张位图，不再重解码/重排版**。
- **最小内存占比**：统一按实际位图字节（`w*h*4`）记账，总预算 32 MB、条数上限 256，LRU 淘汰（本帧使用保护）；
  覆盖/替换先扣旧再计新；切目录/离开宫格/切列表原地清空；文档缩略不再常驻 `RichDoc`（栅格化后即释放，
  仅远程徽标未决的文档暂留前缀模型重试）。
- **文档缩略离屏栅格化**：后台线程只读文件前缀 + 解析 `RichDoc`（现有 `prefetch`）；UI 帧按预算（每帧 ≤2 张）
  用 cpui `Offscreen`（固定档位 target 各一槽复用：文档 256×288 / 前纸 256×160）套现有 `LayoutCache`+`Scene`+`CpuiPaint` 画一次成位图，
  之后所有帧只贴图。主题/字体/阅读排版偏好变化（渲染键变化）→ 整缓存作废重建。
- **图片缩略**：后台线程统一 `decode_thumb`（新增核心 `decode_thumb_scaled_raw`：PNG/JPEG/WebP 缩放解码、
  SVG 按 256 宽光栅、**GIF 只解首帧**），同时最多 4 个在途；文件 stamp 节流（1s）变化才重解。
- **静止零开销**：缩略图就绪后不再有任何 `request_repaint`/每帧重排；骨架不预约动画帧；淡入 180ms 有终态。
- **兼容旧行为**：骨架→淡入、转场期间延后（只骨架）、切目录清空取消在途、mtime 失效、
  可见窗口加载 + 保留缓冲回收（文档）、窗口拖动冻结预取任务（现有行为保留）、缩略图不抢命中、
  远程徽标在文档缩略中显示（离屏栅格化带 `RemoteImages` 轮询，未决时按帧预算重试）。

## 3. 实现落点

| 文件 | 职责 |
|---|---|
| `aimio-markdown/media/image/thumb.rs` | 新增 `decode_thumb_scaled_raw`（GIF 首帧缩略解码，其余复用 `decode` 缩放解码；`decode.rs` 保持 ≤600 行） |
| `gallery/thumb/parse.rs` | 从旧 `state.rs` 抽出文档前缀读取/解析/`build_thumb_rich`（后台线程用） |
| `gallery/thumb/scale.rs` | 固定低清档常量（文档 `THUMB_W=256`/`THUMB_H=288`、前纸 `FOLDER_THUMB_W=256`/`FOLDER_THUMB_H=160`）、`ThumbVariant`、`ThumbParams::at`、`render_key` |
| `gallery/thumb/base_render.rs` | 文档缩略绘制核心 `render_document`（离屏 UI 上走正文同管线；产出缩略内无障碍节点） |
| `gallery/thumb/raster.rs` | 离屏栅格化：按档位复用 `Offscreen` target + `Context`，`RichDoc` → RGBA 位图 + a11y 节点 |
| `gallery/thumb/state.rs` | 统一 `ThumbStore`：单缓存表（文档/图片同表）、预算与 LRU、删旧的矢量渲染/`ImageThumbs` 双轨 |
| `gallery/thumb/state_doc.rs` | 文档条目的后台结果落地、预取缓存管理（mtime 校验/窗口回收）与离屏栅格化入口 |
| `gallery/thumb/image.rs` | 图片缩略后台解码任务（固定 256 宽、GIF 首帧、stamp 节流） |
| `gallery/thumb/draw.rs` | 缩略区贴位图（文档/图片 contain；文件夹前纸按宽贴顶裁切；缩略内 a11y 映射）与类型/异常占位 |
| `gallery/thumb/prefetch.rs` | 文档后台预取线程（保留现有任务窗口/取消/stat 校验）；仅 md/未登记文本入队，图片/文本占位不经解析 |
| `gallery/card/mod.rs` | 卡片缩略区消费 `ThumbStore` 位图；命中层压到缩略层之上（稳定整卡点击目标） |
| `gallery/snapshot.rs` | 转场快照贴位图/骨架，不触发栅格化（`allow_raster=false`） |

## 4. 取舍与边界

- 不追求高清：固定 256 像素宽位图，放大到更大的卡片时允许变软（展示用缩略图可接受）。
- 不回退成「文档缩略直接截屏卡片」：仍用正文同管线排版（排版/颜色正确，见 ADR-0009/0016）。
- 不为缩略图引入压缩格式存储：RGBA 位图直接给 cpui `ui.image`，但尺寸固定且小（单张 ≤ 288 KiB）。
- 删除旧的 `ThumbDoc/RichDoc` 常驻缓存、`LayoutCache` 常驻、`frozen/reflow_budget` 冻结重排链、
  `ImageThumbs` 独立缓存；相关测试按新口径更新。

## 5. 验证

- 核心：`decode_thumb_scaled_raw` 只解 GIF 首帧并按宽缩放；查看器/阅读页全帧解码不变。
- 统一 store：22 张 1280×820 SVG 同屏稳定（Q-243 回归保留）；窗口尺寸变化（不同 `area`）不触发重新解码；
  GIF 110 帧文件夹打开只解码首帧；预算真实字节、覆盖替换不漏扣、逐出不会反复重拉当前帧；
  文档缩略位图化后贴图且不再每帧排版；静止帧无 `repaint`。
- 全量 `cargo test --workspace`、`cargo fmt --check`、`cargo clippy -D warnings`、`check-size`/`check-secrets`。
- 实机：所有者打开本机 ArcMD 图片文件夹（大量 SVG/PNG/GIF），拉大拉小窗口、鼠标划过、静止观察 CPU。
  - 结果（2026-12-30）：统一管线验收通过（闪烁/CPU 狂转消失、低清像素够用）；所有者指出文件夹卡前纸缩略图只有纸张中间一小块 → 前纸改用 `256×160` 横版条带档位（`ThumbVariant::FolderFront`，贴图按条带宽等比缩放、顶对齐裁切）后复验通过。
