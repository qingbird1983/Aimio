# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-009 保存功能**；看板 Q-001 ~ Q-009 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-008 ✅**（详见 roadmap 看板各行）。
- **Q-009 ✅ 保存**：`loommd-app` 新增 `save.rs`（`actions!([Save])`、`write_document`、`App::save` /
  `save_target`、`confirm_close`）；`app.rs` 接入脏判定（按内容比对）、顶栏「保存」按钮、根元素
  `on_action`、标题 `*` 前缀与状态栏「未保存」；`boot.rs` 绑定 `ctrl-s`；`loommd-i18n` 新增 8 条文案。
  真机实测（release，字节级核对）：① `Ctrl+S` 写回原文件，CRLF 逐字节保留、不追加结尾换行；
  ② 脏标记随改动出现、保存后消失，选区 / 焦点噪声不判脏；③ 关闭确认三选——取消→留在应用且仍脏、
  不保存→进程退出且文件字节不变、保存→落盘并退出，默认焦点在「取消」；④ 只读文件保存失败给出
  「拒绝访问。（os error 5）」且改动仍在；⑤ 无文档状态保存禁用、关闭不弹窗。
  自验：门禁三连 + check-size + check-secrets 绿；`loommd-app` 2 项单元（写盘往返含 CRLF / 目标不可写报错）。
- 遗留债务（本轮裁决）：**文件树 / 打开 / 另存为 / 导出对话框**仍留 backlog（"保存到原文件"已收）；
  **解析性能**（bench 仍 FAIL）未开工；**单词级漏译**未动。
- git：main，无远端；本轮 1 次提交。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（3~5 条）

- 所有者裁决下一轮方向后，先在看板建 Q-009 行与 5 条决策记录，再写码（设计先落文档）。
- 保存闭环落地：写回原文件、未保存标记、关闭前确认三选；保存是唯一写原文的路径
  （Q-007「原文永不写入」只约束翻译与导出）。
- 真机逐项验证（含失败路径与噪声场景），字节级核对 CRLF / LF。
- 沉淀 P-007（防抖与保存取值、脏判定按内容、gpui 关闭拦截与 `remove_window`、AlertDialog 自定义
  footer、快捷键三段式、CRLF 不归一化、computer-use 的点击副作用与 element_index 漂移）。

## 下一步（按优先级，注明阻塞项）

1. **所有者目测**（非阻塞）：本轮 UI 仍按 standards/10 记 L1——请对「保存」按钮、未保存标记与关闭确认
   对话框做一次目测；顺带确认 Q-002 遗留的外层三栏分割线手感。
2. **解析性能**（bench 持续 FAIL，需所有者定开工）：候选方向见 backlog——`parse_units` 移后台线程、
   块级增量解析、评估更快解析器。当前靠 200ms 预览防抖兜底。
3. **译文质量**（无阻塞）：单词级漏译（`with` / `virtualization` / 表头 `English`）已记 backlog，
   触发条件是所有者觉得影响阅读。
4. **文档债**（无阻塞）：根 `README.md` 仍写"方案设计阶段，尚无可运行产物"，与 Q-001~Q-009 已落地明显不符；
   修订属规范级动作（standards/01 §4），待所有者决定是否本轮做。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- 文件树侧栏与打开 / 另存为 / 导出对话框的归属：页面清单标 Q-005、看板未列——backlog，待确认。
- 根 README 状态段与实现不符（见"下一步 4"）。
- 译文回填策略：译文保留 Markdown 标记，LLM 输出若丢标记需在 provider 层加固——真实验证时确认。
- 逐段对照下表格译文套引用前缀后格式退化（可读，原文表格完整）——backlog。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）；远端未建（push 需另行授权）。
- `markdown` 1.0.0 的 panic 缺陷无修复版——以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-007（本轮新增）**：落盘取**编辑器当前值**（防抖会让 `source` 落后 200ms）；脏判定按内容比对；
  `window.on_window_should_close` 返回 `false` 拦关闭，确认后用 `window.remove_window()`（不会再次触发拦截）；
  `AlertDialog` 自定义 `footer` 后默认按钮与 `on_ok` 都不生效，按钮要自己 `window.close_dialog(cx)`；
  快捷键三段式 `actions!` → `cx.bind_keys` → 根元素 `.on_action(cx.listener(...))`；
  多行 Editor 不归一化 CRLF；computer-use 的 `activate_window` 可能带出点击（本轮误触发一次真实翻译）、
  a11y `element_index` 每次快照都变、点击关闭后要等 ~1s 再 `list_windows()`。
- **P-006**：DeepSeek `base_url` 用 `https://api.deepseek.com`（**不加 `/v1`**）；模型名 `deepseek-flash` /
  `deepseek-v4-pro`；思考模式默认开启，翻译发 `thinking: {"type": "disabled"}`（配置项 `disable_reasoning`）；
  ureq 3.5 的 `Error::StatusCode(u16)` 只在 4xx/5xx 出现；提示词验收边界：整句漏译算缺陷、单词保留算合理。
- **P-005**：主题用 `Theme::change(mode, None, cx)`；界面读 token 不写死色值；`Language` 命名冲突用别名；
  单文件接近 600 行就拆；**bench 报 FAIL 是真实信号，不要改预算让它变绿**。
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
