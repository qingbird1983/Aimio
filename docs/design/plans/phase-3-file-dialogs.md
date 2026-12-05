# Q-031 文件对话框：打开 / 另存为 / 导出到

- 状态：已实装（2026-12-05）；打开文件真机通过，另存为 / 导出到的最终落盘待所有者手验
- 日期：2026-12-05
- 关联：[roadmap](../roadmap/00-roadmap.md) Q-031 · [standards/10](../standards/10-ui-delivery.md) §3（覆盖确认）
- 何时读：维护文件读写入口、快捷键与「更多」面板前

## 1. 范围与现状

现只能保存回启动时打开的路径、导出固定 `<文档>.zh.md`，无法从界面打开任意文件。
`docs/design/ui/pages.md` 的「打开 / 保存 / 导出对话框」仍是 L0。

本期收三件事：

| 动作 | 入口 | 行为 |
|---|---|---|
| 打开文件 | `Ctrl+O` / 更多面板 | 选一个文件 → 走现有未保存确认 → 切到该文档 |
| 另存为 | `Ctrl+Shift+S` / 更多面板 | 选新路径 → 写当前编辑器内容 → 当前文档切到新路径 |
| 导出到 | 更多面板 | 选路径 → 写译文；默认名 `<文档名>.zh.md` |

**不做**：新建空白文档（另存为只在已打开文档时可用）；多选打开；只显示 `.md` 的扩展名过滤
（gpui-pre 的对话框写死 `All files`，不改上游）。

## 2. 平台能力（已核实 gpui-pre 0.3.15 源码）

- 打开：`cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt })`
  返回 oneshot；取消 = `Ok(None)`。
- 保存：`cx.prompt_for_new_path(directory, suggested_name)`；Windows 走 `IFileSaveDialog`，
  **系统自带覆盖确认**（未显式 `SetOptions`，默认 `FOS_OVERWRITEPROMPT`），应用不再自弹第二个确认框。
- 异步接法与 `add_workspace` 相同：`cx.spawn_in(window, ...)` 里 `receiver.await.ok()?.ok()??`，
  再 `window.update` 回 UI 线程。

## 3. 行为细节

### 打开文件

- gpui-pre 的打开对话框**不提供初始目录参数**（`PathPromptOptions` 只有 files / directories /
  multiple / prompt），初始位置由系统记住上次选择，应用控件不了。
- 选中后先把父目录加入工作区（与命令行打开一致，侧栏才看得到这篇），再 `open_document`
  （它内部按 `dirty` 决定是否弹「保存 / 不保存 / 取消」）。

### 另存为

- 初始目录 = 当前文档所在目录；建议名 = 当前文件名。
- 用户没写扩展名时补 `.md`（`with_md_extension`，纯函数 + 单测）。
- 写盘走现有 `write_document`（原子写：临时文件 → fsync → rename）。
- 成功后：`document_path` / `Document::Loaded.name` / `saved_text` 一起切到新路径，`dirty = false`，
  译文缓存写到新文档的 `<新名>.zh.cache.json` 并切换 `cache_file`，记入 `recent`，父目录加入工作区。
- 失败：保留原路径与脏标记，顶栏给 `保存失败：{error}`。

### 导出到

- 初始目录 / 建议名同导出默认路径（`<stem>.zh.md`）。
- 与默认导出共用 `export_translation` 与 `write_document`；成功提示带目标路径。
- 目标已存在时由系统保存对话框确认覆盖（standards/10 §3 的覆盖确认由平台承担）。

### 入口与禁用

- 「更多」面板在「保存」前后插入：打开文件… / 保存 / 另存为… / 导出 / 导出到…。
- 没有成功载入的文档时：打开文件可用；另存为、导出、导出到禁用（灰行不响应）。
- 源码布局冻结不影响这三项（它们不依赖右栏）。

## 4. 验收

- 门禁：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`。
- 单测：`with_md_extension`（无扩展名补、已有 `.md` / `.markdown` 不动、非 md 后缀不动）。
- 真机（助手代验，所有者 2026-12-05 授权）：
  1. `Ctrl+O` 打开另一篇文档，侧栏出现其父目录，内容与标题正确；
  2. 改一行后 `Ctrl+Shift+S` 存到新路径：新文件内容正确、标题/面包屑切新路径、原文件不动；
  3. 「更多 › 导出到…」导出到新路径，成功提示带路径；同名目标由系统对话框确认覆盖；
  4. 无文档启动时三项的禁用态正确（打开可用，另存为 / 导出灰）。
