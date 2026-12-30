# 工作上下文交接卡

- 更新：2026-12-30 · 会话主题：**Q-244 宫格缩略图统一管线（实验分支，待所有者实机判断）** · 分支 `q-244-gallery-thumb-pipeline`（`main` 未动）

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- `main`：`276e417`（Q-243 图片缩略记账修复，已提交；用户实测后提出要系统性统一缩略图部门）。
- **分支 `q-244-gallery-thumb-pipeline`（本轮，未合入、未推送）**：缩略图统一部门实现完成 + 文档 + 测试。
  - 核心：所有卡片缩略内容统一产出**固定低清位图**——文档卡 256×288、文件夹前纸横版条带 256×160（离屏 `Offscreen` 按档位
    target 套正文同管线栅格化一次，保留缩略内 a11y 节点；前纸贴图按条带宽等比缩放顶对齐裁切）、图片按宽 256 后台解码、
    GIF 只首帧（核心新模块 `media/image/thumb.rs::decode_thumb_scaled_raw`）。
  - 统一缓存 `gallery/thumb/state.rs::ThumbStore`：文档/图片同表、按实际位图字节记账（32 MiB / 256 条、LRU 保护本帧、
    替换/移除先扣旧）、切目录/离宫格/列表清空、图片 4 在途 + 1s stamp 节流；窗口缩放只缩放位图不重解不重排；
    删除旧向量缩略每帧重排/frozen/reflow/`ImageThumbs` 双轨。
  - 顺手修：预取只解析走文档缩略路径（`wants_doc_thumb`），避免图片路径被反复当文档解析与图片解码互相覆盖死循环；
    卡片命中层压到缩略层之上（缩略位图就绪切换那帧不再丢点击）；缩略位图跨帧复用；端到端静止零重绘测试。
  - 文件：`gallery/thumb/{state,state_doc,raster,base_render,scale,parse,prefetch,image,draw,skeleton}.rs`、`gallery/thumb/{image,pipeline,state,prefetch,roots}_tests.rs`、
    `gallery/card/mod.rs`（命中层位置）、`gallery/mod.rs`、`gallery/snapshot.rs`、`aimio-markdown/src/media/image/thumb.rs`、`decode.rs`（仅 `pub(super)` 两个辅助函数）。
  - 方案：[q-244-gallery-thumb-pipeline.md](docs/design/plans/q-244-gallery-thumb-pipeline.md)。

## 如何看效果 / 回退（本轮给所有者）

- 看效果：当前就在 `q-244-gallery-thumb-pipeline` 分支；`cargo build -p aimio` 后运行 `target\debug\aimio.exe`，
  打开本机含大量 SVG 的图片文件夹（ArcMD `docs\images\readme`），拉大拉小窗口、鼠标划过、静止观察 CPU。
- 回退：`git checkout main` 即回到旧实现（分支保留不碍事；需要彻底丢弃可 `git branch -D q-244-gallery-thumb-pipeline`）。
- 本轮未重建安装版、未 push（按授权边界）。

## 下一轮（按优先级）

1. 所有者实机判断 Q-244 分支效果：满意 → 合入 main / 验收并考虑重建安装版；不满意 → `git checkout main` 回退，再按反馈调整方案。
2. 待所有者指定下一项工作（说"开始"即按指示规划/实施）。
3. 可选收尾/候选：Q-241 遗留 `![[...]]` 与 `<details>/<summary>`（待裁决）；笔记方言 B2~B8；D2 定义维护入口取舍；
   `links.rs::toggle_task_at` 的 `editor_external_change()` 清空活文档（分栏点任务复选框短暂骨架）。

## 关键实现事实（续作用）

- 缩略图部门不变量：固定档位 `ThumbVariant::Doc`（`THUMB_W=256`/`THUMB_H=288`）与 `ThumbVariant::FolderFront`
  （`FOLDER_THUMB_W=256`/`FOLDER_THUMB_H=160`，前纸用 `draw_folder_front` 按条带宽贴顶裁切；旧版用竖版 256×288 被 contain 成
  纸张中间一小块是所有者实机指出的 bug，已修）；`Entry.variant` 记录文档条目已栅格化档位，请求档位不同即移除重建；
  卡片只贴 `ThumbBitmap` 位图；`render_doc` 只在 `DocPending`/远程 `retry` 时按帧预算（`RASTER_BUDGET=2`，按 `now` 变化
  重置预算，故直接调 `render` 的测试也能按帧推进）离屏栅格化；`raster.rs` 按 `(variant, fonts_key)` 每档各缓存一个
  `Offscreen` target；`render_image` 每次先 `poll_images()`（按 state 统计在途数，无独立泄漏计数）；预算只在 Ready 位图入账/出账。
- 远程徽标：离屏栅格化经 `DOC_JOB`/`DOC_REMOTE`/`DOC_A11Y` 线程本地槽传递（cpui `App: 'static`），`RemoteImages` 用
  `std::mem::take` 借入并同步归还；`pending` 时保留 RichDoc 在 `Ready.retry`，下帧预算内重试补图。
- 缩略内 a11y：`base_render::render_document` 返回过滤后的 `A11yNode`（rect 加 margin/top 换算到位图像素坐标），
  `draw.rs::draw_bitmap` 按位图实际宽高等比映射成被动 `ui.canvas(...).pointer_events_none()` Label/Image 节点；`gallery_card_click`
  测试依赖这段（缩略文本 Role::Label）。
- 命中：`card_view` 的命中 canvas 声明在缩略层（4b）之后、悬停按钮之前；几何悬停/按压边沿用 `ui.local` 缓存上一帧
  rect/pressed（首帧未命中）；右键 `hit.secondary_clicked() || r.secondary_clicked()`。
- 注意：`gallery/thumb/base_render.rs` 被结构守卫禁止出现子串 `paint_doc`（故函数名 `render_document`），且必须含
  字面 `scene.a11y`（保留单行 `let nodes = &scene.a11y;`）。`decode.rs` 紧贴 600 上限；`state.rs` 曾 611 行超限，已把文档
  条目/栅格化方法拆到同目录 `state_doc.rs`（`#[path]` 子模块，可见性注意用 `pub(crate)` 或 `super::super::...` 导入
  thumb 层模块）；测试访问器在 `state_tests.rs` 的 `impl ThumbStore`。
- 本机 `bash` 命令在 Windows pwsh 下需用 `C:\Program Files\Git\bin\bash.exe` 跑 `scripts/check-size` / `check-secrets`。
- 其它长期注意：不要自动启动 Aimio GUI 或桌面 bat；并发跑两次 `cargo test --workspace` 会互踩；文档不写本机绝对路径
  （check-secrets 会拦盘符路径）；cpui 快照补丁 13 文件；release 走本机代理 7897。

## 未决问题

- Q-244 方案去留：等所有者实机判断（尤其「拉大窗口缩略图略糊」可接受度、首次进目录逐帧骨架补齐节奏）。
- Q-241 遗留待所有者裁决：`![[...]]`、`<details>/<summary>`；笔记方言 B2~B8；D2 定义维护入口。

## 自验（本轮）

- **passed**：红验证（Q-243 复现在旧代码 22 张 SVG 仅 15/22 就绪）；前纸档位修正后 `cargo test --workspace` **1450 passed / 0 failed**
  （退出码 0，含结构守卫 16 项全绿；新增 `pipeline_tests::folder_front_thumbnail_uses_wide_band_and_reuses_across_card_sizes`）；
  `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；`scripts/check-size`
  （仅既有活文档软上限 WARN 164 篇）/ `scripts/check-secrets` 通过。
- **not run**：安装版构建、push；实机验收：所有者已确认统一缩略管线「可以用，像素够用了」，前纸比例修正待其再目测。
