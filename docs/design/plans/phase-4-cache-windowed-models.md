# Phase 4：缓存目录、窗口化翻译、流式回填与多模型商

- 状态：Q-034 已实装（2026-12-05）；Q-035 已实装（2026-12-06）；Q-036 已实装；Q-037 待实施（原地逐块回填）
- 日期：2026-12-05
- 关联：[roadmap](../roadmap/00-roadmap.md) · [phase-3-translation-polish.md](phase-3-translation-polish.md)
- 何时读：改动翻译调度、缓存位置或设置页 provider 前

## 1. 需求与拆分

| 需求 | 任务 | 状态 |
|---|---|---|
| 缓存移出文档目录、可清除、二次翻译命中 | Q-034 | ✅ 已实装 |
| 内置常用模型商、填 key、拉取可用模型、测试连接 | Q-035 | ✅ 已实装 |
| 长文档按窗口翻译：滚到哪译到哪，窗口以下暂停 | Q-036 | 探针待做 |
| 译文流式回填 | Q-037 | 方案待定（见 §4） |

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

## 5. Q-037 流式回填（方案待定）

现状约束（P-018）：右栏整篇是一个 `TextView`，`set_text` 全量重排；10 万字约 52ms/次。
每 token 刷新会直接卡死，所以 Q-030 只做了顶栏字数。

两个候选：

- **A. 流式预览卡片**：右栏当前翻译段的位置浮一张"正在生成"卡片，每 100–150ms 更新它的文本；
  完成后合入整篇 `render_view`。改动小，但文字不是"原地"回填。
- **B. 逐块渲染架构**：右栏改成块级虚拟列表，每块一个 `TextView`（或自绘），流式只更新当前块。
  真正原地回填，但滚动同步、选择、宽度变化、缓存复用全部要重建，属架构级工程。

建议先做 A 验证体验，若所有者要求"必须是原位置回填"再评估 B。

## 6. 验收

- Q-034：已真机验证（缓存写入用户目录、文档目录无缓存、清除后目录为空且视图回原文）。
- Q-035：已真机验证（DeepSeek `/models` 返回 `deepseek-flash` / `deepseek-v4-pro`；
  「拉取模型」填入第一个并出现「可用模型」下拉；选 `deepseek-v4-pro` 写回模型框；
  「测试连接」显示「2 个模型，106 ms」）。
- Q-036：探针数据先入库；真机验证"滚到哪译到哪、窗口下暂停"。
- Q-037：按选定方案验收（A：卡片逐字增长；B：原位置逐字增长）。
