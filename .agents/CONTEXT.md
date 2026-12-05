# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-036 窗口化翻译**；Q-037 原地逐块回填待做）

## 当前状态（对照 roadmap 看板）

- **Q-036 ✅ 真机验证通过**：点「翻译」只译当前窗口（首屏 8 段），滚动到哪译到哪，
  窗口外暂停；十万字文档缓存从 2258 段降到首屏 + 滚动过的 13 段。
- **Q-034 ✅**：缓存迁到 `%APPDATA%\LoomMD\cache\<hash>.json`，设置页可清除。
- **Q-033 / Q-032 / Q-030 ✅**；**Q-031 代码收口，另存为 / 导出到待手验**；**Q-027 待目测**。
- **Q-035 未开始**：内置模型商（所有者说最后给清单）——先不排期。
- **Q-037 未开始**：流式回填，所有者已选**原地逐块回填**（方案 B，架构级）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-036）

- **探针**：四个文档（roadmap / phase-2-gallery / sample / long）的
  `TextView.list_state().item_count()` 分别等于 `Document::blocks().len()`
  （17/17、17/17、15/15、1976/1976）——窗口可以按顶层块索引直接映射。
- **数据**：`parse_units` 额外返回 `block_ranges`（顶层块原文范围），`reparse_units` 写入
  `App.block_ranges`；切换文档时清空。
- **窗口**：`visible_source_blocks(render_total, source_total, visible)` 纯函数（3 条单测）：
  原文视图 1:1；译文视图按渲染块 / 源块比例映射，前后各预取一块；无滚动事件时取前 8 块。
- **调度**：`toggle_translation` 进入译文后启动 400ms 轮询（`scroll_watch`），读
  `ListState::logical_scroll_top().item_ix` → `visible_blocks` 变化 → `pump_window_translation`；
  每批译完也 pump，窗口内无未译段就停。失败段不自动重试（有失败就暂停）。
- **行为变化**：`start_translation(None)` 不再译全文，而是按窗口取目标；重试 / 单段仍走
  `Some(keys)` 精确路径。

## 验收证据（分级，不混用）

- **passed（探针，2026-12-05）**：四个文档 TextView 块数 == Markdown 顶层块数（见上）。
- **passed（真机，Q-036）**：`tmp/samples/long.md` + mock——点翻译显示「翻译 4/8」，
  完成「8/8」后停在首屏；滚动到第 23 组后出现「翻译完成 1/1 段」，该处内容为译文；
  用户缓存共 13 条（非 2258），证明窗口外没有全量发请求。
- **passed（单测）**：`visible_source_blocks` 3 条（原文 1:1 / 译文比例 / 无事件首屏）。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`、
  check-size、check-secrets。
- **not run**：真实 provider 下的窗口化（mock 验证调度；真实请求量按窗口应更省 token）；
  快速滚动经过区域的请求合并（当前轮询间隔内每次位置变化都会触发一批）。

## 上一轮（Q-034）

- 缓存目录迁移、清除缓存、旧缓存兼容；i18n 拆 `zh.rs` / `en.rs`、设置页翻译分区拆
  `settings_translation.rs`（check-size 三文件超限的拆分）。

## 下一步（按优先级，注明阻塞项）

1. **Q-037 流式回填（原地逐块）**：所有者已选方案 B。需要把右栏从「整篇一个 TextView」改为
   块级渲染（每块独立实体），流式只更新当前块；滚动、选择、宽度变化、缓存复用都要重建。
   建议先做探针：单块 TextView 的创建/更新成本、块列表滚动同步。
2. **Q-035 模型商**：等所有者给内置清单后再做（设计已写）。
3. **所有者手验**：Q-031 另存为 / 导出到；Q-027 品牌图标目测。

## 坑与注意

- **`TextView` 的滚动回调不触发**：`ListState::set_scroll_handler` 对滚轮滚动实测不回调
  （只走内部 `scroll` 路径）；窗口位置改用 400ms 轮询 `logical_scroll_top().item_ix`。
- **窗口按顶层块映射**：TextView 的块数 == Markdown 顶层块数（探针已验证）；不要按翻译单元
  索引映射（units 会把引用块 / 列表内部展开，数量对不上）。
- **译文视图的块数更多**：渲染文本是「原文 + 译文」交替，用比例近似 + 预取一块；
  原文视图是 1:1 精确。
- **失败段不自动重试**：`pump_window_translation` 在 `failures` 非空时直接返回，等用户
  点「重试失败段」或重新点翻译。
- **「翻译」按钮现在是窗口模式**：不是全文；短文档一屏能放下时等价于全文。
- **轮询任务要替换**：`scroll_watch` 每次进入译文重新赋值，旧任务 drop 即取消；
  回原文时置 `None`。
- **缓存路径依赖文档绝对路径**：`cache_path` 用 `document.display()` 的 SHA-256；
  相对路径会产生第二份缓存。
- **`load_cache` 返回新路径**：旧缓存命中后第一次保存才写新位置。
- **清理缓存是破坏性动作**：确认对话框 + 清空后重建 scope。
- **系统文件对话框不要靠 UIA / SendKeys 做验收**：模态栈元素 `IsEnabled=False`。
- **流式计数**：`Arc<AtomicUsize>` + 200ms 轮询；`on_chunk` 不碰 UI。
- **临时真机探针**：`--mock-translator` 不花 token；截图 `CopyFromScreen`；用完删 `tmp/q0*`。
