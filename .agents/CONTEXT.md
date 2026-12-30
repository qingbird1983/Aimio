# 工作上下文交接卡

- 更新：2026-12-30 · 会话主题：**Q-243 宫格图片缩略卡片持续闪烁修复** · 分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-243 实现完成（2026-12-30，待所有者验收）**：含大量 SVG 的文件夹（如 `F:\Warehouse\Github\ArcMD\docs\images\readme`）
  宫格图片卡缩略图持续闪烁。根因：`gallery/thumb/image.rs` 的预算记账按原图逻辑尺寸估算内存
  （22 张 1280×820 SVG ≈ 74MB > 64MB 预算），`enforce_bounds` 每批解码完就逐出最早就绪的可见卡 →
  重新解码 → 循环。修：按 `ImageContent::bytes()`（实际存储像素）记账；`replace_entry` 归还旧在途名额；
  `cpui::Bitmap` 缓存进 `ImageThumb` 跨帧复用（不再每帧新建 key 触发重绘）。
  新增 3 条测试在 `crates/aimio-app/src/gallery/thumb/image_tests.rs`（含 22 张 SVG 复现回归）。
- Q-242 验收通过（安装版 0.1.3 已于 16:25 重建，`dist\aimio-0.1.3-setup.exe` 8,554,970 B，仅本地未推送）。

## 下一轮（按优先级）

1. 待所有者实机验收 Q-243（打开该文件夹看缩略卡片是否不再闪烁）；验收通过后按惯例重建安装版。
2. 待所有者指定下一项工作（说"开始"即按指示规划/实施）。
3. 可选收尾/候选：Q-241 遗留 `![[...]]` Obsidian 嵌入与 `<details>/<summary>` 折叠交互（待裁决）；
   笔记方言批 B2~B8 剩余范围（待裁决）；D2 定义维护入口取舍（待裁决）。
4. 本轮顺带发现未修（backlog 候选）：`links.rs::toggle_task_at` 的 `editor_external_change()` 会清空活文档，
   分栏点任务复选框会短暂显示骨架——不在范围，可后续小单收。

## 关键实现事实（续作用）

- 图片缩略 `ImageThumbs`：`MAX_TOTAL_BYTES=64MB` 按**存储位图**字节（`ImageContent::bytes()`）而非逻辑尺寸；
  以后加新记账口径别退回 `content.size()`。`ImageThumb.bitmap` 与 `content` 同生命周期，只在解码落地时建一次。
- cpui 官方文档（`third_party/cpui/crates/cpui/src/ui/image.rs`）：`Bitmap` 每次 `from_rgba`/新建都算新图片，
  会重新缩放/损坏重绘；跨帧显示必须保留同一个 `Bitmap` 实例，仅像素变化时重建。
- Q-242 关键事实仍有效：`debounce_source` 门控只在 `!mutated && source_dirty_at.is_none()` 早退；
  编辑会话保护条件 `layout == Layout::Preview && !page_locked`；`Harness::settle()` 在 `motion(true)` 下可能
  推进 >200ms，不要用来断言防抖前状态。
- 长期注意：`cargo test` temp PermissionDenied 时 TEMP 指 `target-scratch` 会破坏 `aimio-workspace`
  path 测试（系统 TEMP 正常）；**不要**自动启动 Aimio GUI 或桌面 bat；并发跑两次
  `cargo test --workspace` 会互踩；本机 `bash` 命令在 Windows pwsh 下需用
  `C:\Program Files\Git\bin\bash.exe` 跑 `scripts/check-size` / `check-secrets`；cpui 快照补丁 13 文件；
  release 走本机代理 7897；icacls 完整性标签坑；安装版构建后按需清 `target/`。
- check-size 既有 WARN：活文档总数 163 > 软上限 150（非本轮引入）。

## 未决问题

- Q-241 遗留待所有者裁决：`![[...]]`（跨 workspace 资源解析）、`<details>/<summary>` 折叠交互；
  笔记方言 B2~B8 范围（WikiLink/`[TOC]`/定义列表等）；D2 定义维护入口（Frontmatter 式摘要行 vs 仅源码）。

## 自验（本轮）

- **passed**：Q-243 红验证（回退 `image.rs` 后 22 张 SVG 只有 15/22 就绪、持续逐出）；修后 `image_tests` 10/10；
  `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；
  全量 `cargo test --workspace` **1423 passed / 0 failed / 1 ignored**（退出码 0）；
  `check-size`（1 项既有 WARN）/ `check-secrets` 通过。
- **not run**：实机 GUI 验收（勿自动启动，交所有者）；安装版重建（待验收）；push。
