# Phase 4：缓存目录、窗口化翻译、流式回填与多模型商

- 状态：Q-034 已实装（2026-12-05）；Q-035 已实装（2026-12-06）；Q-036 已实装；Q-037 已实装（2026-12-06）
- 日期：2026-12-05
- 关联：[roadmap](../roadmap/00-roadmap.md) · [phase-3-translation-polish.md](phase-3-translation-polish.md)
- 何时读：改动翻译调度、缓存位置或设置页 provider 前

## 1. 需求与拆分

| 需求 | 任务 | 状态 |
|---|---|---|
| 缓存移出文档目录、可清除、二次翻译命中 | Q-034 | ✅ 已实装 |
| 内置常用模型商、填 key、拉取可用模型、测试连接 | Q-035 | ✅ 已实装 |
| 长文档按窗口翻译：滚到哪译到哪，窗口以下暂停 | Q-036 | 探针待做 |
| 译文流式回填 | Q-037 | ✅ 已实装（见 §5） |

## 2. Q-034 缓存目录与清除（已实装）

- 位置：`%APPDATA%\LoomMD\cache\<文档路径 SHA-256 前 16 位>.json`
  （其他平台 `$XDG_CONFIG_HOME/loommd/cache/` 或 `~/.config/loommd/cache/`）。
- 兼容：新位置没有缓存时读一次旧位置（文档同目录 `*.zh.cache.json`）；之后保存只写新位置。
- 清除：设置页 › 翻译 › 「清除缓存…」→ 确认对话框 → 删除缓存目录下全部 `*.json`，
  内存缓存同步清空、当前视图回到未译。原文与导出文件不受影响。
- 二次翻译命中：缓存 scope（模型 + 提示词版本）不变；换文档/重启后仍按内容哈希命中。
- 缓存目录不可用时（无 APPDATA/HOME）退回文档同目录，保持旧行为。
- 保存缓存时顺手 `create_dir_all` 缓存目录（首次翻译目录还不存在）。

## 3. Q-035 多模型商（已实装）

`loommd-config` 新增 `ProviderKind`（DeepSeek / OpenCode Go / 智谱 GLM / 自定义）：

| 预设 | base_url | 默认模型 | 关闭思考 |
|---|---|---|---|
| DeepSeek | `https://api.deepseek.com` | `deepseek-flash` | `thinking.type = disabled`（官方支持） |
| OpenCode Go | `https://opencode.ai/zen/go/v1` | `deepseek-v4-pro` | 网关透传；不认识时保持关闭开关 |
| 智谱 GLM | `https://open.bigmodel.cn/api/paas/v4` | `glm-5.2` | `thinking.type = disabled`（GLM-5.3 起不再支持，故默认取 5.2） |
| 自定义 | 手填 | 手填 | 按开关发送 |

- 设置页：模型商下拉（选中即填 base_url / 默认模型），base_url 与模型仍可手改（自定义）。
- 「拉取模型」：后台 `GET {base_url}/models`（OpenAI 兼容），解析 `data[].id`；
  成功后填入第一个模型，并多出一行「可用模型」下拉，选中即写回模型框。
  换模型商会清空这份列表（它属于上一个服务）。
- 「测试连接」：同一请求 + 现有三层超时；成功显示延迟与模型数，失败显示原因。
- 缓存 scope 已含模型名：换模型/模型商后旧译文不命中，互不冒充。
- provider 接口扩展：`list_models() -> Result<Vec<String>, ProviderError>`（`TranslationProvider`
  加默认实现返回 `Unsupported`，OpenAI 兼容实现真正请求）。
- 非 OpenAI 兼容的服务没有 `/models`：拉取失败不阻断手填模型。

## 4. Q-036 窗口化翻译（探针先行）

已核实的能力：

- `TextViewState::list_state()` 公开；`ListState` 提供 `logical_scroll_top() -> ListOffset { item_ix,
  offset_in_item }`、`bounds_for_item(ix)`、`viewport_bounds()`、`set_scroll_handler(...)`。
- `RenderedText::range_for_source(source_range)` 把源码范围映射到渲染文本。

**待探针验证**：TextView 的块索引是否与 `split_units` 的单元一一对应。
两者都用 `markdown` 同源解析，但 TextView 可能把列表 / 引用块拆成不同粒度的块。
探针：在真实长文档上打印 `list_state.item_count()` 与 `units.len()`，并比较前 N 个块的源码起点。

设计（探针通过后）：

- 翻译调度从「按文档顺序遍历 targets」改为**可视优先队列**：
  - 视口内单元优先；上下各预取一屏；
  - 滚动位置变化（`set_scroll_handler` 回调）重新计算窗口；
  - 没有可视目标时**不发请求**（暂停），滚回来再继续。
- 已完成/已缓存的段直接跳过；失败段留在队列尾部重试。
- 边界：快速滚动时不为每个中间位置发请求（滚动停止 150ms 后再调度）。
- 如果块索引与单元不能一一对应：先用 `reveal_range` + `range_for_source` 做映射，
  或在 App 侧按单元逐块测量；两者都需要额外探针数据再定。

**实装结论（2026-12-05）**：探针确认四个文档的 TextView 块数**恰好等于** Markdown 顶层块数
（roadmap 24/17、gallery 50/17、sample 17/15、long 2258/1976 的块数都等于顶层块数），
所以窗口按顶层块索引直接映射。`set_scroll_handler` 实测不回调滚轮滚动，
改为 400ms 轮询 `ListState::logical_scroll_top().item_ix`；译文视图的渲染块数更多，
用比例近似 + 前后各一块预取。真机 long.md 首屏只译 8 段，滚动后继续，缓存共 13 段。

## 5. Q-037 流式回填（已实装）

现状约束（P-018）：整篇一个 `TextView` 时，`set_text` 走全量替换；即使节流重绘，
非追加替换会让 `render_root` 重置列表、**把滚动位置顶回顶部**，无法用于流式。

**实装方案：块级列表 + 原位追加。**

- `loommd-translate::render_blocks`：把译文按**顶层块**切成一段段 Markdown（第 i 段对应
  `block_ranges[i]`）；块内单元之间的原文（列表符号、引用前缀）原样保留，块间空行由行距代替。
  `partial = Some((unit_key, text))` 只替换正在生成的那个单元。
- 右栏译文改为 `gpui::list`（可变行高、虚拟化）：一行一个顶层块，每行 `TextView::markdown`
  按稳定的行 id 持有自己的解析状态。行内容增长时 `TextView` 走追加解析，不会重置滚动。
- 流式：后台 `on_chunk` 只往 `Arc<Mutex<String>>` 追加；UI 每 150ms 读一次，变化才重建
  片段并 `remeasure_items` 该行。完成时整块内容仍是追加（最终译文以部分译文为前缀），
  同样不触发全量替换。
- 顺序：翻译任务逐段串行，`streaming` 只指向当前最早未完成的单元；窗口批次也按文档顺序。
  不存在「后块先回填」；将来若并发，必须按块索引缓冲、前序全部完成后才提交。
- 滚动位置：`ListState::logical_scroll_top().item_ix` 现在直接是顶层块索引，窗口翻译的
  比例映射退化为 1:1（`visible_source_blocks` 保留，传入相同总数）。
- **大纲标题跟随译文**：标题单元的缓存译文（或正在流式的部分译文）转纯文本后显示；
  未译标题保留原文——文档译到哪，大纲就显示到哪，不会整篇提前翻译。跳转改用
  `scroll_to_reveal_item` 按顶层块定位，不再依赖渲染文本的字节范围。

**固有代价**（方案 B 的取舍，已记入 roadmap）：

- 选择只能跨行内文本，不能跨块拖选复制；
- 脚注定义 / 链接引用定义是独立顶层块，跨块引用在单块内解析不到；
- 长文档的每行 `TextView` 在滚出/滚回时重新解析该块（虚拟化的代价，块较小）。

**串行基线（2026-12-06，真实 DeepSeek `deepseek-flash`）**：6 个短单元整窗串行 22.3s，
单段 2.7–5.2s（平均 3.7s）。下一步可评估 3 路或可配置并发；并发仍须按块索引缓冲、
前序完成后按序提交（backlog 已记）。

## 6. 验收

- Q-034：已真机验证（缓存写入用户目录、文档目录无缓存、清除后目录为空且视图回原文）。
- Q-035：已真机验证（DeepSeek `/models` 返回 `deepseek-flash` / `deepseek-v4-pro`；
  「拉取模型」填入第一个并出现「可用模型」下拉；选 `deepseek-v4-pro` 写回模型框；
  「测试连接」显示「2 个模型，106 ms」）。
- Q-036：探针数据先入库；真机验证"滚到哪译到哪、窗口下暂停"。
- Q-037：已真机验证（mock）——`sample.md` 首段部分译文从 8 字长到 64 字，块 1→2→3 依次回填；
  `long.md` 流式期间滚动到第 1/2 组，视图保持在原地、窗口翻译继续；单测 2 条
  （逐块切分、只替换流式单元）。
