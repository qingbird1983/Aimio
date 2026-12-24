# 方案：Q-214 缩略图首页余量/块边界与远程徽标加载

- 状态：已验收（2026-12-25 所有者实机验收通过：“缩略图都 OK 通过”；安装版已重建，0.1.0 未升）
- 日期：2026-12-25
- 关联：[Q-211 全链路加载](q-211-long-document-progressive-load.md) ·
  [Q-213 列表/侧栏缓存映射](q-213-cache-mapped-list-and-tree.md) ·
  [规范 12 交互优先与渐进加载](../standards/12-interaction-first.md) ·
  [roadmap](../roadmap/00-roadmap.md) · [CHANGELOG](../../../CHANGELOG.md)
- 何时读：改缩略图首页截取/缩略渲染媒体加载/远程图片缓存前。

## 1. 问题（2026-12-25 所有者反馈）

1. **缩略图首页截取余量不足/切在块中间**：达到 `THUMB_PREVIEW_ROWS=48` 视觉行时直接在当前行尾截断，
   可能切在段落/图片组/列表/表格中间，解析丢块或只留半张图，缩略图下半段空白；且空行也计入行数，
   实际内容不足以填满缩略视口。
2. **缩略图远程徽标不显示**：缩略排版只登记 `LayoutCache::remote_wanted()`，`render_base` 未消费
   该需求，也未注入远程图片会话；远程徽标（shields.io 等）虽已在 `cache/remote-images` 磁盘缓存，
   缩略图仍画占位/空白。

## 2. 实现

1. **截取余量与块边界**（`aimio-markdown::parse::preview_prefix_len`）：
   - 空行不计视觉行数，只作块边界；
   - 达到 `target_rows` 后停在完整块边界：普通段落/图片组/列表/表格等到下一个空行；
     frontmatter/围栏代码/块级公式等受保护块等到闭合行；不切开块或图片组；
   - 缩略目标行数 `THUMB_PREVIEW_ROWS` 48 → 64（约 1.5–2× 缩略视口视觉行，留向下余量）；
   - `read_preview_source` 用 `Read::take(PREFIX_BYTES+1)` 把超大无换行单行也限制在安全阀内，
     不会把整行/整篇读入内存；保持截断 UTF-8 尾部容错；`PREFIX_BYTES=64KiB` 仅作超大单块安全阀。
2. **缩略图远程徽标加载**（`gallery/thumb/base_render.rs`、`gallery/mod.rs`、`ThumbLayer`）：
   - 缩略排版后读取 `remote_wanted()`（只含与缩略视口相交块，不经入下方内容），通过共享
     `App.remote_images` 与阅读/编辑页同一 `RemoteImages` 会话与 `cache/remote-images` 磁盘缓存；
   - `gallery::render` 每帧进入卡片循环前 take + `configure(effective_proxy, cache_dir())`，
     卡片循环传 `ThumbLayer.remote = Some(&mut remote_images)`，结束放回 `App.remote_images`；
     转场快照 `remote=None`、转场 `defer` 期不绘制缩略内容，均不发起远程加载；
   - `remote::poll(..., still=false, ...)`：缓存命中直接后台读盘+按缩略显示像素宽度解码；未命中
     允许后台下载（失败沿既有 0.5s/1.5s/4s 退避重试）；`Ready` 后 `set_remote_image` 注入该缩略文档
     缓存并 `request_repaint`，下帧重排显示；空/失败/在途保持占位。

## 3. 测试与门禁

- `parse::tests::preview_prefix_len_extends_to_block_boundary_without_splitting_image_paragraph`：
  目标行落在连续图片段落中间时读完整个图片组、停在块后空行、不拉入下一块；
- `parse::tests::preview_prefix_len_does_not_count_blank_lines_toward_the_margin`：空行不计入行数；
- `gallery::thumb::state::tests::long_document_thumbnail_keeps_only_first_screen_prefix`：64 行余量
  保留下方更多段落（含第 50 段、不含第 100 段）仍只留首页片段；
- `gallery::thumb::state::tests::remote_badge_loads_from_disk_cache_and_paints_in_thumbnail`：
  在临时 `remote-images` 缓存写入红色 SVG 徽标，缩略渲染从磁盘缓存读入、注入并绘制出红色像素；
- `gallery::list_tests::gallery_render_configures_and_keeps_the_shared_remote_session`：宫格渲染配置
  共享远程会话，切列表不取走/丢失。
- 门禁：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked --offline --
  -D warnings`、`cargo test --workspace --locked --offline --no-fail-fast`（95 target，0 失败）、
  `cargo xtask selfcheck --shots`（全 PASS）、`check-size`、`check-secrets` 通过。
- 验收与安装版：所有者 2026-12-25 实机验收通过（“缩略图都 OK 通过”）；`cargo build --release -p
  aimio --locked`（3m47s）→ `ISCC.exe installer\aimio-md.iss`（4.42s）→
  `dist\aimio-md-0.1.0-setup.exe` **8,252,902 B**（2026-12-25 02:01:06，版本 0.1.0 未升）。

## 4. 边界与留意

- 超大无空行单块仍受 64KiB 安全阀限制（可能截断该单块，属防超大单块的兜底）；
- 缩略图远程位图按缩略排版目标宽度解码；缩略文档缓存释放时注入的远程位图随之释放（共享
  `RemoteImages` 服务 LRU 预算内保留）；离开文档页仍按 Q-211 清 `remote_images`；
- 仅在缩略视口相交块请求远程图片；下方内容随滚动进入视口后才按需加载。
