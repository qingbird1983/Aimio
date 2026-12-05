# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-06（会话主题：**Q-037 译文原地流式回填**；按文档顺序）

## 当前状态（对照 roadmap 看板）

- **Q-037 ✅ 真机验证通过**：译文右栏改为块级列表；当前段在**原位置**逐字增长，
  严格按文档顺序；流式刷新不打断滚动；滚动后继续窗口翻译。
- **Q-036 ✅**：窗口化翻译（首屏优先、滚到哪译到哪）。
- **Q-035 ✅**：内置 DeepSeek / OpenCode Go / 智谱 GLM，拉取模型与测试连接已真机验证。
  **所有者说配置页还需要细调，等他给意见**——先别继续改这块，除非他明确说。
- **Q-034 ✅**；**Q-033 / Q-032 / Q-030 ✅**；**Q-031 待手验**；**Q-027 待目测**。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-037）

- **渲染层**：`loommd-translate::render_blocks(source, units, blocks, cache, mode, locale,
  partial)`——每个顶层块一段 Markdown；块内单元间隙（列表符号、引用前缀）原样保留；
  `partial = Some((unit_key, text))` 只替换正在生成的单元。
- **视图层**：右栏译文从「整篇一个 TextView」改为 `gpui::list`（可变行高、虚拟化）：
  一行一个顶层块，每行 `TextView::markdown("translation-block-{i}", 片段)`。
  行内容增长时 TextView 走追加解析，不会触发全量替换/滚动重置。
- **流式**：后台 `on_chunk` 只写 `Arc<Mutex<String>>`；UI 每 150ms 读一次——变长才重建
  片段并 `remeasure_items` 当前行。完成时最终译文以部分译文为前缀，仍是追加。
- **顺序**：翻译任务逐段串行，`streaming` 只指向当前最早未完成的单元；窗口批次按块索引。
  不存在后块先回填。并发化时必须按索引缓冲、前序完成后再提交（`render_blocks` 文档已写）。
- **滚动**：`translation.list.logical_scroll_top().item_ix` 直接是顶层块索引，窗口映射退化为
  1:1；刷新只 `remeasure_items` 变化的行，不 `reset`。
- **大纲**：标题按源范围找所属标题单元，优先用流式部分译文、其次缓存译文，转纯文本后显示；
  未译标题保留原文。跳转用 `scroll_to_reveal_item` 按顶层块定位。
- **状态收拢**：新增 `translate_view.rs`（`TranslationView { list, rows, streaming, drawn }`），
  `app.rs` / `translate.rs` 因此回到 600 行以内。

## 验收证据（分级，不混用）

- **passed（真机 mock，2026-12-06）**：`tmp/samples/sample.md`——首段部分译文从
  「本段 8 字」长到 64 字，块 1→2→3 依次出现；`long.md`——流式期间滚到第 1/2 组，
  连续多次 150ms 刷新后视图停在原地不跳顶；滚动后顶栏显示新窗口「翻译完成 1/1 段」。
  `q037-sections.md`——首窗译完后打开大纲：标题 01–05 显示译文，标题 06 起仍原文。
- **passed（单测）**：`render_blocks_keeps_one_row_per_top_level_block`、
  `render_blocks_replaces_only_the_streaming_unit`、`heading_plain_strips_prefix_and_inline_markup`、
  `heading_unit_matches_nested_headings_by_source_range`、
  `display_heading_falls_back_to_source_when_untranslated`。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`、
  check-size、check-secrets。
- **passed（真实 provider 串行基线，2026-12-06）**：DeepSeek `deepseek-flash`，6 个短单元的
  整窗串行共 **22.3s**；单段 2.7–5.2s（平均 3.7s）。这是并发改造前的基线：3 路并使总耗时
  接近 1/3，但首字延迟和 provider 并发限制要另测。
- **not run**：并排对照模式的长文真机；跨块选择复制；10 万字全量 60fps 预算
  （只验证了可滚动、不跳顶）；真实 SSE 的逐块节奏（只测了完整批次耗时）。

## 上一轮（Q-035）

- 模型商预设、`list_models()`、设置页模型商下拉 / 拉取模型 / 测试连接；
  `settings_view.rs` 拆分出 `settings_provider.rs`。所有者认为配置页仍需细调，暂缓。

## 下一步（按优先级，注明阻塞项）

1. **等所有者给模型配置页的细调意见**（他说会告诉怎么改；不要自作主张继续改）。
2. **翻译并发 / 速度实测（backlog）**：串行基线已测（6 段 22.3s，平均 3.7s/段，DeepSeek
   flash）。下一步评估 3 路或可配置并发；并发也必须按块索引缓冲、顺序提交，并复测总耗时、
   首字延迟、取消与失败行为。
3. **所有者手验**：Q-031 另存为 / 导出到；Q-027 品牌图标目测；Q-037 可顺手看一眼手感。
4. Q-037 后续可选：并排模式真机、流式节奏（150ms / mock 120ms）与真实网络下的观感。

## 坑与注意

- **整篇 TextView 不能做流式**：`set_text` 非追加替换会让列表 reset → 滚动顶回顶部（P-023）。
  流式必须让「当前块」的内容只追加；块列表 + 每行独立 TextView 是可行路径。
- **块间空行不进入片段**：`render_blocks` 每块独立，块间间距由行 `.pb(12.)` 提供；
  不要指望片段里保留跨块空行。
- **容器结构**：列表 / 引用块内部的单元必须留在同一顶层块片段里渲染，否则列表符号与
  `> ` 前缀会丢；`render_block` 保留了块内间隙。
- **固有代价**：跨块拖选复制不可用；脚注 / 链接引用定义跨块解析不到；滚出再滚回的块会重新解析。
- **顺序保证靠串行**：`spawn_translation` 逐段 `await`；`pump_window_translation` 只在
  `!running` 时启动下一批。别把 `streaming` 同时指向多个单元。
- **流式文本不进缓存**：只有 `on_unit_done` 的完整结果写缓存；部分文本只在行片段里。
- **行高变化要 remeasure**：片段变化后 `remeasure_items(ix..ix+1)`；行数变化才 `reset`。
- **Q-035 配置页**：底部下拉有命中区问题（P-022），已把「可用模型」上移；所有者还要细调。
- **设置页消息行**：出现/消失让卡片跳 ~25px，自动化点击前先截图确认坐标。
- **顶栏进度文本会把图标挤左**：流式时「本段 N 字」越来越长，右侧图标组随之左移；
  自动化点右上角按钮前先看当下截图，别用固定坐标。
- **大纲标题与文档同步**：`outline_title` 优先读流式部分译文，其次缓存；未译保留原文；
  不要把大纲文本在解析时快照死。
- **系统文件对话框不要靠 UIA / SendKeys 做验收**：模态栈元素 `IsEnabled=False`。
- **临时真机探针**：`--mock-translator` 不花 token（mock 默认 8 字/120ms）；用完删 `tmp/q0*`。
