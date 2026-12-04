# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-010 解析性能**；看板 Q-001 ~ Q-010 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-009 ✅**（详见 roadmap 看板各行）。
- **Q-010 ✅ 解析移出 UI 线程**：`translate.rs` 的 `apply_source` 改为后台解析 + `units_generation`
  序号丢弃过期结果 + `units_ready` 门控；`sync_visible_pane` 只更新当前可见一侧（预览 / 译文视图互斥，
  隐藏的 TextView 不再重复解析）；`refresh_view` 在 units 未就绪时跳过渲染；`start_translation` /
  `export` 未就绪时提示「解析中…」并返回；`app.rs` 翻译 / 导出按钮加 `!units_ready` 禁用、状态栏加
  「解析中…」、pane 切换改走 `sync_visible_pane`；`loommd-i18n` 新增 `Parsing`；`xtask bench` 判定改为
  **UI 线程链路**（split+plan+render，预算 16ms），整篇解析保留为无预算报告项。
  实测（release，10 万字）：`apply_source` UI 线程 **0.95ms**（改进前同一路径含同步 `Document::parse`
  约 130~138ms）；后台回写 `units` 0.22ms；`observe` 回调 < 5ms。功能验证：编辑后立即快照可见
  「翻译全文」「导出译文」变灰 + 状态栏「解析中…」；就绪后 mock 翻译 4/291 正常、中断「保留已译 39 段」
  与缓存 39 条一致；逐段对照 / 仅原文 / 仅译文 / 预览四种视图内容正确且含新输入内容。
  `cargo xtask bench` 绿（UI 线程链路 2.13ms）；门禁三连 + check-size + check-secrets 绿。
- **本轮遗留**：编辑后停手时 HUD P95 仍 44~80ms（按键预算 33ms），来源在 gpui-kit 的 Editor /
  TextView 渲染而非应用层 → 已记 backlog。
- git：main，无远端；本轮 1 次提交。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（3~5 条）

- 所有者裁决方向与两个取舍（只做后台化、不做块级增量；bench 口径修订为 UI 线程链路）后，
  先在看板建 Q-010 行与 4 条决策记录，再写码（设计先落文档）。
- 用临时探针量化增量解析可行性（单块 0.029ms、1976 块逐块总和 44ms vs 整篇 138ms、
  **282/1976 块存在范围差异**——列表块末尾换行归属相反），据此把增量解析留 backlog。
- 定位真机长帧来源：gpui-kit `TextViewState` 对 >4KB 文本**早已走后台解析**，
  我们自己那次同步 `Document::parse` 是唯一 UI 线程阻塞源；`apply_source` 从 ~130ms 降到 0.95ms。
- **发现 HUD MAX 不可用作编辑帧耗判定**（启动后未编辑 MAX 即 258.8ms，是启动期累计值）——
  Q-010 的自验方式据此在看板里修订，并沉淀为 P-008 坑 1。
- 沉淀 P-008（后台化与序号门控、隐藏 TextView 不刷新、HUD MAX 陷阱、增量解析探针数据）。

## 下一步（按优先级，注明阻塞项）

1. **所有者目测**（非阻塞）：本轮 UI 改动只有「解析中…」状态与两个按钮的短暂置灰；
   顺带确认 Q-002 遗留的外层三栏分割线手感与 Q-009 的保存相关 UI。
2. **编辑后长帧**（backlog，无阻塞）：P95 44~80ms 超 33ms 预算，来源在 gpui-kit 渲染。
   下一步先做对照实验定位是哪一侧（逐项关闭 Editor 高亮 / 预览同步），再决定是减少触发还是向上游反馈。
3. **解析性能**（backlog）：整篇解析绝对成本仍是 138ms（后台执行，不占 UI 线程预算）；
   候选方向见 backlog「解析性能」与 P-008 坑 5 的探针数据。
4. **文档债**（无阻塞）：根 `README.md` 仍写"方案设计阶段，尚无可运行产物"，与 Q-001~Q-010 已落地明显不符；
   修订属规范级动作（standards/01 §4），待所有者决定是否本轮做。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- 编辑后长帧归属（Editor 高亮 vs TextView 重排版）未定位——backlog。
- 文件树侧栏与打开 / 另存为 / 导出对话框的归属：页面清单标 Q-005、看板未列——backlog，待确认。
- 根 README 状态段与实现不符（见"下一步 4"）。
- 译文回填策略：译文保留 Markdown 标记，LLM 输出若丢标记需在 provider 层加固——真实验证时确认。
- 逐段对照下表格译文套引用前缀后格式退化（可读，原文表格完整）——backlog。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）；远端未建（push 需另行授权）。
- `markdown` 1.0.0 的 panic 缺陷无修复版——以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-008（本轮新增）**：① gpui-fps HUD 的 **MAX 是启动期累计值**（10 万字启动后未编辑即 258.8ms），
  不能当编辑帧耗判定——先测空载基线，再看编辑是否让它增长；证明成本用应用层 `Instant` 计时。
  ② gpui-kit `TextViewState::set_text` 对 **>4KB 文本走后台解析**（`MAX_SYNC_FULL_REPLACE_BYTES = 4KB`），
  预览侧不阻塞 UI 线程。③ 后台结果必须带序号（`units_generation`），否则会覆盖更新的原文；
  `units_ready` 为假时不渲染对照视图、翻译 / 导出入口禁用。④ 隐藏的 TextView 不刷新
  （`set_text` 对相同文本会早退，切换 pane 时同步一次即可）。⑤ 增量解析探针数据见 P-008 坑 5。
- **P-007**：落盘取**编辑器当前值**（防抖会让 `source` 落后 200ms）；脏判定按内容比对；
  `window.on_window_should_close` 返回 `false` 拦关闭，确认后用 `window.remove_window()`；
  `AlertDialog` 自定义 `footer` 后默认按钮与 `on_ok` 都不生效，按钮要自己 `window.close_dialog(cx)`；
  快捷键三段式 `actions!` → `cx.bind_keys` → 根元素 `.on_action(cx.listener(...))`；
  多行 Editor 不归一化 CRLF；computer-use 的 `activate_window` 可能带出点击、
  a11y `element_index` 每次快照都变、点击关闭后要等 ~1s 再 `list_windows()`。
- **P-006**：DeepSeek `base_url` 用 `https://api.deepseek.com`（**不加 `/v1`**）；模型名 `deepseek-flash` /
  `deepseek-v4-pro`；思考模式默认开启，翻译发 `thinking: {"type": "disabled"}`（配置项 `disable_reasoning`）；
  ureq 3.5 的 `Error::StatusCode(u16)` 只在 4xx/5xx 出现；提示词验收边界：整句漏译算缺陷、单词保留算合理。
- **P-005**：主题用 `Theme::change(mode, None, cx)`；界面读 token 不写死色值；`Language` 命名冲突用别名；
  单文件接近 600 行就拆；**bench 报 FAIL 是真实信号，不要改预算让它变绿**（本轮口径修订是"测量对象
  随解析移出 UI 线程而变"，整篇解析成本仍照旧打印，已记决策日志与修订触发条件）。
- **P-004**：`cx.observe(&editor_state, …)` 会因选区 / 焦点变化触发，内容没变也触发——回调里的副作用先确认
  触发条件成立；进度与落盘条数要能对账；测中断用长文档；表格必须整块翻译。
- **P-003**：编辑 → 全量重建派生视图必须防抖；Windows 重做是 `Ctrl+Y`；性能结论必须写"文档规模 + 峰值/P95/DROP"。
- **P-002**：解析入口走 `Document::parse` 的 `catch_unwind`；`offset` 是**字节偏移**；TableCell 范围含前导管道、
  行末单元格还含尾管道；Code 的 `value` 无尾换行。
- **P-001**：release 全量编译用 `RUSTC_WRAPPER= cargo build --release -j 2`；gpui-kit 的 trait 需显式引入；
  ResizablePanel 禁用 `.overflow_hidden()`。
- 旧实例占用 `target/release/loommd.exe` 会让 release 链接失败——重编前先关掉运行中的 loommd 进程。
- `cargo xtask` alias 固定 release（bench 预算按 release 设定）。
- gpui-fps 的 HUD 默认锚右上（遮挡顶栏右侧控件）——本项目锚右下并设 `frame_budget`（16.7ms）。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖（standards/01 §2）。
- 不引入 tokio；网络选 ureq；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code。
