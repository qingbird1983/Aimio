# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-011 README 与实现对齐**；看板 Q-001 ~ Q-011 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-010 ✅**（详见 roadmap 看板各行）。
- **Q-011 ✅ 根 README 与实现对齐**：根 `README.md` 的状态段 / 亮点 / 安装 / 使用四节按实现重写——
  状态改为「可运行的 MVP（Windows 优先）」；安装三步换成真能跑通的路径（`cargo xtask samples` →
  `cargo run --release -- tmp/samples/sample.md`）并注明内存吃紧时 `RUSTC_WRAPPER= cargo build --release -j 2`；
  使用节按实际界面重写（右栏四种视图、「翻译全文」/「中断翻译」/「翻译此段」、导出 `<文档>.zh.md` 与缓存
  `<文档>.zh.cache.json`、`Ctrl+S` 保存与关闭前确认、主题与性能 HUD 开关、配置文件示例 + 环境变量优先 +
  DeepSeek 注意事项与 `disable_reasoning`）。**删除失实内容**：打开目录（文件树，backlog 未做）、
  图形化设置页（Q-008 明确未做）、「正常退出即安装成功」（不带参数会停在空态窗口）。
  逐条核对证据写在看板 Q-011 行状态列；决策日志加两条（不新建 `docs/` 对外分区、状态段只写可用能力）。
  本轮**无代码改动**；门禁三连 + check-size + check-secrets 绿（fmt / clippy exit 0 / test exit 0，
  17 个 test result 全 ok）。
- git：main，无远端；本轮 1 次提交。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么（3~5 条）

- 开工先做债务清点（backlog + CONTEXT 未决 + 上轮移交），把三个可选方向交所有者裁决；
  所有者选「收 README 文档债」——另两项 backlog（编辑后长帧定位、解析性能）未启动。
- **先核实实现再改文档**：逐个读 `boot.rs`（CLI 参数与 `ctrl-s`）、`app.rs`（顶栏控件与四种视图）、
  `loommd-i18n`（全部界面文案）、`loommd-config`（字段与配置目录）、`openai.rs::from_sources`
  （环境变量优先）、`view.rs`（导出 / 缓存文件名）、`xtask`（样例路径）——README 每条说法都有代码落点。
- 按流程先在看板建 Q-011 行与两条决策记录（设计先落文档），再改 README，最后记 CHANGELOG。
- 沉淀 P-009（README 失实的三类来源、README 内容边界、安装验证不能写"正常退出"、Edit 长行 0 匹配）。

## 下一步（按优先级，注明阻塞项）

1. **所有者目测**（非阻塞）：本轮是纯文档改动；顺带确认 Q-002 遗留的外层三栏分割线手感、
   Q-005 / Q-006 / Q-007 / Q-009 的视觉与交互（均记 L1 待目测）。
2. **编辑后长帧**（backlog，无阻塞）：P95 44~80ms 超 33ms 预算，来源在 gpui-kit 的 Editor / TextView 渲染。
   下一步先做对照实验定位是哪一侧（逐项关闭 Editor 高亮 / 预览同步），再决定减少触发还是向上游反馈。
3. **解析性能**（backlog）：整篇解析绝对成本仍是 138ms（后台执行，不占 UI 线程预算）；
   候选方向见 backlog「解析性能」与 P-008 坑 5 的探针数据。
4. **对外文档分区**（无阻塞）：`docs/` 仍只有 `design/`，README 承载安装与最短用法；
   触发条件见 Q-011 决策日志（对外发布，或命令 / 配置面增长到 README 承载不下时建 start/ + reference/）。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- 编辑后长帧归属（Editor 高亮 vs TextView 重排版）未定位——backlog。
- 文件树侧栏与打开 / 另存为 / 导出对话框的归属：页面清单标 Q-005、看板未列——backlog，待确认。
- 译文回填策略：译文保留 Markdown 标记，LLM 输出若丢标记需在 provider 层加固——真实验证时确认。
- 逐段对照下表格译文套引用前缀后格式退化（可读，原文表格完整）——backlog。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）；远端未建（push 需另行授权）。
- `markdown` 1.0.0 的 panic 缺陷无修复版——以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-009（本轮新增）**：① 改 README 前先按代码核实每条说法（CLI 参数 / 顶栏控件 / 文案 / 配置字段 /
  派生文件名）；README 的失实多是"立项时的目标用法被当成已实现"——本轮删掉的目录文件树与图形化设置页
  都来自早期方案描述。② README 只住访客内容：状态段写"当前可用能力"，进度 / 看板 / 待决策不进
  （standards/01 §4）；README 只在重大变更或与实现明显不符时修订。③ 不带参数启动会停在空态窗口，
  不能当"正常退出即安装成功"的验证。④ Edit 匹配含 `④` / 全角标点的长表格行偶发 0 匹配：换更短唯一锚点
  （如只取 `| 进行中 |`）即可，别改用 sed 硬改。
- **P-008**：① gpui-fps HUD 的 **MAX 是启动期累计值**（10 万字启动后未编辑即 258.8ms），不能当编辑帧耗判定——
  先测空载基线；证明成本用应用层 `Instant` 计时。② gpui-kit `TextViewState::set_text` 对 **>4KB 文本走后台解析**
  （`MAX_SYNC_FULL_REPLACE_BYTES = 4KB`），预览侧不阻塞 UI 线程。③ 后台结果必须带序号（`units_generation`），
  否则会覆盖更新的原文；`units_ready` 为假时不渲染对照视图、翻译 / 导出入口禁用。④ 隐藏的 TextView 不刷新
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
  单文件接近 600 行就拆；**bench 报 FAIL 是真实信号，不要改预算让它变绿**（Q-010 的口径修订是"测量对象
  随解析移出 UI 线程而变"，整篇解析成本仍照旧打印）。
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
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code——
  要退出码就用 `${PIPESTATUS[0]}` 或别接管道。
