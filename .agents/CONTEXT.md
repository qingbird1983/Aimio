# 工作上下文交接卡

- 更新：2026-12-30 · 会话主题：**Q-244 宫格缩略图统一管线（已验收、合入 main、安装版已重建）** · 当前分支 `main`

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布，未升）**；仓库 `qingbird1983/Aimio`（public）。
- `main`（-Q-244 已合入）：`276e417`（Q-243）→ `df1b379`（Q-244 统一缩略管线）→ `2da2698`（前纸横版档位修正）→ 本轮文档收尾提交。
  所有者 2026-12-30 实机验收 Q-244 通过（「可以用，像素够用了」）；实验分支 `q-244-gallery-thumb-pipeline` 可保留/删除。
  本地安装版已重建：`dist\aimio-0.1.3-setup.exe`（版本号未升；未 push）。

## Q-244 实现事实（已落地）

- 缩略图部门 `gallery/thumb/`：所有卡片缩略内容统一产出**固定低清位图**——文档卡 `256×288`、文件夹前纸
  横版条带 `256×160`（`ThumbVariant::FolderFront`，贴图按条带宽等比缩放、顶对齐裁切）、图片按宽 256 后台解码、
  GIF 只首帧（核心 `media/image/thumb.rs::decode_thumb_scaled_raw`）。
- 文档离屏栅格化：`state.rs` + `state_doc.rs` 的 `ThumbStore`（统一缓存表、按实际位图字节记账 32 MiB/256 条、
  LRU 保护本帧、`render_doc` 按帧预算 `RASTER_BUDGET=2` 触发 `raster::rasterize_doc`)；`raster.rs` 按
  `(variant, fonts_key)` 每档各缓存一个 `Offscreen` target；`draw.rs` 贴位图（文档/图片 contain，前纸
  `draw_folder_front` 顶对齐裁切）+ 缩略内 a11y 被动节点映射；`base_render.rs::render_document` 返回过滤后的
  `(remote_pending, Vec<A11yNode>)`，结构守卫要求 `base_render.rs` 含字面 `scene.a11y` 且禁子串 `paint_doc`。
- `prefetch.rs` 只解析走文档缩略的路径（`wants_doc_thumb`：md/未登记文本），图片由 `render_image` 独占解码条目；
  `insert_prefetched_rich` 忽略图片条目，防止预取↔图片互相覆盖死循环。
- `card/mod.rs`：命中层压到缩略层之上（缩略位图就绪切换不丢点击）；悬停几何/按压用 `ui.local` 缓存上一帧；
  右键 `hit.secondary_clicked() || r.secondary_clicked()`。
- 前纸档位：`Entry.variant` 记录已栅格化档位，请求档位不同即移除重建；`scale.rs` 的 `doc_scale` 仅测试保留。
- 体积：`decode.rs` 紧贴 600 行；`state.rs` 拆分后 ~465 行，`state_doc.rs` 为 `state.rs` 的 `#[path]` 子模块
  （其方法用 `pub(crate)`、thumb 层模块导入用 `super::super::...`）；测试访问器在 `state_tests.rs` 的 `impl ThumbStore`。
- 结构守卫已更新：`legacy_preview_fallback_and_second_layout_stay_deleted` 检查 `state_doc.rs` 含
  `raster::rasterize_doc(`；`reading_and_thumb_overlays_only_consume_core_scene_and_query` 检查 `base_render.rs` 含
  `md_base::scene(`、`md_base::CpuiPaint`、`scene.a11y`。
- 本机 `bash` 命令在 Windows pwsh 下需用 `C:\Program Files\Git\bin\bash.exe` 跑 `scripts/check-size` / `check-secrets`。
- 安装版构建：`cargo build --release -p aimio --locked`（release 走本机代理 7897）→
  Inno Setup 6 的 `ISCC.exe`（本机安装在用户目录 `AppData\Local\Programs\Inno Setup 6\`，不在 Program Files）执行
  `installer\aimio.iss` → `dist\aimio-0.1.3-setup.exe`。
- 其它长期注意：不要自动启动 Aimio GUI 或桌面 bat；并发跑两次 `cargo test --workspace` 会互踩；文档不写本机绝对
  路径（check-secrets 会拦盘符路径）；cpui 快照补丁 13 文件。

## 下一轮（按优先级）

1. 待所有者指定下一项工作（说「开始」即按指示规划/实施）。
2. 可选收尾/候选：Q-243 条目可在 roadmap 标注由 Q-244 接替；Q-241 遗留 `![[...]]` 与 `<details>/<summary>`（待裁决）；
   笔记方言 B2~B8；D2 定义维护入口取舍；`links.rs::toggle_task_at` 的 `editor_external_change()` 清空活文档
   （分栏点任务复选框短暂骨架）。
3. push / 发布未做（需所有者明确要求）。

## 未决问题

- Q-241 遗留待所有者裁决：`![[...]]`、`<details>/<summary>`；笔记方言 B2~B8；D2 定义维护入口。

## 自验（本轮）

- **passed**：Q-244 全量 `cargo test --workspace` **1450 passed / 0 failed**（退出码 0，含结构守卫 16 项）；
  `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；`scripts/check-size`
  （仅既有活文档软上限 WARN 164 篇）/ `scripts/check-secrets` 通过。
- **passed（实机验收）**：所有者确认统一管线「可以用，像素够用了」；前纸比例修正后复验通过。
- **passed（安装版）**：`cargo build --release -p aimio --locked` + ISCC → `dist\aimio-0.1.3-setup.exe`（8,567,513 B，2026-12-30 18:48；0.1.3 未升）。
- **not run**：push / tag / 发布（未获所有者明确要求）。
