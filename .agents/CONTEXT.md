# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-030 代验 + Q-031 文件对话框**；看板 Q-001~Q-031 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-031 ✅ 代码与门禁收口，验收部分待手验**：打开文件（`Ctrl+O`）真机通过；
  另存为（`Ctrl+Shift+S`）/ 导出到（更多面板）对话框与建议名正确，最终落盘在自动化环境未能完成。
- **Q-030 ✅ 助手代验（所有者 2026-12-05 授权）**：亮 / 暗色下段内「本段 N 字」、失败重试按钮、
  表格译文直出均已验证。
- **Q-027 品牌图标：资产已交付，待所有者目测**（窗口图标 / 打包 / README 引用仍在 backlog）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-031 + Q-030 暗色复验）

- **打开文件**：`file_dialog.rs` 的 `prompt_open_file`；`Ctrl+O` 与「更多 › 打开文件…」两个入口。
  平台没有初始目录参数，选完文件后把父目录加入工作区再 `open_document`（未保存确认走原链路）。
- **另存为**：`prompt_save_as` + `save_as`；无扩展名补 `.md`（`with_md_extension` 单测）；
  成功后路径 / `Document::Loaded.name` / `saved_text` / `dirty` / 译文缓存文件 / recent / 工作区一起切新路径。
- **导出到**：`prompt_export_to` + `export_to`；默认名 `<stem>.zh.md`，覆盖确认由系统保存对话框承担。
- **入口**：更多面板新增三行（打开文件 / 另存为 / 导出到），设置页快捷键表加两行；无文档时另存为与
  导出（含导出到）灰掉，打开文件恒可用。
- **Q-030 暗色复验**：暗色下段内字数（「翻译 1/4 · 本段 228 字」）、失败提示、重试按钮均清晰可读；
  重试后「翻译完成 1/1 段」，服务日志确认只发失败段 1 个请求。

## 验收证据（分级，不混用）

- **passed（真机，Q-031 打开文件）**：`Ctrl+O` → 系统「打开」对话框（按钮文案「打开 Markdown 文件」）→
  选 `phase-3-translation-polish.md` → 标题 / 面包屑切换、侧栏 `design › plans` 展开并高亮、父目录进工作区。
- **passed（真机顺带，Q-031 默认导出）**：点「更多 › 导出译文」→ 顶栏「已导出 …phase-3-file-dialogs.zh.md」。
- **passed（真机，Q-030 暗色）**：段内字数、失败提示、重试按钮在深色主题下可读且可用。
- **partial（真机，Q-031 另存为 / 导出到）**：保存对话框弹出、初始目录与建议名正确；
  点保存时系统弹出「确认另存为 … 已存在，要替换吗」→ 覆盖确认链路由平台承担。
  **最终落盘与路径切换未完成**：自动化环境里 UIA / 键盘对模态文件对话框输入不稳定
  （文件名框被列表选择覆盖、Enter 只导航不确认），留待所有者手验。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`
  （137 个测试，本轮新增 1：`with_md_extension`）、check-size、check-secrets。
- **not run**：无文档启动时三项的禁用态截图（代码条件为 `Document::Loaded` 判断，未单独截图）。

## 上一轮（Q-030 主体）

- 段内进度：`App.streamed: Arc<AtomicUsize>` + provider `on_chunk` 计数 + 200ms 轮询，顶栏「本段 N 字」。
- 失败重试：`start_translation(only_keys)` + 翻译组 `RotateCcw` 按钮，重试只发失败 key。
- 表格直出：对照模式 `UnitKind::Table` 不套引用块，原文表 + 译文表并排；`view.rs` 单测锁定。
- 详见 `docs/design/plans/phase-3-translation-polish.md`。

## 下一步（按优先级，注明阻塞项）

1. **所有者手验 Q-031 的另存为 / 导出到**：点一次，确认新文件内容、标题切新路径、原文件不动、
   覆盖确认只出现一次。
2. **所有者目测 Q-027 品牌图标**；认可后再接窗口图标 / 打包 / README。
3. 可选（均有触发条件，不主动做）：缓存淘汰、独立进度条、失败自动重试、DPAPI、导出覆盖确认
   （现已由系统对话框承担）、大纲导航、列表视图、`+` 新建 / 拖拽、40+ 卡压测。
4. README「使用」段仍写旧交互（状态栏 / 四视图），已记 backlog，等所有者要求改 README 时一并收。

## 坑与注意

- **系统文件对话框不要靠 UIA / SendKeys 自动化做验收**：模态栈里元素会 `IsEnabled=False`，
  `ValuePattern.SetValue` 失败；`SendKeys` 的焦点可能落在文件列表，输入变成增量搜索、文件名框被选中项
  覆盖；Enter 在完整路径上通常只导航不确认。真机验收必须由人点最后一下。
- **gpui-pre 的打开对话框没有初始目录**（`PathPromptOptions` 只有 files / directories / multiple / prompt）；
  保存对话框有 `prompt_for_new_path(directory, suggested_name)`，且 Windows 端默认带 `FOS_OVERWRITEPROMPT`。
- **切换文档会写空缓存文件**：`switch_to` 先 `save_cache()` 写上一篇的缓存；上一篇还没翻译时会留下
  `*.zh.cache.json`（空 entries）。是既有行为，不是本轮引入。
- **流式计数不能从 `on_chunk` 直接碰 UI**：回调在 background executor 线程，只能写 `Arc<AtomicUsize>`；
  界面靠 200ms 轮询 `cx.background_executor().timer(...)` + `cx.notify()` 读。
- **流式增量不要写进右栏**：`TextView` 每次 `set_text` 全量重排（P-018）。
- **表格译文不能套引用块**：`> |` 会把表头与分隔行拆成引用文本、整表退化为段落。
- **`start_translation` 是 `Option<Vec<String>>`**：`None` 走 `plan().missing`；`Some` 按 key 过滤 units。
- **重试按钮与进度同位**：只在 `!frozen && !running && !failures.is_empty()` 渲染。
- **顶栏 `WindowControlArea::Drag` 会吃掉子元素点击**：可点元素必须放在 Drag 区之外。
- **gpui-kit 的 SVG 是单色描画**：带颜色的文件图标必须把颜色放进 `RowIcon.tint`。
- **临时真机探针**：`python` 起本地 SSE 服务 + `LOOMMD_*` 环境变量覆盖配置；截图用 PowerShell
  `CopyFromScreen`；用完删 `tmp/q0*` 并停进程。
