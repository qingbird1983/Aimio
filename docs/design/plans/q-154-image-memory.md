# 方案：Q-154 图片按显示尺寸解码与内存缓存收敛

- 状态：已验收（所有者实机验收通过，2026-12-17：内存目测减半以上、卡顿基本消失）
- 日期：2026-12-17
- 关联：[research/19 内存占用排查](../research/19-memory-image-audit-2026-12-17.md) · [Q-145 缩略图预取与缓存释放](q-145-gallery-thumb-prefetch.md) · [Phase-7 矢量缩略图](phase-7-gallery-vector-thumbnails.md)
- 何时读：改 Markdown 图片解码 / 缓存 / lightbox、核对内存验收数据时。

## 1. 目标与边界

在保留宫格矢量缩略图（本项目强项）与正文排版的前提下：

1. 图片常驻内存从「原始分辨率 RGBA」改为「当前显示所需尺寸的 RGBA」，并封顶（8M 像素/张）；
2. 本地图片读取/解码移出 UI 线程，首帧未就绪先占位，完成后唤醒重绘；
3. 多份缓存预算收敛、按目标尺寸分键，不再有无限容量的 `oversized` 槽；
4. lightbox 放大仍清晰：打开时后台补解码高清（长边 ≤2560），关闭即释放；
5. 不改动 SVG 矢量链路（本来只是 XML 文档，体积小）与缩略图预取/布局过渡机制。

不做：不引入新依赖（沿用 cpui::Bitmap + png/jpeg/webp/gif）；不做图片磁盘缓存重构；
不做矢量缩略图布局缓存（实测 p95 2.7 ms，非本轮瓶颈）。

## 2. 设计

### 2.1 数据模型：原始尺寸与存储像素分离

- `ImageContent::Bitmap(Raster)`：`Raster { bitmap: Bitmap, size: (u32, u32) }`，
  `size` 恒为原图像素尺寸（布局/题注/lightbox 适配口径不变），`bitmap` 可是按显示宽度缩小后的像素。
- GIF：`GifAnimation { width, height }` 保留原始画布尺寸；`frames[i].bitmap` 存放缩小后的帧；
  `total_bytes` 按实际存储统计。
- `ImageContent::size()` / `bytes()` 分别返回原始尺寸与实际存储字节；`draw_content` 仍按原宽高比与
  `max_width/available/z` 计算显示矩形，因此排版行为不变。

### 2.2 解码缩放

`decode.rs` 增加 `ScaleTo { Width(u32), Edge(u32) }` 与内部 `target_dims(w,h,limit)`：
- `Width(max_w)`：`w > max_w` 时按比例得 `(max_w, round(h*max_w/w))`（最小 1）；
- `Edge(max_e)`：长边超过时缩到长边 `max_e`；
- 两者再经全局 `MAX_DECODED_PIXELS = 8_000_000` 兜底（极端 DPI 下防止单张 30+ MB）。
- 缩放使用面积均值（预乘 alpha 后累加再还原），仅保留缩小后的 `Bitmap`，全分辨率位图随即释放。
- API：`decode_bytes` / `load_file` / `decode_data_url` 保持原行为（无缩放包装），
  新增 `decode_bytes_scaled_raw`、`load_file_scaled_raw`、`decode_data_url_scaled`；
  worker 线程只回传 `Send` 的 `DecodedImage`（不含 `Rc`），UI 线程再包 `Rc<GifAnimation>/Rc<SvgDoc>`。

### 2.3 ImageCache 状态机与预算

`preview/md_image/mod.rs`：
- 键 `(source_key, max_px)`；`max_px = ceil(min(max_width 或 typo.image_max_width, available) × scale_factor)`；
  单元格 `Pending(Receiver<Result<DecodedImage, ImageError>>) | Ready(Result<ImageContent, ImageError>)`。
- 缺失且本地非 SVG → 起后台线程 `load_file_scaled_raw(path, Width(max_px))`，`tx.send` 后 `waker.wake()`；
  帧内只 `try_recv` 轮询。未就绪显示 `preview-image-loading` 占位。
- data URL 与 `.svg` 本地文件同步解码（纯 XML/小体积，测试稳定，且不占内存），结果同样按目标尺寸存。
- 预算：`IMAGE_CACHE_MAX_BYTES = 16 MiB`、`IMAGE_CACHE_MAX_ENTRIES = 16`，LRU 淘汰；
  单张超过预算时只保留它自己（循环在空表停止），去掉 `oversized` 字段。
- `clear_for(base)` 语义保留（文档目录切换清空）；同一目录多文档切换由小预算兜底。
- 远程图缓存预算 `REMOTE_IMAGE_CACHE_BYTES = 16 MiB`，缓存命中/下载完成时按 `Width(max_px)` 缩减。

### 2.4 lightbox 高清按需

- `Lightbox::open` 增加 `source: Option<PathBuf>`（本地文件路径；远程/data URL 暂为 None）。
- `Item` 增加 `hi_res: Option<Receiver<Result<DecodedImage, ImageError>>>` 与 `hi_res_started`。
- `render` 帧首轮询；未开始且当前 `Raster` 被缩过（存储像素长边 < 原图长边）时，
  用 `ui.waker()` 起线程 `load_file_scaled_raw(path, Edge(2560))`；结果就绪替换 `content`（`size` 不变）。
- 未就绪先画当前缩小图放大（保持无空白）；关闭 lightbox 即释放高清结果。
- `.svg` 仍走矢量 canvas；GIF 高清不做（按当前帧显示）。

### 2.5 不改动

- `ThumbStore` 的预取、TTL、淘汰结构与矢量缩略渲染管线；
  因 `ThumbStore.images` 同走 `ImageCache`，缩略图图片也自动变为卡片显示尺寸的小位图。
- SVG `svg::parse` / 绘制；cpui 最近邻绘制；`GifPlayer` 状态机（帧指针随 `Rc` 不变）。

## 3. 已知边界（本轮不做；已登记 roadmap §3.1 待办，后期继续优化）

- 远程图下载完成后的解码仍在 UI 线程（只把结果按显示尺寸缩小）；典型远程内容为小徽章，若遇到大远程图卡顿
  再并入同一后台解码状态机。
- data URL 图片保持同步解码（体积小、测试稳定）；lightbox 高清补解码只对本地文件路径生效。
- GIF 在 lightbox 中显示当前帧，不做高清补解码。

## 4. 自验

1. `cargo test --workspace --locked`（重点 `md_image` / `gif` / `lightbox` / `gallery::thumb` /
   `diagrams_images` / `w4_content` / `w5_table_lightbox`）；
2. 新增单测/集成：
   - `decode`：大图按 `Width`/`Edge` 缩小且 `Raster::size()` 仍为原始尺寸；`MAX_DECODED_PIXELS` 封顶；
   - `ImageCache`：预算淘汰、按 `(key, max_px)` 分键、Pending→Ready 轮询；
   - 本地位图异步渲染：首帧占位 → 线程完成后出现 `Role::Image`（真线程 + sleep 轮询）；
   - lightbox：缩过的本地图打开后请求高清、关闭释放；
3. 离屏探针对比（临时 `mem_probe`，收尾不入库）：同场景复测私下内存 / 首帧耗时；
4. `cargo fmt --check`、`clippy --workspace --all-targets -- -D warnings`、`check-size`、`check-secrets`；
5. 所有者实机：同工作区（`F:\Warehouse\Github\cpui`）看内存与卡顿；打开 README.zh-CN.md / 宫格 /
   lightbox 3× 缩放。
