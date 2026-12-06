# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-06（会话主题：**Q-038 模型配置对齐参考产品（第一切片）**）

## 当前状态（对照 roadmap 看板）

- **Q-038 🔄 进行中（分轮）**：第一至三切片已完成——数据模型 v3、模型页服务卡片、
  彩色品牌标识、models.dev 目录手动更新、启用开关与默认回退、编辑弹窗左右两栏、
  添加服务网格。剩余：目录联动收尾与所有者手验。
- **Q-037 ✅**：译文原地流式回填、按序、大纲标题同步译文。
- **Q-036 / Q-035（v1，被 Q-038 取代）/ Q-034 / Q-033 / Q-032 / Q-030 ✅**；
  Q-031 待手验；Q-027 待目测。
- **串行翻译基线**：DeepSeek flash，6 个短单元 22.3s，单段 2.7–5.2s（平均 3.7s）。
  并发（3 路 / 可配置）在 backlog，顺序提交约束见 roadmap。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 参考产品（所有者提供）

- `E:\Warehouse\AIwork\LoomHarness`：TS/Electron；`ModelSection.tsx`、`ProviderDialog.tsx`、
  `shared/catalog.ts`、`main/models-dev-catalog.ts`。
- `E:\Warehouse\Github\PI-Desktop`：Rust `crates/host-core`（SQLite + reqwest）+ Electron UI。
- 最终形态：服务卡片 + 开关 + 「…」菜单；添加服务弹窗（筛选服务网格）；
  编辑弹窗左右两栏（可用模型列表 + 已添加模型参数展开）；models.dev 目录手动更新。
- 只吸收形态，不照搬技术栈（不引入 SQLite / OAuth / 会话）。

## 本轮完成了什么（Q-038 第一切片）

- **配置 v3**：`ProviderProfile` 加 `enabled` / `key_env`，协议加 Anthropic；
  `ModelProfile` 加 `enabled` / `context_window` / `max_output` / `reasoning` / `attachments`。
  v1 / v2 读入自动补齐并写回；`ensure_default_model` 只选启用商 / 模型；读入即回退。
- **模型页**：每个模型商一张卡片（品牌彩色标识、名称、域名、模型数、默认标记、
  启用开关、「…」菜单：编辑 / 测试连接 / 删除）；右上「添加供应商」；底部目录状态行。
- **彩色 logo**：内置 Simple Icons（CC0）SVG（`assets/provider-logos/`），按名称 / 域名 /
  模型前缀识别，未命中用品牌色首字母块；浅色圆角底保证暗色主题可见。
- **目录**：`loommd-translate::catalog` 手动拉取 `https://models.dev/api.json`（8MB 上限），
  缓存 `{配置目录}/cache/models-dev.json`，启动只读；设置页显示模型数与更新时间。
- **弹窗保留字段**：编辑已有实例时保留 `protocol` / `enabled` / `key_env`，不会因保存被重置。
- **编辑弹窗左右两栏**（第二切片）：左侧「该服务的模型」用目录 + 服务拉取列表，搜索 /
  全选 / 清空 / 勾选；右侧「已添加模型」搜索、启用开关、逐个展开上下文 / 输出 / 推理开关 /
  附件；勾选时用目录回填参数与显示名，打开弹窗时也补全旧模型的空参数。
- **添加服务网格**（第三切片）：右上「添加服务」打开可筛选的 13 个常用 OpenAI 兼容服务
  卡片（+ 自定义端点），选中后关闭网格并进入编辑弹窗，预填名称 / 地址 / 内部 ID。
- 页面拆分：`settings_models.rs`（页面）+ `settings_models/{editor,fetch,picker,right,view}.rs`；
  `loommd-config/src/model.rs`（模型类型与 v1 迁移）。

## 验收证据（分级，不混用）

- **passed（真机，临时配置目录 + `--mock-translator`）**：
  - 服务卡片正确显示 DeepSeek（蓝）与 MiniMax（红）品牌标识；「…」菜单弹出。
  - 停用默认商 DeepSeek 后，默认模型自动回退到 MiniMax / MiniMax-M2.7，卡片显示「已停用」。
  - 「更新模型目录」拉取成功，缓存 6.7MB，页面显示「9887 个模型 · 今天更新」。
  - 编辑弹窗：左侧列出 DeepSeek 目录 4 个模型、勾选 2 个；右侧摘要「上下文 1.0M · 输出 393K ·
    low/high/max」；展开后可见上下文 / 输出 chips、推理开关、附件「图片 / PDF」；保存后
    `context_window` / `max_output` / `reasoning` 写入配置。
  - 添加服务：网格显示 13 个服务 + 自定义端点，彩色 logo；选 DeepSeek 后关闭网格、打开
    编辑弹窗并预填名称 / 地址。
- **passed（单测）**：目录解析 / 查找 / 缓存损坏回退 4 条；v3 迁移、启用过滤与回退 2 条；
  原有 26 条 config 测试。
- **passed（门禁）**：fmt、clippy `-D warnings`、`cargo test --workspace --locked`、
  check-size、check-secrets。
- **not run**：真实 provider 的测试连接 / 拉取 / 翻译；目录过期提示；从其他工具导入。

## 下一步（按方案 §10.2）

1. **目录联动收尾**：模型别名编辑、按模型连通性、「从其他工具导入」按需。
2. 所有者手验：Q-038 模型页 / 编辑弹窗 / 添加服务；Q-031 另存为 / 导出到；Q-027 图标；
   Q-037 手感。
3. 并发翻译（backlog）：3 路 / 可配置，按块索引缓冲、顺序提交。

## 坑与注意

- **GPUI 自绘按钮在居中 `v_flex` 里点击不命中**：放进 `setting_row` 右侧或
  `h_flex().justify_end()` 后正常；模型页按钮已放右上。
- **自动化点击前必须确认目标窗口在前台**：`SetForegroundWindow` 可能失败，
  用 `WScript.Shell.AppActivate(pid)` + 截图确认；截图抓到别的窗口时不要继续点。
- **弹窗底部按钮点击区域偏下**：自动化点击落在中心偏下约 8px；手点不受影响。
- **目录缓存**：`models-dev.json` 是 `{fetchedAt, raw}` 包装；`fetch()` 必须把
  `fetched_at` 写进 Catalog，否则页面只显示模型数不显示更新时间。
- **停用默认承载商**：`after_models_changed` 与 `Config::load` 都要 `ensure_default_model`，
  否则默认下拉为空。
- **`--mock-translator` 下不重建 provider**：模型页操作只改配置；测试连接仍需真实 key。
- **models.dev 目录**：6.7MB、9887 个模型；只手动更新，不打包进仓库。
- **顶栏进度文本会把图标挤左**；设置页消息行出现/消失会让卡片跳 ~25px。
- **系统文件对话框不要靠 UIA / SendKeys 做验收**：模态栈元素 `IsEnabled=False`。
- **临时真机探针**：用完删 `tmp/q0*` 与临时 `APPDATA` 目录。
