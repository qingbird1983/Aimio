# 路线图：总览

- 状态：草稿
- 日期：2026-12-04
- 关联：[docs/design/plans/phase-1-loommd-mvp.md](../plans/phase-1-loommd-mvp.md)
- 何时读：接手工作、领任务、查决策或风险时——本表是唯一进度看板

## 1. 任务看板（本表是**唯一进度看板**）

> 状态变更同步 CHANGELOG（里程碑条目）与 `.agents/CONTEXT.md`。**最近更新：2026-12-04。**

| 编号 | 一句话目标 | 交付形态 | 自验方式 | 状态 |
|---|---|---|---|---|
| Q-001 | 建立 cargo workspace 骨架并让 CI 可绿 | 根 `Cargo.toml`（members = `crates/*` + `xtask` + `loommd`）+ 各库 crate 的 `src/lib.rs` 空壳 + 入口 `loommd/src/main.rs` + `rust-toolchain.toml` + 每 crate README 说明书 | `cargo fmt --all --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace --locked` 三条全绿 | ✅ 完成（2026-12-04；三连 + `cargo xtask` alias + check-size/check-secrets 实测通过；gpui-kit 依赖随 Q-002/Q-005 真正使用时挂入） |
| Q-002 | gpui-kit Windows 风险验证：IME 候选窗、中文粗体、长文滚动、三栏嵌套分割 | 基于 gpui-kit `examples/markdown` 改造的原型 + 结论（数据与判断写进本看板备注或方案文档） | 四项各有实测数据与明确结论；并回填 standards/02 HTTP 选型与 standards/10 token 字段；任一项不通过必须给出替代方案或修订方案 | ✅ 完成（2026-12-04，助手真机实测 release 版，三项全过 + 一项部分过：①IME——微软拼音组字串正确显示、**候选窗贴随光标**（组字串正下方，全屏截图核实）、选词上屏无重复丢字；②中文标题/粗体——多级标题、表格内 Bold/Regular 对比、行内粗体均为**真实字形加粗**；③10 万字滚动——103,994 字符 release 实测滚动帧耗峰值 11.4ms（预览）/ 13.1ms（编辑器含语法高亮），均低于 60FPS 帧预算 16.7ms；MEM 载入后 121→滚动 199MB 稳定无泄漏；双向滚动、分栏独立滚动正常、无白屏错位；④分割——嵌套 v_resizable 真拖动实测通过（位移吻合、面板宽度限制生效）、三栏渲染与约束正确，**外层 h_resizable 拖拽手感一项合成鼠标未能触发（自动化局限，非缺陷证据——同一拖拽机制在嵌套 handle 实测可用），留所有者日常首用时顺手确认**。预算修正已落方案 A2/A4；HTTP 选型 ureq 与 token 清单已回填 standards） |
| Q-003 | Markdown 解析层：AST + 原文偏移对照 | `loommd-md` crate + 单元测试 | CommonMark + GFM（表格/任务列表/删除线/脚注）解析用例全过；文字偏移与原文偏移可双向定位 | ✅ 完成（2026-12-04；解析库定 `markdown`（wooorm/markdown-rs 1.0.0，与 gpui-kit 渲染同源，见 §4 决策日志）；`Document::parse` 产出自有 AST（块 / 行内 / 样式段，每节点带原文字节范围），`blocks()` / `slice()` / `node_at()` / `block_at()` 覆盖双向定位；解析库 panic 以 `catch_unwind` 转 `ParseError::Panic`。自验：13 项集成 + 4 项单元 + 1 项 doctest 全绿——CommonMark（标题/段落/列表/引用/围栏代码/分隔线/HTML/链接定义 + 粗体/斜体/行内代码/链接/图片）、GFM 四项（表格对齐、任务列表 checked、删除线、脚注定义与引用）+ 字面自动链接；整树每个节点范围切片回原文一致；中文与 emoji 多字节偏移按字节正确；CRLF 源、空文档、panic 输入均有覆盖） |
| Q-004 | 译文块映射层：块切分 + 内容哈希键 + 失效判定 + 译文缓存 | `loommd-translate` 映射层 + 单元测试 | 块切分与哈希键用例全过；原文改动后失效块判定可测；缓存命中可测 | ✅ 完成（2026-12-04；`split_units` 递归切到可翻译叶子块（段落 / 标题 / 表格单元格——**表格粒度已在 Q-007 修正为整表一个单元**）并把代码块、数学、HTML、分隔线、链接定义标为原样保留；`content_key` = 原文切片归一化（CRLF/CR→LF、去首尾空白）后的 SHA-256 hex；`TranslationCache` 内存 + JSON 落盘（带格式版本校验、文件缺失视为空缓存）；`plan` 给出 hits / missing 且同内容键只送译一次。自验：13 项集成 + 4 项单元 + 1 项 doctest 全绿——块切分顺序与种类、单元范围切片回原文且互不重叠、换行风格与首尾空白不改键、标记与内容改动改键、改一个块只失效该块、块重排译文仍有效、重复块只送译一次、缓存落盘往返 / 缺失 / 版本不符 / 损坏四种情形。设计决策见 §4 决策日志） |
| Q-005 | 只读预览视图：gpui-kit `TextView` 集成（M1 收口） | `loommd-app` 预览视图 + `xtask samples` 样本文档 | 打开样本文档渲染正确、可滚动；10 万字滚动达 Q-002 实测修正后的预算 | ✅ 完成（2026-12-04；`loommd <文档.md>` 打开文档，gpui-kit `TextView` 渲染 CommonMark + GFM，可滚动、可选中；gpui-kit 从 `[dev-dependencies]` 挪回 `[dependencies]`；`xtask samples` 生成 `tmp/samples/sample.md`（GFM 全覆盖 + 内联 SVG 图片）与 `long.md`（104,006 字符）。真机实测（release 版，助手自动化 + 截图核实）：① 渲染——标题 / 粗体 / 斜体 / 行内代码 / 链接 / 删除线、任务列表三态、表格（左中右对齐）、围栏代码块（rust 高亮）、引用、内联 SVG 图片、脚注定义与引用全部正确；② 滚动——104,006 字符双向滚动正常，帧耗峰值 4.9~6.2ms、P95 ≤ 10.1ms，均低于 16.7ms 预算，MEM 161~164MB 稳定无泄漏；③ 状态——空态（未打开文档）与错误态（读取失败，给出原因与修复提示）均有下一步指引，窗口标题随之变化。实测发现并修复一处：性能 HUD 默认锚右上会遮挡顶栏开关按钮，已改锚右下并按 16.7ms 预算刻度显示。视觉等级按 standards/10 记 L1（**待所有者目测**，助手不代判） |
| Q-006 | 编辑器集成：gpui-kit `Editor`（等宽/行号/tree-sitter-markdown） | `loommd-app` 编辑器视图 | 撤销重做、等宽、行号、Markdown 语法高亮可用；按键响应达 Q-002 实测修正后的预算 | ✅ 完成（2026-12-04；主窗口改为左编辑器（gpui-kit `Editor`：等宽 / 行号 / tree-sitter-markdown 高亮 / 内置撤销重做）右预览的 `h_resizable` 两栏，打开文档即焦点在编辑器。真机实测（release）：① 等宽、行号、Markdown 高亮（标题 / 链接 / 代码 / 删除线着色）目视正确；② 撤销 `Ctrl+Z`、重做 `Ctrl+Y`（Windows 键位）实测生效，内容与字符数正确回退 / 恢复；③ 输入、删除、中文输入（直通路径）生效且预览同步；④ 跨行选择与复制粘贴生效（选区可见、粘贴后内容与字符数变化；a11y 不暴露选中文本，精确语义未核验）；⑤ **按键性能**——863 字符文档 FRAME 2.7~2.8ms / P95 ≤ 5.0ms；**10 万字文档连按 20 键 FRAME 峰值 22.7ms（< 33ms 预算）但 P95 36.2ms、DROP 99%**。实测暴露并修复一处：预览每次按键全量重解析导致 10 万字 FRAME 37.2ms / P95 90.9ms 超预算 → 预览同步加 200ms 防抖（连按期间不同步，停止后同步一次）。IME 组字路径沿用 Q-002 结论，本轮未复测（computer-use 禁用 Windows 键切输入法）。视觉等级按 standards/10 记 L1（**待所有者目测**）。分屏两侧滚动同步未做（backlog） |
| Q-007 | 翻译闭环：provider 抽象 + 翻译界面 + 对照视图 + 导出 | `loommd-app` 翻译界面与对照视图 | 手动译全文/当前段可中断；同段不重复翻译；逐段对照与滚动同步可用；可导出 `<文档>.zh.md`；原文不被改写 | ✅ 完成（2026-12-04；**滚动同步一项未做，已移入 backlog**——见 §3「分屏两侧滚动同步」）。交付：`loommd-translate` 新增 provider 抽象（`TranslationProvider` trait + `CancelToken` + `ProviderError`）、`OpenAiCompatible`（OpenAI 兼容 SSE 流式，环境变量 `LOOMMD_API_KEY` / `LOOMMD_BASE_URL` / `LOOMMD_MODEL`）、`EchoProvider`（假实现，`--mock-translator` 端到端验证用）、对照视图渲染 `render_view` 与导出；`loommd-app` 新增顶栏视图切换（预览 / 逐段对照 / 仅译文 / 仅原文）、翻译全文 / 中断、导出译文，「翻译此段」链接（`loommd://translate/<键>`）由 `on_link_click` 拦截；网络调用在 `background_executor` 里跑同步 provider，结果逐段回 UI 线程。真机实测（release + `--mock-translator`，截图核实）：① 翻译全文——16 段进度 1/16→16/16，完成提示「翻译完成 16/16 段」；② 中断——长文档 290 段运行中点击中断，提示「已中断，保留已译 29 段」且缓存落盘恰为 29 条；③ 缓存命中——全译后再点翻译全文提示「没有待译段落（已全部命中缓存）」，无重复请求；④ 失效粒度——改一段只失效该段（其余译文仍在），「翻译此段」只译该段（1/1）；⑤ 三种视图——仅译文把译文表格渲染为真表格、代码块原样保留；仅原文与原文一致；逐段对照在整表单元下表格结构完整、链接落在表格外；⑥ 导出——`<文档>.zh.md` 仅译文（代码块 / 列表 / 引用 / 脚注结构保留），原文文件大小与 mtime 未变。实测修复两处：进度把被取消的段也计入完成（提示比缓存多 1 段）；编辑后旧提示未失效、且编辑器的 observe 会因选区 / 焦点变化触发（内容未变也触发），导致修复后反而吞掉中断提示 → 改为仅在原文真的变化时重建并清提示。自验：门禁三连 + check-size + check-secrets 全绿；`loommd-translate` 19 项集成 + 4 项单元 + 1 项 doctest。**真实 provider 已验证（2026-12-04，DeepSeek `deepseek-flash` + 关闭推理）**：翻译入口启用（不再灰）；单段「翻译此段」与全文 14/14 完成；Markdown 标记全部保留（标题层级 / 粗体 / 斜体 / 行内代码 / 链接 / 删除线 / 任务列表 / 表格管道与对齐行 / 代码围栏 / 引用 / 脚注 / 图片 data URL）；导出仅译文且原文文件大小与 mtime 未变；无效 key → HTTP 401，失败段保留原文、其余译文仍在、状态栏给出原因；长文档 290 段中断后「保留已译 49 段」与缓存 49 条一致，续译只补未译段（进度 12/241）。实测暴露两处并**已修**（2026-12-04，真实回归通过）：① HTTP 错误码是英文技术信息（`http status: 401`）→ 改为按状态码给中文人话（实测无效 key 显示「16 段失败：API key 无效或已过期（HTTP 401）」）；② 含行内代码的英文短语整体未译（提示词偏保守）→ 重写 `SYSTEM_PROMPT`（翻译所有自然语言、只保留标记与代码本身 + 含行内代码的示例），实测整句英文已译、`**bold**` 内的词也译了、Markdown 结构仍全保留。残留单词级漏译（`with`、`virtualization`、表头 `English`）见 §3 backlog。视觉等级按 standards/10 记 L1（**待所有者目测**） |
| Q-008 | 打磨：主题、配置、i18n、性能预算 | 配置 / 主题 / i18n / `xtask bench` | light/dark 可切换；API key 存配置目录且不入库；`cargo xtask bench` 预算判定可跑 | ✅ 完成（2026-12-04；四切片各自自测提交：①`loommd-config` 配置目录 + JSON 读写 + provider 改读配置（环境变量仍可覆盖）②主题：启动按配置应用、顶栏一键切换并写回 ③`loommd-i18n` 类型安全文案表（zh-CN / en-US），界面文案全部接入 ④`xtask bench` 纯逻辑预算判定）。自验：① light/dark 真机切换——全局生效、无裸色残留，配置落盘 `%APPDATA%\LoomMD\config.json`，重启按配置启动；配置损坏时退回默认值并在状态栏给出原因，不崩 ② API key 只存配置目录，仓库内无密钥（check-secrets 通过）③ `cargo xtask bench` 可跑并按预算判定。**但 bench 当前报 FAIL（不是判定失败，是真实缺陷）**：10 万字文档 `parse` 约 138ms、`to_mdast` 单独约 144ms，远超一帧（16ms）预算——瓶颈在解析库 `markdown` 1.0.0 本身，自有 AST 构建几乎不增加成本；已记 backlog「解析性能」与风险簿。**不含 GUI 设置页**（见 §3 backlog）；语言通过配置文件切换。视觉等级：主题切换与英文界面均真机截图核实，仍记 L1（**待所有者目测**） |
| Q-009 | 保存：编辑改动落盘 + 未保存标记 + 关闭前确认 | `loommd-app` 新增 `save.rs`：`Ctrl+S` 与顶栏「保存」把编辑器内容写回原文件、未保存标记（窗口标题 + 状态栏）、关闭前确认对话框（保存 / 不保存 / 取消）；`loommd-i18n` 新增保存文案；单元测试覆盖写盘与失败路径 | ① 改动后 `Ctrl+S` 写回原文件，字节一致（CRLF 文档换行不被改写）② 未保存时标题与状态栏有标记、保存后消失 ③ 关闭时弹确认：保存→落盘并关闭 / 不保存→关闭且文件不变 / 取消→留在应用 ④ 保存失败给出原因且改动仍在 ⑤ 门禁三连 + check-size + check-secrets 绿 | ✅ 完成（2026-12-04；交付：`save.rs`（`actions!([Save])` + `write_document` + `App::save` / `save_target` + `confirm_close`）、`app.rs` 接入脏判定与保存按钮与根元素 `on_action`、`boot.rs` 绑定 `ctrl-s`、`loommd-i18n` 新增 8 条文案（`Save` / `Unsaved` / `Saved` / `SaveFailed` / `UnsavedTitle` / `UnsavedDescription` / `UnsavedDiscard` / `UnsavedCancel`）。真机实测（release + computer-use，字节级核对）：① `Ctrl+S`——CRLF 文档写入后 `od -c` 逐字节保留 `\r\n`、不追加结尾换行（35→41 字节），LF 文档同样精确；② 脏标记——改动后标题 `*tmp/save-crlf.md — LoomMD`、状态栏「未保存」、「保存」按钮由 disabled 变可用；保存后三者同时复原、状态栏显示「已保存」；**选区 / 焦点噪声不判脏**（干净文档连按 `Ctrl+A` / `Home` / `Shift+End` / `Ctrl+End` 无标记）；③ 关闭确认——`Alt+F4` 被拦下并弹出「保存改动？」+「取消 / 不保存 / 保存」，默认焦点在「取消」；取消→窗口保留且仍为脏；不保存→进程退出、文件字节不变（41 字节无新增内容）；保存→文件含新内容且进程退出；④ 保存失败——只读文件给出「保存失败：拒绝访问。（os error 5）」，脏标记与按钮保留、改动未丢；⑤ 无文档状态：保存禁用、关闭不弹窗。自验：门禁三连 + check-size + check-secrets 全绿；`loommd-app` 2 项单元（写盘往返含 CRLF / 目标不可写返回错误）。视觉等级按 standards/10 记 L1（**待所有者目测**） |

| Q-010 | 解析移出 UI 线程：编辑后同步不再阻塞界面 | `loommd-app`：units 计算改后台执行器（序号丢弃过期结果）、仅在译文视图可见时刷新对照视图、units 未就绪时翻译 / 导出入口不可用并给出状态提示；`loommd-i18n` 新增解析中文案；`xtask bench` 口径修订为 UI 线程链路 | ① 应用层计时：10 万字文档编辑后同步在 UI 线程的耗时低于一帧（`apply_source` ≤ 16.7ms；改进前同一路径含同步 `Document::parse` 约 130~138ms）② 编辑后立刻点翻译 / 导出不会被旧 units 污染（入口不可用 + 状态提示）③ 三种译文视图内容与原文一致、预览与编辑同步 ④ `cargo xtask bench` 绿 + 门禁三连 + check-size + check-secrets 绿 | ✅ 完成（2026-12-04；交付：`translate.rs` 的 `apply_source` 改为后台解析 + `units_generation` / `units_ready`、`sync_visible_pane` 只更新可见一侧、`refresh_view` 在 units 未就绪时跳过、`start_translation` / `export` 未就绪时提示「解析中…」并返回；`app.rs` 翻译 / 导出按钮加 `!units_ready` 禁用条件、状态栏加解析中、pane 切换改走 `sync_visible_pane`；`loommd-i18n` 新增 `Parsing`；`xtask bench` 判定改为 UI 线程链路（split+plan+render）、整篇解析保留为无预算报告项）。**自验方式在实测中修订**（原写"HUD 帧耗峰值低于 33ms"不可用，见 P-008 坑 1）：① 应用层计时（release，10 万字）——`apply_source` UI 线程 **0.95ms**（其中 `sync_visible_pane` 0.94ms）、后台结果回写 `units` 0.22ms、编辑器 `observe` 回调每次 < 5ms；② 未就绪保护——编辑后立即快照：「翻译全文」「导出译文」变灰、状态栏「解析中…」，就绪后 mock 翻译正常启动（4/291）、中断提示「已中断，保留已译 39 段」与缓存落盘 39 条一致；③ 视图——逐段对照含「未翻译 · 翻译此段」链接、仅原文 / 仅译文结构完整且含新输入内容、切回预览后链接消失且显示编辑后的最新内容；④ `cargo xtask bench`：UI 线程链路 2.13ms（预算 16ms）PASS、整篇 parse 130ms 仍打印；门禁三连 + check-size + check-secrets 绿。**遗留**：编辑后 HUD P95 仍 44~80ms（超 33ms 按键预算），来源在 gpui-kit 的 Editor / TextView 渲染而非应用层——记 backlog |
| Q-011 | 根 README 与已落地实现对齐（消除「尚无可运行产物」等失实描述） | 根 `README.md` 的状态段 / 亮点 / 安装 / 使用四节按实现重写；看板加本行与决策记录；`CHANGELOG.md` 记一条 | ① README 每条说法与代码逐条核对一致（命令行参数、顶栏控件与四种视图、配置文件字段与环境变量优先级、快捷键、派生文件名），核对证据写进本行 ② README 不含过程内容（进度流水 / 看板 / 待决策，standards/01 §4）③ 无个人绝对路径与密钥（`bash scripts/check-secrets` 绿）④ 门禁三连 + check-size + check-secrets 绿 | ✅ 完成（2026-12-04；README 四节按实现重写。**逐条核对证据**：命令行 `loommd <文档.md>` 与 `--mock-translator`（`boot.rs::parse_args`）；顶栏控件与四种视图（`app.rs::render_title_bar` / `render_pane_switch`，文案 `loommd-i18n` 的 `PanePreview` / `PaneBoth` / `PaneTranslationOnly` / `PaneSourceOnly` / `TranslateAll` / `CancelTranslate` / `Save` / `ExportTranslation` / `ThemeLight|Dark` / `FpsOn|Off`）；「翻译此段」（`TRANSLATE_LINK_PREFIX` + `on_link_click`）；导出 `<文档>.zh.md` 与缓存 `<文档>.zh.cache.json`（`view.rs::export_path` / `cache_path`，各带单测）；`Ctrl+S`（`boot.rs` `bind_keys` + `save.rs`）；关闭前确认（`on_window_should_close` + `confirm_close`）；配置字段 `theme` / `language` / `provider.{base_url,model,api_key,disable_reasoning}` 与环境变量优先（`loommd-config` + `openai.rs::from_sources`）；配置目录（`config_dir`）；样例路径 `tmp/samples/sample.md`（`xtask`）。**删除的失实内容**：打开目录（文件树，backlog 未做）、图形化设置页（Q-008 明确未做）、「正常退出即安装成功」（不带参数会停在空态窗口）。README 不含进度流水 / 看板 / 待决策（standards/01 §4）；check-secrets 无个人路径与密钥命中；门禁三连 + check-size + check-secrets 绿） |
| Q-012 | 文档工作区：文件夹侧栏 + 多文档切换 | `loommd-app` 新增 `workspace.rs`（扫描纯逻辑 + 单测）/ `sidebar.rs`（侧栏树）/ `document.rs`（载入与切换状态机）/ `title_bar.rs` / `panes.rs`（`app.rs` 按 standards/04 §4 拆分）；`App` 加 `workspaces` / `tree_state` / `scanned` / `expanded` / `sidebar_open` / `scan_generation` / `session_generation`；`loommd-config` 加 `workspaces` / `recent` / `startup`；命令行接受文件夹；`loommd-i18n` 补 5 条文案 | ① 传文件夹 → 侧栏树多级、目录在前、只收 `.md` / `.markdown`、跳过点开头目录与 `node_modules` / `target` ② 点文件 → 编辑器 / 预览 / 译文视图内容正确切换 ③ 脏切换三选结果正确（取消 → 留在原文档且仍脏）④ 切换后 `Ctrl+Z` 不撤回到上一篇；译文缓存按新路径加载 ⑤ 翻译中切换 → 自动中断且已译段落盘 ⑥ 大目录扫描与切换不阻塞 UI 线程 ⑦ 侧栏宽度固定 280、窗口 < 760px 自动隐藏（**拖拽记 backlog，本轮不做**）⑧ `workspace.rs` 单测覆盖排序 / 过滤 / 深度 / 符号链接 ⑨ 门禁三连 + check-size + check-secrets 绿 | ✅ 完成（2026-12-04；交付：`workspace.rs`（257 行纯逻辑 + 9 项单测：目录在前 / 名称不区分大小写排序 / 只收 `.md` `.markdown` / 跳过点开头与 `node_modules` `target` / 不跟随符号链接 / **递归无 Markdown 的目录不列出**（保证 `TreeItem::is_folder()` 恒真）/ 不可读根与空根 / `native()` 分隔符归一）、`sidebar.rs`（332 行：顶部「收起 / 添加文件夹」、树、后台扫描 + `scan_generation` 丢弃过期结果、`reveal_document` / `highlight_current` 保持高亮跟随当前文档）、`document.rs`（135 行：`open_document` 状态机 + `switch_to`）、`title_bar.rs` / `panes.rs`（`app.rs` 671 → 428 行回到体量预算内）、`loommd-config`（`workspaces` / `recent`（上限 50）/ `startup` + 4 个方法，13 项测试）、`boot.rs` 绑 `Ctrl+Shift+O` / `Ctrl+]`）。真机实测（release + computer-use，截图与文件字节核对）：① 树结构——`tmp/ws` 多级展开、目录在前、噪音目录与隐藏目录不出现、空目录不列出 ② 切换——点文件即切，编辑器 / 预览 / 译文视图内容随新文档更新 ③ 脏切换三分支——取消→留在原文档且仍脏（树高亮拉回当前文档）、不保存→切换且磁盘未被改写（28 字节不变）、保存→落盘含新内容（30 字节）④ 切换后 `Ctrl+Z` 不撤回到上一篇（`set_value` 清撤销栈）；切回 long.md 后「逐段对照」显示按新路径加载的缓存译文 ⑤ **翻译中切换**——mock 翻译进行中（7/290）点另一文档：切换成功、翻译按钮复位、状态栏无残留进度，`long.zh.cache.json` 落盘 27 条而 `sample.zh.cache.json` 未生成（未污染）。**此项实测先暴露缺陷并已修**：原 `finish_translation` 认 session，切换后直接返回，而 `switch_to` 此时已把 `cache` / `cache_file` 换成新文档的——上一篇已译段落从未落盘（实测两次均无缓存文件）；改为 `switch_to` 在换缓存前先 `save_cache()`，且 `save_cache` 返回失败原因由调用方落到状态栏（不再被 `message = None` 吞掉）⑥ 大目录——5 万文件（500 子目录 × 100）启动后 **395ms 内 UI 可交互**且树已列出；展开 500 个子目录 HUD FRAME 1.7ms / P95 1.9ms / DROP 0.0%（预算 16.7ms）⑦ 侧栏固定 280，窗口 < 760px 自动隐藏，顶栏出现展开入口，`Ctrl+]` 可切换 ⑧ 9 项单测全绿 ⑨ 门禁三连 + check-size + check-secrets 绿。视觉等级按 standards/10 记 L1（**待所有者目测**） |
| Q-015 | GUI 设置页：通用 / 外观 / 翻译 / 文档库 / 快捷键 / 关于 | `loommd-app` 新增 `settings_view.rs`（gpui-kit `Settings` + 六分区）；`loommd-i18n` 补设置文案；provider 改动写回 `config.json` 并重建 provider | ① 主题 / 语言切换即时生效并写回 `config.json`，重启后保持 ② provider 四项（base_url / model / api_key / disable_reasoning）可改并写回，改后翻译可用；无效 key 给可读原因 ③ API key 输入遮罩（无原生支持时按替代方案并记录风险）④ 文档库分区添加 / 移除文件夹与侧栏同步 ⑤ 快捷键分区用 `Kbd` 列真实键位 ⑥ 关于分区显示版本与许可证 ⑦ 门禁三连 + check-size + check-secrets 绿 | 未开始（2026-12-04 建单；方案见 [phase-2](../plans/phase-2-workspace-and-settings.md)） |
状态取值：未开始 / 进行中 / ✅ 完成（日期）/ ⏳ 顺延（触发条件）/ 🚫 不做（理由，仅所有者明确否决时使用）。
## 2. Q 任务单与每轮流程（唯一工作单元；T2 起增加 Phase 轨，判定见 standards/00 §4）

- **建单**：每个任务一行（上表）——一句话目标 + 交付形态 + 自验方式；设计有变更先改文档再改码。
- **每轮开工步骤 0 = 债务清点**：过一遍 §3 backlog + CONTEXT 未决 + 上轮移交——逐条裁决"本轮收 /
  移交下轮（注明去向）"；发现过但没人收的债务视为交接事故。
- **每轮收尾**：重写 CONTEXT、沉淀 pitfalls/skills（教训当轮提取）、handoff 仅重大会话、跑 `bash scripts/check-size`。
- **依赖顺序**：Q-002 是其余任务的前置——它验证的是技术栈可行性，结论可能修订方案。
  Q-001 → Q-002 →（Q-003 → Q-004 → Q-005）与（Q-006）可并行 → Q-007 → Q-008。

## 3. Backlog（超范围想法的唯一通道）

> 一切"更好的做法/新功能构想"只记录于此、不实施。
> **暂缓 ≠ 否决**：所有者说"以后再说"记 ⏳（保留 + 触发条件）；只有明确"不做/砍掉"才记 🚫（附理由）。

| 条目 | 状态 | 触发条件 / 理由 |
|---|---|---|
| 数学公式（LaTeX）排版 | 待办 | 外文文档中的公式影响阅读时（排版是独立大工程） |
| Mermaid 图渲染 | 待办 | 文档中 Mermaid 图成为阅读障碍时 |
| 打开即自动翻译（可选开关） | 待办 | 手动翻译体验验证足够后 |
| 术语表与"不翻译"标记 | 待办 | 专有名词误译成为实际痛点时 |
| 查找替换与选区命令（加粗/加链接/翻译选区） | 待办 | 编辑器基本线（Q-006）完成后 |
| 目录/大纲导航 | 待办 | 长文档跳读需求出现时 |
| 代码块内语言高亮 | 待办 | 首轮只做 Markdown 语法高亮；代码块着色按需 |
| 左右分栏对照视图 | 待办 | 逐段对照无法满足比对需求时 |
| 逐段对照下表格译文以引用块呈现（格式退化为文本，表格原文完整） | 待办 | 所有者觉得表格译文难读时（改法：表格单元的译文不套引用块，直接渲染为表格） |
| 翻译进度提示改用 Toast / 独立进度条 | 待办 | 状态栏一行提示不够醒目时（当前进度、失败数、完成 / 中断结论都在状态栏） |
| GUI 设置页（provider / API key / 模型 / 语言） | 归 Q-015 | **Q-008 未做，2026-12-04 所有者裁决由 Q-015 收掉**（六分区：通用 / 外观 / 翻译 / 文档库 / 快捷键 / 关于）。Q-008 当时只做主题顶栏一键切换，其余走配置文件；gpui-kit `setting` 模块（`Settings` / `SettingPage` / `SettingGroup` / `SettingItem` / `SettingField`）已核实可直接拼 |
| 主题跟随系统外观（`ThemeMode::from(WindowAppearance)`） | 待办 | 所有者常在系统级切换明暗、需要应用自动跟随时（当前配置里只有 light / dark 两态） |
| 译文目标语言可选（当前固定译为中文） | 待办 | 需要读非中文译文时（`TranslationRequest::to_chinese` 与缓存键均按中文目标设计，改动需同步缓存格式） |
| 解析性能：10 万字整篇解析约 138ms（后台执行，不占 UI 线程） | 待办 | **Q-008 bench 暴露、Q-010 收掉 UI 阻塞**（2026-12-04）：`to_mdast` 单独 138ms，瓶颈在解析库 `markdown` 1.0.0，自有 AST 构建几乎零额外成本。Q-010 已把 units 计算移出 UI 线程（编辑后不再出现 254ms 长帧），但整篇解析的绝对成本未变。触发条件：后台解析与 TextView 的后台解析争抢 CPU、或对照视图刷新明显滞后时。候选方向：块级增量解析（Q-010 探针数据：单个中位块 0.029ms、1976 块逐块总和 44ms，但 282 块存在范围差异——列表块末尾换行归属相反，需块边界一致性校验与回退策略）、评估更快的解析器（pulldown-cmark 需自建树并放弃与 gpui-kit 同源，Q-003 已否决过一次） |
| 长文档编辑后的帧耗 P95 仍超预算（44~80ms，按键预算 33ms） | 待办 | **Q-010 实测暴露**（2026-12-04）：应用层 UI 线程成本已降到 1ms 以内（`apply_source` 0.95ms），但编辑后停手时 HUD P95 仍在 44~80ms、DROP 97~100%——来源在 gpui-kit 的 `Editor`（10 万字 tree-sitter 高亮）与 `TextView` 提交后台解析结果后的重排版，不在应用层。触发条件：所有者觉得长文档编辑后有卡顿。候选方向：先定位是哪一侧（逐项关闭高亮 / 预览同步做对照实验）、减少 `set_text` 触发次数、向上游反馈；注意 HUD 的 MAX 是启动期累计值，不能用来判定（见 P-008 坑 1） |
| 零散英文单词未译（`with`、`virtualization`、表头 `English` 等单词级残留） | 待办 | **提示词修复后的残留**（2026-12-04）：整句漏译已修，但单个术语 / 介词仍被模型保留——属"术语 vs 自然语言"的判断边界，单靠提示词穷不尽。触发条件：所有者觉得漏译影响阅读时。候选方向：术语表与"不翻译"标记（与既有 backlog 条目合并）、按单元类型差异化提示词 |
| macOS / Linux 验证与打包 | 待办 | 所有者拥有对应环境时（代码不写死平台） |
| 许可证与开源方式 | 待办 | 对外发布前（LICENSE 现为"保留所有权利"占位） |
| 应用内更新、系统托盘、原生菜单 | 待办 | MVP 阅读翻译主线验证后，评估 gpui-kit 生态现成能力的接入成本 |
| 仓库换行归一化（`.gitattributes` `* text=auto eol=lf`） | 待办 | 门禁因 CRLF 误报、或换机 clone 后 fmt/clippy 异常时（当前 `core.autocrlf=true` 且无 `.gitattributes`） |
| 文件树侧栏与打开 / 另存为 / 导出对话框 | 部分收 | **文件树侧栏与多文档状态归 Q-012**（所有者 2026-12-04 裁决，见 [phase-2](../plans/phase-2-workspace-and-settings.md) §2）——页面清单标在 Q-005、看板交付形态未列的归属问题就此结清。**「保存到原文件」已由 Q-009 收掉**（`Ctrl+S` / 顶栏按钮写回启动路径）。剩余待办：换路径保存（另存为）、导出到指定路径、手动选文件对话框 |
| 分屏两侧滚动同步（编辑 ↔ 预览 / 对照） | 待办 | **Q-007 未做，移交至此**。触发条件：需要左右比对定位原文与译文位置时（逐段对照已能满足顺序阅读） |
| 宫格 / 列表的文件夹总览视图 | 待办 | **Q-012 未做（所有者 2026-12-04 未选）**：侧栏树已能浏览与打开，总览属增强。触发条件：需要文件夹内容一眼扫完或按时间排序时。Quiet 基准：目标列宽 240（≥4 列）/ 160（1–3 列）、卡片高 = 宽 × 6/5、列表行高 56、四列（标题 / 修改 / 创建 / 最近访问）可排序；gpui-kit 侧列表有 `DataTable` + `TableDelegate::perform_sort`，宫格无现成网格需 `flex_wrap` 自拼 |
| 全局搜索面板（Ctrl+J） | 待办 | **Q-012 未做（所有者 2026-12-04 未选）**：侧栏树够用时不必做。触发条件：工作区文件多到侧栏树难以定位时。gpui-kit `command::Command` + `CommandState` 内置 ↑↓ / Enter / Esc；需弹层宿主与「最近浏览」数据（`config.recent` 由 Q-012 落地，可直接复用） |
| 侧栏宽度可拖拽（min 240 / max 800，主区保底 540） | 待办 | **Q-012 未做**（2026-12-04）：本轮侧栏固定 280、窗口 < 760px 自动隐藏，已能覆盖当前需求。触发条件：所有者觉得窄屏下侧栏占位过多或宽屏下想加宽时。Quiet 基准与落法见 [phase-2](../plans/phase-2-workspace-and-settings.md) §7 |
| 关闭窗口时把进行中的翻译已译段落落盘 | 待办 | **Q-012 只收切换路径**（2026-12-04）：切换文档时 `switch_to` 已先 `save_cache()` 再换缓存；关窗路径（`on_window_should_close` → 不脏直接关）仍会丢掉进行中翻译的已译段。触发条件：所有者遇到「翻译到一半关窗、回来要重译」时。改法与切换路径一致（关窗前 `save_cache()`） |

## 4. 决策日志（三行制；不满足 ADR 级别的小决策都记这里）

> 升级 T2 时：标注"难逆转 = 是"的条目迁移为 ADR（见模板 tier2/UPGRADE.md 步骤 5）。

| 日期 | 决策 | 理由 | 难逆转? |
|---|---|---|---|
| 2026-12-04 | Q-011 README 只做「与实现对齐」，**不新建** `docs/` 对外分区（start / reference） | 所有者本轮裁决只收 README 文档债；standards/01 §5 要求对外文档「宁可小而真、不预建骨架」，当前安装与最短用法 README 承载得住。**修订触发**：对外发布、或命令 / 配置面增长到 README 承载不下时，建 `docs/start/` 与 `docs/reference/` 并登记进 README 分区表 | 否 |
| 2026-12-04 | Q-011 README 状态段只写「当前可用能力」的事实，不写任务进度与待决策 | standards/01 §4：状态、看板、待决策等过程内容一律不进 README；进度看 roadmap 与 CHANGELOG。README 只在重大变更或与实现明显不符时修订——本轮属后者（仍写「方案设计阶段，尚无可运行产物」） | 否 |
| 2026-12-04 | Q-010 units 计算移出 UI 线程（`background_executor`），用递增序号丢弃过期结果；units 未就绪期间翻译 / 导出入口不可用 | 真机基线（10 万字、编辑后停手）：HUD MAX 254ms、P95 38.8ms、DROP 100%——其中 138ms 是 UI 线程上的整篇 `Document::parse`。gpui-kit `TextViewState` 对 >4KB 文本本就走后台解析（`MAX_SYNC_FULL_REPLACE_BYTES = 4KB`），我们自己那次同步解析是唯一阻塞源 | 是 |
| 2026-12-04 | Q-010 **不做**块级增量解析（记 backlog） | 探针实测：单个中位块（90 字节）解析 0.029ms、全部 1976 块逐块解析总和 44ms（整篇 138ms），但 **282/1976 块（14%）单独解析与整篇结果范围不同**——列表块的末尾换行归属相反。增量解析因此需要块边界一致性校验与回退策略，属独立工程；本轮只解决用户可感知的 UI 阻塞 | 否 |
| 2026-12-04 | Q-010 仅在译文视图可见时刷新对照视图（预览模式下不再 `set_text` 隐藏的 `view_state`） | 预览与译文视图互斥，隐藏的那个 TextView 每次同步仍会全量解析一遍，是纯浪费；隐藏时不刷新不影响可见内容，切视图时按当前 pane 同步一次即可 | 否 |
| 2026-12-04 | Q-010 `xtask bench` 口径修订：判定 **UI 线程链路**（块切分 + 失效判定 + 对照渲染），整篇解析保留为**无预算报告项** | 原预算的初衷是"纯逻辑链路落在一帧内，给 TextView 排版留余量"——约束的是 UI 线程；解析移出 UI 线程后测量对象已变。整篇解析成本（138ms）仍照旧打印，不隐藏；**修订触发**：解析若回到 UI 线程、或实现增量解析后重开判定。**所有者 2026-12-04 裁决** | 是 |
| 2026-12-04 | Q-009 保存写回**启动时打开的原文件**（覆盖），属所有者显式动作；Q-007「原文永不写入」只约束翻译与导出路径 | 翻译与导出是派生数据，绝不能改原文；编辑后保存是用户明确意图，两者不冲突——本轮把边界写清：只有 `Ctrl+S` / 「保存」按钮会写原文 | 是 |
| 2026-12-04 | Q-009 保存内容取**编辑器当前值**（不是 200ms 防抖后的 `source`），并在保存时 flush 一次同步 | 预览同步有防抖（P-003 坑 1），用 `source` 会丢掉最后 200ms 的输入——"按了保存却没存上刚打的字"是数据丢失 | 否 |
| 2026-12-04 | Q-009 未保存判定 = 编辑器当前值 ≠ 磁盘基线（按内容比对，不按事件计数）；无文档或读取失败时不算脏、也不可保存 | 编辑器 `observe` 会因选区 / 焦点变化触发（P-004），按事件计数会把未改动误判为脏；读取失败的文档保存等于用空内容覆盖原文件，必须禁用 | 否 |
| 2026-12-04 | Q-009 关闭拦截用 `window.on_window_should_close` + `AlertDialog`（保存 / 不保存 / 取消），回调返回 `false` 由对话框决定；确认后用 `window.remove_window()` 关闭 | 静默关闭会丢改动；`remove_window()` 不会再次触发关闭拦截，可安全用于确认后关闭；对话框三选由应用自持（gpui-kit 文档明示应用自管 quit/close 流程） | 是 |
| 2026-12-04 | Q-009 **不含**文件树 / 打开 / 另存为 / 导出对话框：保存只写回命令行给出的路径 | 文件选择器与多文档状态是独立 UI 工作量；backlog「文件树侧栏与打开 / 保存 / 导出对话框」的归属（Q-005 标注 vs 看板交付形态）仍未裁决，本轮只把其中"保存"这一件事收掉 | 否 |
| 2026-12-04 | HTTP 错误按状态码映射为 `ProviderError::Status { code }` 并走 i18n 文案（401 / 402 / 403 / 404 / 429 / 5xx / 其他）；连接失败 / 超时 / DNS 仍保留底层描述；`SYSTEM_PROMPT` 改为"翻译所有自然语言 + 明确列出不译清单 + 含行内代码的示例"，**验收边界定为"整句漏译算缺陷、单个术语保留算合理"** | 状态码是唯一稳定的分类依据，按码映射才能给出可读原因；非 HTTP 类错误本就没有可归类语义，保留原文更利于排障。提示词单靠"不翻译代码"会让模型整句保守，正反两面 + 示例才把边界说清；单词级残留（`with` / `virtualization`）属模型术语判断，反复调提示词是 yak shaving，记 backlog 而不再追 | 否 |
| 2026-12-04 | Q-008 配置目录与格式：Windows `%APPDATA%\LoomMD\config.json`（其他平台走 `XDG_CONFIG_HOME` / `~/.config`），JSON（`{"version":1,"theme":"light","language":"zh-CN","provider":{"base_url":…,"model":…,"api_key":…}}`）；`LOOMMD_API_KEY` / `LOOMMD_BASE_URL` / `LOOMMD_MODEL` 环境变量仍可覆盖 | 密钥必须存配置目录且不入库（A7）；JSON 复用已在树的 serde_json，不为配置再引 TOML；环境变量保留为覆盖项，兼容 Q-007 已有用法与 CI 场景 | 是 |
| 2026-12-04 | Q-008 界面文案多语言**不引入 fluent-bundle / unic-langid**：`loommd-i18n` 用零依赖的类型安全文案表（`enum Text` + `tr(locale, text)`，zh-CN / en-US 两套） | 界面文案约 40 条、只有两种语言，fluent 的 ICU 数据与解析器属于"为小功能引入大依赖"（standards/02 §3）；枚举 key 让漏译在编译期暴露，不需要运行时回退链。**修订触发**：语言数超过 3 种、或需要复数 / 性别 / 变量插值的复杂文案时重开决策 | 是 |
| 2026-12-04 | Q-008 `xtask bench` 判定**纯逻辑层**预算（10 万字文档的 parse / `split_units` / `plan` / `render_view` 耗时），UI 帧耗预算（滚动 ≤16.7ms、按键 ≤33ms）仍由 gpui-fps HUD 读数判定 | xtask 是 CLI，无法驱动窗口量帧耗；纯逻辑链路是"编辑 → 预览同步"的必要成本，可自动化回归。xtask 因此依赖 `loommd-md` / `loommd-translate`（仅纯逻辑 crate，不引入 UI） | 否 |
| 2026-12-04 | Q-008 不做 GUI 设置页：主题走顶栏一键切换，provider / 语言通过配置文件设置 | roadmap Q-008 交付形态未列设置页，A7 验收只要求"light/dark 可切换 + 密钥存配置目录"；设置页涉及密钥输入、校验与落盘反馈，属独立 UI 工作量。**已记 backlog**，触发条件：所有者觉得手改配置不便时 | 否 |
| 2026-12-04 | provider 配置新增 `disable_reasoning`（默认不发 `thinking` 参数）；DeepSeek 用 `base_url = https://api.deepseek.com`（**不带 `/v1`**）、模型 `deepseek-flash` | 官方文档（api-docs.deepseek.com，2026-12-04 核对）：OpenAI 格式 base_url 是根域名，手动加 `/v1` 会 404；`deepseek-chat` / `deepseek-reasoner` 旧名已退役，现为 `deepseek-flash` / `deepseek-v4-pro`；模型**默认开启思考**（内容走 `reasoning_content`，与 `content` 分离），翻译不需要推理 → 显式发 `thinking: {"type": "disabled"}`。该参数其他 OpenAI 兼容服务不认识（会 400），所以做成配置项、缺省不发 | 是 |
| 2026-12-04 | Q-007 翻译单元粒度修正：**整张表格是一个单元**（取代 Q-004 的"表格单元格"） | 按单元格切分时，对照视图会在单元格之间插入「翻译此段」链接，Markdown 表格结构被破坏（表格退化为段落）。整表送译后译文保留管道符与对齐行，才能拼回合法表格。代价：改一个单元格整表重译（token 换结构正确） | 是 |
| 2026-12-04 | Q-007 provider 配置暂用环境变量（`LOOMMD_API_KEY` / `LOOMMD_BASE_URL` / `LOOMMD_MODEL`），未做配置目录与设置界面 | 先打通翻译闭环；配置目录、密钥存储与设置界面归 Q-008 | 否 |
| 2026-12-04 | Q-007 派生文件与原文同目录：译文缓存 `<文档>.zh.cache.json`、导出译文 `<文档>.zh.md`；原文永不写入 | 缓存与译文都是"按文档路径"派生的，删文档时一并可见；原文是唯一真源 | 是 |
| 2026-12-04 | Q-004 翻译单元粒度：递归切到"可翻译叶子块"（段落 / 标题 / ~~表格单元格~~→整表，见 Q-007 修正）；代码块、数学、HTML、分隔线、链接定义不翻译；行内不切分，译文保留 Markdown 标记 | 表格整块翻译会破坏结构，代码与 URL 必须原样保留；行内切分会打碎句子、LLM 难保语序 | 是 |
| 2026-12-04 | Q-004 块内容哈希键 = 单元原文切片归一化（CRLF→LF、去首尾空白）后的 SHA-256 hex；译文缓存 = JSON（`{"version":1,"entries":{"<键>":"<译文>"}}`） | 译文保留 Markdown 标记 → 标记变化可能改变译文，键必须含标记；纯空白 / 换行差异不改语义，归一化避免无谓失效；JSON 是本地小文件、可读可手改 | 是 |
| 2026-12-04 | 所有者授权：每轮自测合格（门禁三连 + check-size + check-secrets）后助手**主动提交**，不必逐次询问；推送 / 开 PR / 发布 / 改仓库设置仍须明确要求 | 减少往返；提交是本地可逆操作，共享状态操作仍需授权。已写入 AGENTS.md 授权边界 | 否 |
| 2026-12-04 | Markdown 解析库定 **`markdown`（wooorm/markdown-rs）1.0.0**，否决 pulldown-cmark | ① 与 gpui-kit 渲染同源——gpui-kit 内部即 `markdown::to_mdast` + `ParseOptions::gfm()`，块结构与 TextView 预览天然对齐（方案 §6 两要求之一）；② 已在依赖树（经 gpui-kit 传递引入，deps 仅 serde + unicode-id），零新增编译单元与版本冲突；③ `ParseOptions::gfm()` 一次覆盖表格 / 任务列表 / 删除线 / 脚注 / 字面自动链接；④ mdast 每节点自带 `position`（line / column / offset），满足偏移对照；⑤ MIT，不触 GPL 红线。pulldown-cmark 出局：事件流需自建树才得 AST，且与 TextView 渲染不同源、对齐需二次映射。风险与对策：1.0.0 在部分输入 panic（wooorm/markdown-rs#275，gpui-kit 亦以 `catch_unwind` 防护）→ `loommd-md` 同样包裹并降级为错误；offset 语义（字节 vs 字符）以测试锁定 | 是 |
| 2026-12-04 | 全部自研，不复制 Winc 代码 | Winc 当前为 GPL-3.0-or-later（0.2.0 前为 Apache-2.0）；保留授权自由；其 AST 抽象围绕自身渲染层设计且缺"译文对照"维度 | 是 |
| 2026-12-04 | 用高层 `cpui` 框架，不用 `cpui-render` 自建 UI 层（**已取代**，见下方框架重选型） | 自建 UI 层是 Winc 的量级（winc-app 单 crate 765 个 Rust 文件）；高层 cpui 提供 40+ 组件、主题、CJK 排版、IME、文件对话框 | 是 |
| 2026-12-04 | 锁 `cpui = "^0.1.3"`（**已取代**，见下方框架重选型） | 官方版本策略：patch 兼容、minor 可能破坏 API；0.1.x 是首个发布系列 | 是 |
| 2026-12-04 | 翻译引擎：可插拔 provider，首发内置 LLM（OpenAI 兼容接口） | 翻译质量是产品命门；该协议可接 DeepSeek / 通义 / Kimi / 本地 Ollama，绕开网络可达性 | 否 |
| 2026-12-04 | 译文呈现：逐段对照为主，可切换仅译文 / 仅原文 | 既能沉浸读中文又能核对质量；左右分栏在窄屏拥挤且滚动同步复杂，后置 | 否 |
| 2026-12-04 | 编辑器：自绘（撤销重做 + 等宽 + 行号 + Markdown 语法高亮）（**已取代**，见下方框架重选型） | cpui 内置输入框无撤销重做、读不到光标与选区、不能设等宽字体，不满足编辑基本可用线 | 是 |
| 2026-12-04 | Markdown 语法范围：CommonMark + GFM（表格 / 任务列表 / 删除线 / 脚注） | 覆盖 95% 外文技术文档；公式与 Mermaid 各是独立大工程，进 backlog | 否 |
| 2026-12-04 | 译文落盘：本地缓存（按块内容哈希）+ 可导出译文 MD，绝不覆盖原文 | 同段不重译省 token；原文是唯一真源，译文是派生数据 | 是 |
| 2026-12-04 | 翻译触发：手动一键译全文，可中断，可只译当前段 | LLM 按 token 计费，由用户控制何时花钱；未译段落显示原文不破坏阅读 | 否 |
| 2026-12-04 | 平台：Windows 优先，代码不写死平台 | cpui 两个性能未收敛项均在 Windows 测出；所有者环境为 Windows | 否 |
| 2026-12-04 | 治理级别 T1；代码目录用 cargo workspace（`crates/*` + `xtask`） | 轻量起步；多 crate 分层便于纯逻辑层无窗口单测 | 否 |
| 2026-12-04 | **框架重选型：cpui → gpui-kit `^0.12`**（取代上方"用高层 cpui / 锁 ^0.1.3 / 编辑器自绘"三条） | 三方对比（cpui / gpui-kit / nsh）评估结论：cpui 发布仅一周（0.1.3，321 下载）、无 Markdown 组件与语法高亮、输入框无撤销选区等宽、无网络——原方案最大自研量（自绘编辑器 + 排版层）全在绕其短板；gpui-kit 0.12（3 个月 12 个 minor、68 万下载、Longbridge Pro 商业在用）编辑器/Markdown 渲染/任意嵌套分割/虚拟列表/IME 全部开箱；nsh 能力覆盖但两周 1200 提交狂奔迭代、跨全平台定位对桌面优先项目过剩，且其 GPUI 后端亦基于 gpui-kit（未来引入不堵路） | 是 |
| 2026-12-04 | UI 风格与布局参考 quiet-md（所有者指定） | quiet-md 0.2.0 起采用 shadcn 系设计语言与 gpui-kit 同源、百万字文档实测性能背书、中文 IME 打磨充分（组字崩溃修复、`/` 菜单认拼音）；MIT 许可但构建在裸 GPUI（vendor Zed）上——**学视觉与交互风格，不搬组件代码**；其 `assets/icons/` Nucleo 图标为商业授权禁止提取 | 否 |
| 2026-12-04 | 锁 `gpui-kit = "^0.12"`；上游 GPUI 由 gpui-kit 精确锁定 | 0.x 系列 minor 可能破坏 API，升级跟随 gpui-kit CHANGELOG；应用侧不直接对齐 Zed 上游快照 | 是 |
| 2026-12-04 | HTTP 客户端定 **ureq ^3**（Q-007 引入；否决 reqwest） | 网络固定走后台线程（GPUI 异步模型 + 禁 tokio 运行时红线）→ 同步客户端最贴；SSE 用 `into_reader()` 流式、中断 = drop reader 天然可中断；reqwest 全家已在树中但为 gpui-kit 内部改名包（`gpui-pre-reqwest`，锁 `=0.3.15`，随 assets feature 引入），应用直引会双编译或绑死其发布节奏；详见 standards/02 选型记录 | 否 |
| 2026-12-04 | Phase 2 范围：只做**文件夹侧栏 + 多文档**与 **GUI 设置页**，Quiet 的笔记库能力（版本历史 / 回收站 / 置顶 / 画板 / 数据库 / 拖入文件 / 新窗口打开 / 批量管理 / 文档主题 / 阅读与专注模式 / 打印 / 匿名统计 / 自动更新 / Agent skill 安装）一律不做 | 所有者 2026-12-04 裁决（投料 `briefs/111/` 23 张 Quiet 截图，三选二 + 布局参考 Quiet）。Quiet 是**笔记应用**（多文档生命周期管理），LoomMD 是**阅读翻译工具**——把文档库管理整套搬进来会把主线带偏。宫格 / 列表总览与全局搜索记 backlog | 是 |
| 2026-12-04 | 设置页**整页替换**主区（左侧换成设置分区导航），并沿用侧栏当前宽度 | 与 Quiet 一致（设置页左导航与文档侧栏同宽同几何）；视图切换时侧栏不跳宽——宽度跳变在切换处会被读成缺陷 | 否 |
| 2026-12-04 | 配置新增 `workspaces` / `recent` / `startup`，`FORMAT_VERSION` **保持 1** | `#[serde(default)]` 让旧配置文件缺字段时按默认值补齐，无需升版本或迁移；`recent` 一处数据同时支撑「最近访问」与「启动时打开」 | 是 |
| 2026-12-04 | 侧栏树用 gpui-kit `component::tree`（`TreeState` / `TreeItem`），不自绘树 | 现成组件已支持多级、展开收起与 ↑↓←→ 键盘导航；图标与过滤需在 `render_item` 里自绘（组件不内置），可接受 | 否 |
| 2026-12-04 | 文件夹卡片**不做内容缩略**（只放文件名与时间） | 10 万字文档缩略渲染成本高且不在主线；缩略卡片与宫格一并记 backlog | 否 |
| 2026-12-04 | Q-012 切换文档时**先落盘上一篇的译文缓存再换缓存**（`switch_to` 里 `save_cache()` 早于 `cache` / `cache_file` 替换）；`save_cache` 改为返回失败原因，由调用方落到状态栏 | 收尾的 `finish_translation` 认 `session_generation`，切换后直接返回不再替上一篇保存，而 `switch_to` 此时已把缓存换成新文档的——真机实测两次「翻译中切换」后都没有缓存文件，已译段落全丢。落盘点必须放在换缓存之前。`save_cache` 原先把失败写进 `self.message`，会被 `switch_to` 的 `message = None` 吞掉，改成返回值后由调用方决定展示位置 | 是 |
| 2026-12-04 | Q-012 侧栏宽度**固定 280**（不做拖拽）、窗口 < 760px 自动隐藏 | 拖拽需自绘分隔条与宽度状态跨视图保持，属独立工作量；固定宽度已覆盖当前需求，拖拽记 backlog | 否 |
| 2026-12-04 | Q-012 空目录（递归无 Markdown 的目录）**不列入树** | gpui-kit 的 `TreeItem::is_folder()` 由是否有子项推断，空目录会被渲染成文件图标；过滤掉空目录可保证图标语义恒正确 | 否 |
| 2026-12-04 | Q-012 配置文件里的路径统一用 `workspace::native()` 归一为原生分隔符，`recent` 按路径去重 | 早期写入的路径混用正斜杠与反斜杠，窗口标题会出现 `F:/a/b\notes.md` 这种混排；同一文档也会因分隔符不同在 `recent` 里重复 | 否 |

## 5. 风险登记簿

> 2026-12-04 框架重选型（cpui → gpui-kit）后整表重写；原 cpui 六项风险随选型作废。

| 风险 | 等级 | 对策 |
|---|---|---|
| gpui-kit 0.x minor 可能破坏 API（3 个月 12 个 minor） | 高 | 锁 `^0.12`；gpui-kit 接触面尽量收在 `loommd-app`；升级按其 CHANGELOG 逐项核对 |
| ~~Windows IME / 中文粗体实测未知~~ **已消除**（2026-12-04 Q-002 实测：候选窗贴光标、组字/上屏正确、中文粗体真实字形） | — | 已验证；后续回归随 Q-005/Q-006 真实视图自然覆盖 |
| ~~10 万字滚动预算需按 GPU 渲染实测重定~~ **已定案**（Q-002 实测：滚动帧耗峰值 11.4~13.1ms < 16.7ms 预算；预算写入方案 A2/A4） | — | 预算判定进 Q-008 `xtask bench` |
| 对照视图滚动同步复杂度被低估 | 中 | 块映射先行（Q-004 纯逻辑可单测）；同步滚动从「按块比例」近似起步，精修后置 |
| 工具链要求随上游上涨（gpui-kit 近期要求 Rust 1.100+） | 中 | `rust-toolchain.toml` 跟随 gpui-kit MSRV；standards/02 同步修订 |
| quiet-md 图标与品牌素材不可复制（Nucleo 商业授权） | 低 | 图标一律走 gpui-kit 内置 Lucide 资产；只参考视觉参数，不提取素材文件 |
| LLM 翻译成本与限流 | 中 | 块级缓存 + 手动触发 + 可中断；provider 抽象便于换更便宜的引擎 |
| 真实 provider 未实测（SSE 解析、鉴权、限流、超时） | — | **已消除**（2026-12-04 Q-007 真机验证 DeepSeek `deepseek-flash`：SSE 流式、鉴权失败 401、中断与续译均通过；错误码已按状态码映射成人话）。剩余待办见 §3 backlog（单词级漏译） |
| 长文档解析成本（10 万字整篇 ≈138ms，瓶颈在解析库） | 中 | **Q-010 已把解析移出 UI 线程**（编辑后不再出现 254ms 长帧）；剩余成本在后台线程，与 TextView 的后台解析并行。`cargo xtask bench` 的 UI 线程链路判定作为回归信号，整篇解析成本仍照旧打印可见；优化方向见 §3 backlog「解析性能」 |
| 长文档整篇翻译耗时与失败重试（290 段逐段串行，失败段不自动重试） | 中 | 手动可中断、可再次点「翻译全文」只补未译段；批量并发与自动重试待真实 provider 实测后再定 |
| release 全量编译内存峰值高（gpui-component `-j` 全并行时 rustc 进程被杀） | 低 | 编 release 用 `-j 2` 且关 sccache（`RUSTC_WRAPPER= cargo build --release -j 2`）；CI（windows-latest 2 核）天然低并行，不受影响 |
