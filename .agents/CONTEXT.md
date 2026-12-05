# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-033 缓存淘汰与导出确认**；看板 Q-001~Q-033 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-033 ✅ 真机验证通过**：缓存按 scope 限额（1000/scope，在用键全保留）；
  默认导出覆盖确认（首次直接写、二次不弹、外部改文件后弹确认、取消保留改动）。
- **Q-032 ✅ 真机验证通过**：大纲导航（标题树 + 译文锚点 + `reveal_range`）。
- **Q-031 ✅ 代码与门禁收口，验收部分待手验**：打开文件真机通过；另存为 / 导出到的最终落盘
  在自动化环境未能完成（系统对话框），待所有者手验。
- **Q-030 ✅ 助手代验**；**Q-027 品牌图标待所有者目测**（窗口图标 / 打包 / README 在 backlog）。
- Q-023 审查遗留四条：流式增量 → Q-030 收；缓存淘汰、导出确认 → Q-033 收；
  **DPAPI 仍在 backlog**（建议单独一轮：新增平台依赖 + 明文迁移，先定口径）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-033）

- **缓存限额**：`TranslationCache::prune(keep_keys, max_per_scope)` 按 scope 分组，
  当前文档在用键全保留，其余按 BTreeMap 顺序补到每 scope 1000 条（`MAX_CACHE_ENTRIES_PER_SCOPE`）；
  `App::save_cache` 在写盘前调用。不同 scope 互不挤占，换回旧模型仍能在自己的限额内命中。
- **导出确认**：`export` 拆出 `export_now`；默认导出前若目标存在且不是
  `App.last_export` 记录的「路径 + mtime」同一文件，弹「覆盖导出文件？」（取消 / 覆盖）。
  「导出到…」仍由系统保存对话框确认，不重复弹。
- **i18n**：`ExportOverwriteTitle` / `ExportOverwriteDescription` / `ExportConfirm`。
- **文档**：方案 `phase-3-cache-and-export-safety.md`；roadmap Q-033 + backlog 三行结单；
  CHANGELOG 一节；本卡重写。

## 验收证据（分级，不混用）

- **passed（真机，Q-033 导出）**：同一文档连续导出两次——第二次 mtime 更新且无弹窗（预期覆盖）；
  外部 `Add-Content` 改导出文件后点导出——弹出「覆盖导出文件？」，取消后外部内容仍在，
  再导出点「覆盖」后外部内容消失、顶栏「已导出 …」。
- **passed（单测，Q-033 缓存）**：`prune` 3 条——按 scope 分别限额、在用键超限保留、跨 scope 不挤占。
- **passed（真机，缓存不误删）**：翻译 3 段后缓存文件仍保留条目，正常命中。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`
  （146 个测试：Q-033 +3）、check-size、check-secrets。
- **not run**：1000+ 条真实缓存的裁剪（构造用例由单测覆盖）；缓存裁剪后旧文档重译的耗时（未测）。

## 上一轮（Q-031 / Q-032）

- **Q-032 大纲**：`loommd-md::outline` 递归标题树；`render_view_anchored` 映射译文范围；
  顶栏 Popover 面板、按 depth 缩进、源码布局禁用、空态。详见 `phase-3-outline-navigation.md`。
- **Q-031 文件对话框**：`Ctrl+O` / `Ctrl+Shift+S` / 导出到；平台原生对话框；另存为切路径与缓存。
  详见 `phase-3-file-dialogs.md`（另存为 / 导出到待手验）。

## 下一步（按优先级，注明阻塞项）

1. **所有者手验 Q-031 的另存为 / 导出到**：确认新文件内容、标题切新路径、原文件不动。
2. **所有者目测 Q-027 品牌图标**；认可后再接窗口图标 / 打包 / README。
3. **DPAPI**（Q-023 最后一条）：所有者 2026-12-05 看过「回退明文 / 严格模式」两种口径后
   **选择暂不做**，留到对外发布前再议（backlog 已注明）。
4. 可选：大纲当前章节高亮 / 折叠子树、列表视图、`+` 新建 / 拖拽、独立进度条、
   代码块语言高亮、README 旧交互对齐（已记 backlog）。

## 坑与注意

- **缓存限额只约束历史残留**：`prune` 的 `keep_keys` 必须传当前文档 units 的 key；
  `save_cache` 的三个调用路径（翻译结束 / 切文档 / 关窗）都依赖它。切文档时调用点在替换
  `units` 之前，传的是上一篇的 key——这是有意的（保存的是上一篇缓存）。
- **导出确认靠 mtime 判定**：外部改动会改 mtime → 弹确认；同一文件连续导出记录的是
  上次写后的 mtime → 不弹。App 重启后 `last_export` 为空 → 首次覆盖会弹（正确）。
- **`export_now` 是唯一写导出文件的入口**：默认导出与「导出到」都走它，`last_export` 才不会漏记。
- **系统文件对话框不要靠 UIA / SendKeys 做验收**：模态栈元素 `IsEnabled=False`，焦点会落到文件列表；
  最终确认只能由人点。
- **大纲跳转**：`reveal_range` 的范围是**当前 TextView 文本**的字节偏移；译文视图必须用
  `render_view_anchored` 的锚点换算。
- **`Heading` 文本从文本叶子拼**（Text / InlineCode / InlineMath），不要切片后去标记。
- **`switch_to` 写空缓存**：切换文档先 `save_cache()`，上一篇未翻译时会留下空 `*.zh.cache.json`。
- **流式计数不能从 `on_chunk` 直接碰 UI**：只写 `Arc<AtomicUsize>`，UI 用 200ms 轮询读。
- **流式增量不要写进右栏**：`TextView` 每次 `set_text` 全量重排（P-018）。
- **表格译文不能套引用块**：`> |` 会把表头与分隔行拆成引用文本。
- **`start_translation` 是 `Option<Vec<String>>`**：`None` 走 `plan().missing`；`Some` 按 key 过滤。
- **顶栏 `WindowControlArea::Drag` 会吃掉子元素点击**：可点元素必须放在 Drag 区之外。
- **临时真机探针**：mock provider（`--mock-translator`）不花 token；截图 `CopyFromScreen`；
  用完删 `tmp/q0*` 与 `*.zh.cache.json` 测试产物。
