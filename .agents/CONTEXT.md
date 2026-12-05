# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-031 文件对话框 + Q-032 大纲导航**；看板 Q-001~Q-032 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-032 ✅ 真机验证通过**：顶栏「大纲」→ 标题列表（按层级缩进）→ 点标题右栏滚到该节；
  译文视图按锚点跳；源码布局禁用；无标题空态。
- **Q-031 ✅ 代码与门禁收口，验收部分待手验**：打开文件真机通过；另存为 / 导出到的最终落盘
  在自动化环境未能完成（系统对话框），待所有者手验。
- **Q-030 ✅ 助手代验（所有者授权）**：段内字数、失败重试、表格直出，亮 / 暗色均确认。
- **Q-027 品牌图标：资产已交付，待所有者目测**（窗口图标 / 打包 / README 引用仍在 backlog）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-032 + Q-031）

- **大纲数据**：`loommd-md/src/outline.rs` 递归遍历全部块收集 Heading（depth / 去标记文本 / 源范围），
  容器内标题也能找到；4 条单测。
- **译文锚点**：`loommd-translate` 新增 `render_view_anchored`，为每个 Heading 单元记录
  「原文范围 → 渲染文本范围」；`render_view` 改为调用它，现有行为不变；2 条单测。
- **面板与跳转**：`loommd-app/src/outline.rs` 的 `render_outline_button`（Popover，触发按钮在顶栏
  布局组右侧）+ `reveal_heading`；面板 240 宽、420 高上限、可滚动、按 depth 缩进、空态文案。
  跳转：未开译文用大纲项源范围直接 `preview_state.reveal_range`；译文视图现算锚点后
  `view_state.reveal_range`；源码布局按钮禁用（`icon_button` 灰态）。
- **Q-031**：打开文件（`Ctrl+O`）/ 另存为（`Ctrl+Shift+S`）/ 导出到（更多面板），平台原生对话框；
  另存为切路径 / 标题 / 缓存 / recent；导出到复用导出逻辑，覆盖确认由系统对话框承担。

## 验收证据（分级，不混用）

- **passed（真机，Q-032）**：`00-roadmap.md` 点大纲 → 面板列出 6 个标题、二级缩进正确；
  点「3. Backlog」→ 右栏滚到 Backlog 表格（译文视图，锚点路径）；源码布局按钮变灰；
  无标题文档显示「本文档没有标题」。
- **passed（真机，Q-031 打开文件 / 默认导出）**：见上一轮记录。
- **partial（Q-031 另存为 / 导出到）**：对话框与建议名正确、系统覆盖确认出现；最终落盘未代验。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`
  （143 个测试：Q-031 +1、Q-032 +6）、check-size、check-secrets。
- **not run**：大纲面板在亮色主题下的观感（暗色已验证）；当前章节高亮（未做）。

## 上一轮（Q-030 / Q-031）

- Q-030：`App.streamed: Arc<AtomicUsize>` + 200ms 轮询做段内字数；`only_keys` 收窄失败重试；
  表格译文不套引用块。详见 `phase-3-translation-polish.md`。
- Q-031：`file_dialog.rs` 三个对话框方法 + `with_md_extension`；更多面板三行；快捷键两行。
  详见 `phase-3-file-dialogs.md`。

## 下一步（按优先级，注明阻塞项）

1. **所有者手验 Q-031 的另存为 / 导出到**：确认新文件内容、标题切新路径、原文件不动。
2. **所有者目测 Q-027 品牌图标**；认可后再接窗口图标 / 打包 / README。
3. 可选（均有触发条件，不主动做）：大纲当前章节高亮 / 折叠子树、列表视图、`+` 新建 / 拖拽、
   缓存淘汰、独立进度条、失败自动重试、DPAPI、README 旧交互对齐（已记 backlog）。
4. 阅读主线可继续：代码块语言高亮（首轮只做 Markdown 语法高亮）。

## 坑与注意

- **大纲跳转不要自算像素**：用 `TextViewState::reveal_range`（异步、最新请求生效）；范围必须是
  **当前 TextView 文本**的字节偏移——预览视图是 `source`，译文视图必须用 `render_view_anchored`
  的锚点换算，否则会跳错位置。
- **`render_view_anchored` 的对照锚点只覆盖原文标题**（不含后面的译文引用块），跳转后标题贴顶最好读；
  仅译文模式覆盖译文（未译时是原文）。
- **`Heading` 文本从文本叶子拼**（Text / InlineCode / InlineMath），不要用 `doc.slice` 后再去标记，
  行内格式会留下 `**` / 反引号。
- **Popover 的 trigger 位置会被翻译进度挤动**：进度出现时布局组左移，截图点按钮前先确认当前 x。
- **系统文件对话框不要靠 UIA / SendKeys 做验收**：模态栈元素 `IsEnabled=False`，`SendKeys` 焦点会
  落到文件列表、输入变成增量搜索；最终确认只能由人点。
- **`switch_to` 写空缓存**：切换文档先 `save_cache()`，上一篇未翻译时会留下空 `*.zh.cache.json`。
- **流式计数不能从 `on_chunk` 直接碰 UI**：只写 `Arc<AtomicUsize>`，UI 用 200ms 轮询读。
- **流式增量不要写进右栏**：`TextView` 每次 `set_text` 全量重排（P-018）。
- **表格译文不能套引用块**：`> |` 会把表头与分隔行拆成引用文本。
- **`start_translation` 是 `Option<Vec<String>>`**：`None` 走 `plan().missing`；`Some` 按 key 过滤。
- **顶栏 `WindowControlArea::Drag` 会吃掉子元素点击**：可点元素必须放在 Drag 区之外。
- **临时真机探针**：`python` 起本地 SSE 服务 + `LOOMMD_*` 环境变量；截图 `CopyFromScreen`；
  用完删 `tmp/q0*` 与 `*.zh.cache.json` 测试产物。
