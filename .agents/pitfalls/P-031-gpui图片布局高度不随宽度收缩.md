# P-031 gpui img 布局高度不随宽度收缩：max_w_full 之外全是空白

> 模板文件：复制本文件为 `P-NNN-短slug.md`（NNN 三位递增编号）后删除本行；单篇 ≤ 80 行。
> 新增前先检索既有条目去重——同类坑更新原文件，禁止平行开新文件。

## 现象

（2026-12-11，Q-071 验收后所有者复测）宽图（2000×500 banner）视觉只占 ~180px 高，但布局
占了 ~500px——图片与后续内容之间空出一大块（与图片显示高度成正比的空白）。上一轮的
`max_w_full + ObjectFit::ScaleDown` 修掉了裁切，却没修掉这块空白。

## 根因

gpui img 的 `request_layout`（`elements/img.rs`）在图片**加载完成后**改写样式：

1. `aspect_ratio` 未显式设置时自动填图片比例；
2. `size.width == Auto` → 改写为 `Definite(原始像素宽)`；
3. `size.height == Auto` → 若 width 是 `Definite(Absolute)` 则按比例推导——**用的是改写前
   的原始像素宽**，结果仍是原始像素高。

Taffy 布局时 `max_width: 100%` 只钳**宽度**到容器宽，`height` 是显式 `Definite(500px)`
不会跟着缩（两轴显式时 aspect_ratio 被忽略）——框 720×500、内容 ScaleDown 只画顶部
~180px，下方 ~320px 全是空白。

## 修复

块级图（`render_block_image`）：**外层 div 定框，img 填满**——

- 读图片真实宽高（`image_dimensions_of`）：位图 `image::image_dimensions`（只读文件头
  不解码，features 需含对应格式）；SVG 是文本格式，手写解析 `width/height/viewBox`
  （image crate 不认 SVG）；
- 有尺寸时：`div().w_full().aspect_ratio(w/h).child(img().w_full().h_full().object_fit(Contain))`
  ——外层框按容器宽和比例推导高，img 撑满框；
- 尺寸未知（远程图下载中/格式不识别）：退回 `max_w_full + ScaleDown`，下载完成刷新后
  有尺寸自然贴合；
- HTML 写明 `width` 的图不需要干预：width 是 `Definite(Absolute)`，gpui 的推导分支本身
  就按比例算高。

## 教训

- **gpui 的 Auto 尺寸会被 img 在加载后改写成原始像素**——「自适应宽度」不能指望
  Auto + max 组合，要么显式宽度（gpui 会算对比例高），要么外层容器用 `aspect_ratio` 定框。
- `image::image_dimensions` 只读头不解码，代价极低；对应格式必须开 feature（本仓
  aimio-app 的 image 依赖补了 jpeg/gif/webp）。
- **SVG 要按文件内容嗅探，不能按扩展名分流**（Q-074 复测追加）：远程徽章 URL 普遍
  无 `.svg` 后缀、磁盘缓存统一 `.img`，按扩展名判断会把 SVG 文本喂给
  `image::image_dimensions`（不认 SVG）→ 读不到尺寸 → 图片掉进「未知尺寸」分支按
  原始像素渲染，缩放链路对徽标整体失效（`<svg width="200" height="28">` 的 social
  徽章、`800×144` 横幅实测）。修法：`image_dimensions_of` 读文件头嗅探
  `<svg` / `<?xml` 再分发给 `svg_size`。
- 测试写临时文件：同进程并行测试会互踩同名文件（probe.svg 被另一测试覆盖/删除导致
  断言随机失败）——文件名带原子序号（CONTEXT 测试隔离规则的具体化）。
