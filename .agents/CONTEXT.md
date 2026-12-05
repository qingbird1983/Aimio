# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-034 缓存目录与清除**；Q-035~Q-037 已建单）

## 当前状态（对照 roadmap 看板）

- **Q-034 ✅ 真机验证通过**：缓存写入 `%APPDATA%\LoomMD\cache\<hash>.json`，文档目录不再产生
  `*.zh.cache.json`；设置页「清除缓存…」确认后清空目录、当前视图回原文；旧位置缓存只读兼容。
- **Q-033 ✅**：缓存按 scope 限额 + 默认导出覆盖确认。
- **Q-032 ✅**：大纲导航；**Q-031 ✅ 代码收口，另存为 / 导出到待手验**；
  **Q-030 ✅ 代验**；**Q-027 品牌图标待目测**。
- **Q-035 未开始**：内置模型商 / 拉取模型 / 测试连接（设计见 phase-4 方案）。
- **Q-036 未开始**：窗口化翻译（探针先行）。
- **Q-037 未开始**：流式回填（方案 A 预览卡片 / B 逐块渲染待定）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-034）

- **缓存位置**：`loommd-config::cache_dir()` = 配置目录下 `cache/`；
  `loommd-translate::cache_path(cache_dir, doc)` 用文档路径 SHA-256 前 16 位命名。
  `load_cache` 先读新位置，空则读旧位置（文档同目录），返回的始终是新路径——之后只写新位置。
- **目录创建**：`TranslationCache::save` 写盘前 `create_dir_all(parent)`（首次翻译时缓存目录可能不存在）。
- **清除缓存**：设置页 › 翻译 ›「清除缓存…」→ 确认对话框（`clear_translation_cache`）→
  删除缓存目录下全部 `*.json`，内存缓存重置并按当前模型重建 scope，`sync_visible_pane` 回原文。
  无配置目录时回退删除当前文档的旧缓存文件。
- **文案**：9 条（清除缓存行 / 确认 / 完成 / 失败等）。
- **规划**：`phase-4-cache-windowed-models.md` 覆盖 Q-035（模型商）、Q-036（窗口化）、Q-037（流式回填）。

## 验收证据（分级，不混用）

- **passed（真机，Q-034）**：mock 翻译 3 段后 `%APPDATA%\LoomMD\cache\26c9636b8c51c60f.json`
  出现（507B），`tmp` 下无 `*.zh.cache.json`；设置页清除确认后缓存目录 json 数为 0，
  顶栏「已清除译文缓存」、正文回原文。
- **passed（单测，Q-034）**：`cache_path` 在缓存目录、`legacy_cache_path` 旧位置、
  `load_cache` 旧→新优先级、`prune` 3 条。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`、
  check-size、check-secrets。
- **not run**：无配置目录时的回退删除（自动化环境有 APPDATA）；旧缓存文件自动迁移后的首次保存
  （读取兼容有单测，保存写新位置逻辑同一路径）。

## 上一轮（Q-031~Q-033）

- Q-031 文件对话框（打开 / 另存为 / 导出到，待手验）；Q-032 大纲导航；Q-033 缓存限额与导出确认。

## 下一步（按优先级，注明阻塞项）

1. **Q-035 模型商**：`ProviderKind` 预设 + 设置页下拉 + `GET /models` 拉取 + 测试连接。
2. **Q-036 窗口化翻译**：先探针——`list_state.item_count()` 与 `units.len()` 是否一致、
   `set_scroll_handler` 能否拿到滚动位置；通过后做可视优先队列。
3. **Q-037 流式回填**：先定呈现方式（预览卡片 vs 逐块渲染）。
4. **所有者手验**：Q-031 另存为 / 导出到；Q-027 品牌图标目测。

## 坑与注意

- **缓存路径依赖文档绝对路径**：`cache_path` 的哈希输入是 `document.display()`；文档以相对路径
  传入会与绝对路径产生两份缓存。调用方（open/switch_to/save_as）都传绝对路径。
- **`load_cache` 返回的路径永远是新的**：旧缓存命中后第一次保存才写新位置；不要用旧路径回写。
- **首次写缓存目录不存在**：`TranslationCache::save` 自己 `create_dir_all`；调用方不要假设目录存在。
- **清除缓存是破坏性动作**：必须走确认对话框；清空后当前 `cache` 要重建 scope，否则后续翻译
  写进旧 scope 的键。
- **窗口化翻译的块索引**：TextView 的 `ListState` 是它的块粒度，和 `split_units` 不一定一一对应；
  Q-036 先用真实文档比对 `item_count` 与 `units.len()`，不要直接按索引映射。
- **流式回填不能每 token 刷新整篇**：`TextView::set_text` 全量重排（P-018）；方案 A 用独立预览卡片，
  方案 B 才做逐块。
- **系统文件对话框不要靠 UIA / SendKeys 做验收**：模态栈元素 `IsEnabled=False`。
- **大纲跳转**：`reveal_range` 的范围是当前 TextView 文本的字节偏移；译文视图要用锚点换算。
- **导出确认靠 mtime**：同一文件连续导出不弹；外部改过（mtime 变）才弹。
- **流式计数**：`Arc<AtomicUsize>` + 200ms 轮询，不在 `on_chunk` 里碰 UI。
- **临时真机探针**：`--mock-translator` 不花 token；截图 `CopyFromScreen`；用完删 `tmp/q0*`。
