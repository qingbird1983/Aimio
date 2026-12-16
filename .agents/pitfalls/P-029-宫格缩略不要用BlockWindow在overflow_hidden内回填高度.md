# P-029 宫格缩略不要用 BlockWindow 在 overflow_hidden 内回填高度

- 现象：Phase-7 初版缩略复用 `render_document` + `BlockWindow`，小样本 2.6ms/帧看似正常；
  换成 12 篇 205KB 长文档后稳态 112ms/帧且冷帧逐帧上涨，切换工作区明显卡顿。
- 根因：缩略外层容器 `overflow_hidden`，内部块包装 `children_with_response().rect()` 高度恒 0
  （P-024 同源）；`window.measure(index, rect.h)` 把每块记为 1px，窗口计划（`to = view + overscan`）
  逐帧纳入更多块，最终把整篇文档所有顶层块都声明/排版进元素树（虽然被裁切不可见）。
- 处置：缩略改用 `preview/md_thumb.rs::render_thumbnail`：不回填高度表、不依赖响应矩形；按缩放后正文宽度
  估算每行字符数并截断到约 1.35 屏；只读前 64KiB 前缀解析（UTF-8 边界安全截断）；文首 H1 跳过。
  读文档前缀按路径+mtime LRU（128）；转场快照复用实时 `ThumbState`（thread_local）且只画视口行。
- 验证基准：`perf_gallery -- <dir> --cold`；长文档样本 `tmp/w0-big` 12 篇 205KB——
  修正前 112ms/帧 → 修正后 release p50 3.1ms / max 3.4ms。
- 参考：`crates/aimio-app/src/gallery/thumbnail.rs`、`preview/md_thumb.rs`（`render_thumbnail`）、
  `gallery/snapshot.rs`、`gallery/grid.rs`（`viewport_h` 行裁剪）。
- 记录日期：2026-12-16。
