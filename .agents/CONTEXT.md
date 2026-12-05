# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-030 翻译体验补完**；看板 Q-001~Q-030 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-030 ✅ 真机验证通过（2026-12-05）**：顶栏段内「本段 N 字」；失败段单独重试；
  对照视图表格译文直出为表格。
- **Q-029 ✅ 所有者验收通过**：阅读区文末 24px 留白 + 底部 16px 渐隐。
- **Q-028 ✅ 所有者验收通过**：侧栏树 / 宫格 / 面包屑三者联动。
- **Q-027 品牌图标：资产已交付，待所有者目测**：`crates/loommd-app/assets/brand/`（SVG ×2、PNG ×8、ICO ×7 帧）；
  窗口图标（需把 ICO 以资源 ID 1 嵌入 exe）/ 打包资源 / README 引用仍在 backlog。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（Q-030）

- **段内进度**：`App.streamed: Arc<AtomicUsize>`，provider 的 `on_chunk` 里按 `chars().count()`
  原子累加；翻译期间每 200ms 轮询一次 `cx.notify()`，`running=false` 自动退出。顶栏文案在
  `streamed > 0` 时切到「翻译 {done}/{total} · 本段 {chars} 字」。段完成 / 结束 / 取消都清零。
- **失败段重试**：`start_translation` 入参改为 `only_keys: Option<Vec<String>>`（`None` = 全部未译）；
  「翻译此段」传 `Some(vec![key])`；翻译组在 `!running && !failures.is_empty()` 时渲染
  `RotateCcw` 按钮，`retry_failed` 取 failures 的 key 走同一条链路。目标选择抽成纯函数
  `translation_targets`（2 条单测：只取匹配 key / 失效 key 被跳过）。
- **表格译文直出**：`render_view` 的对照分支里 `UnitKind::Table` 命中缓存时原文表 + 空行 + 译文表
  直接并排，不套 `> `；其余单元保持引用块。`view.rs` 单测锁定「两张合法表、无 `> |`」。
- **文档**：方案 `docs/design/plans/phase-3-translation-polish.md`；roadmap Q-030 + 决策日志 2 条；
  CHANGELOG 一节；pages.md 两行；本卡重写。

## 验收证据（分级，不混用）

- **passed（真机，2026-12-05）**：真实 DeepSeek，`tmp/q030-translate-test.md`（8 段含长段落与表格）——
  截到顶栏「翻译 4/8 · 本段 3 字」；完成后切对照，原文表（Setting/Meaning）与译文表（设置/含义）
  并排且可读，无引用退化。
- **passed（真机失败 + 重试，2026-12-05）**：本地 HTTP 探针（RETRY-ME 段首次返回 500）——
  顶栏「1 段失败：服务暂时不可用…（HTTP 500）」，翻译组出现重试按钮；点击后「翻译完成 1/1 段」，
  服务日志 6 行确认重试只发了失败段 1 个请求（首译 4 段 + 重试 1 段）。
- **passed（门禁）**：fmt、clippy `--all-targets -D warnings`、`cargo test --workspace --locked`
  （136 个测试，本轮新增 3：表格直出 / 仅 key 过滤 / 失效 key 跳过）、check-size、check-secrets。
- **not run**：暗色主题下的段内字数与重试按钮观感（同一套 token，未单独截图）；
  慢速真实模型下字数的持续增长观感（DeepSeek 段生成快，只截到 3 字瞬间）。

## 上一轮（Q-029 / Q-028 / Q-027 / Q-026）

- **Q-029**：`render_right_pane` 两处 `TextView` 加 `.pb(px(24.))`；外层 `relative` 叠 16px
  主题背景色渐变遮罩。
- **Q-028**：侧栏根行整行点击、目录行展开 + 跳宫格、`sync_sidebar_to_gallery`、`switch_to` 切回文档。
- **Q-027**：品牌图标 L+M 连字，SVG / PNG / ICO + `scripts/export-icons.mjs`。
- **Q-026**：`document_trail.rs` 完整路径链，面包屑逐级可点。

## 下一步（按优先级，注明阻塞项）

1. **等所有者目测 Q-027 品牌图标**；认可后再决定窗口图标 / 打包资源 / README 接线
   （窗口图标：gpui-pre 0.3.15 在 Windows 上从 exe 资源 ID 1 加载 ICO，需要 build.rs + 资源编译依赖）。
2. 可选（均有触发条件，不主动做）：缓存淘汰、流式进度改独立进度条、失败自动重试、
   DPAPI、导出覆盖确认、大纲导航、列表视图、`+` 新建 / 拖拽、40+ 卡滚动压测。
3. 模型侧：单词级漏译（术语表）等所有者觉得影响阅读时再做。

## 坑与注意

- **流式计数不能从 `on_chunk` 直接碰 UI**：回调在 background executor 线程，只能写
  `Arc<AtomicUsize>`；界面靠 200ms 轮询 `cx.background_executor().timer(...)` + `cx.notify()` 读。
  不要借机在回调里 `this.update`——每 token 一次跨线程更新会把 UI 线程打满。
- **流式增量不要写进右栏**：`TextView` 每次 `set_text` 全量重排（P-018），每 token 刷新会卡死
  长文档；本期只做顶栏字数。
- **表格译文不能套引用块**：`> |` 会把表头与分隔行拆成引用文本、整表退化为段落；
  对照模式下原文表 + 空行 + 译文表并排才是两张合法表。
- **段内计数要清零**：段完成（成功 / 失败 / 取消）与 `finish_translation` 都 `store(0)`，
  否则下一段开始前会显示上一段的字数。
- **`start_translation` 现在是 `Option<Vec<String>>`**：`None` 走 `plan().missing`；
  `Some` 直接按 key 过滤 units，失效 key 自然跳过（重试旧失败段时原文可能已改）。
- **重试按钮与进度同位**：`render_translate_group` 里进度先渲染、重试按钮紧随其后；
  只在 `!running && !failures.is_empty()` 出现，避免与停止按钮抢位置。
- **`TextView` 的 `.pb()` 是视口内边距**：不随内容滚动，只缩短滚动视口；要文末留白正合适。
- **底部渐隐要盖在滚动内容上**：外层 `relative` + `absolute bottom 0`，高度 16px。
- **GPUI 渐变背景**：`linear_gradient(180., stop(...))`，颜色用主题 token 才跟随亮 / 暗。
- **顶栏 `WindowControlArea::Drag` 会吃掉子元素点击**：可点元素必须放在 Drag 区之外。
- **GPUI 的 SVG 是单色描画**：带颜色的文件图标必须把颜色放进 `RowIcon.tint`。
- **`gpui_kit::div()` 不是 flex 容器**：要 `v_flex()` / `h_flex()` 才能让 `flex_1` 生效。
- **临时真机探针**：用 `python` 起本地 SSE 服务，`LOOMMD_BASE_URL` / `LOOMMD_API_KEY` /
  `LOOMMD_MODEL` 覆盖配置；截图用 PowerShell `CopyFromScreen`，点击用 `mouse_event`；
  用完删 `tmp/q030-*` 并停掉进程。
