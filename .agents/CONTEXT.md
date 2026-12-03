# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-007 翻译闭环完成**；Q-003~Q-006 此前已完成并提交）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-006 ✅**（详见 roadmap 看板各行；要点：解析层 `markdown` 1.0.0 + 双向偏移；映射与缓存；
  预览 GFM 全覆盖 + 10 万字滚动 4.9~6.2ms；编辑器 + 200ms 预览防抖）。
- **Q-007 ✅（滚动同步未做，已移 backlog）**：
  - `loommd-translate` 新增 provider 抽象（`TranslationProvider` / `CancelToken` / `ProviderError`）、
    `OpenAiCompatible`（SSE 流式，环境变量 `LOOMMD_API_KEY` / `LOOMMD_BASE_URL` / `LOOMMD_MODEL`）、
    `EchoProvider`（假实现）、对照视图 `render_view`、导出 `export_translation` / `export_path` / `cache_path`。
  - `loommd-app` 新增 `src/translate.rs`（单元重建、视图刷新、后台翻译任务、导出）与顶栏翻译界面；
    「翻译此段」链接 `loommd://translate/<键>` 由 `TextView::on_link_click` 拦截。
  - 翻译单元粒度修正：**整张表格是一个单元**（按单元格切分会破坏表格结构，见 P-004 坑 3）。
  - 真机实测（release + `--mock-translator`，截图核实）：全文翻译 16/16 完成；长文档 290 段中断后
    提示「已中断，保留已译 29 段」且缓存恰 29 条；全译后再点提示「没有待译段落（已全部命中缓存）」；
    改一段只失效该段、「翻译此段」只译 1/1；三种视图正确（仅译文下译文表格渲染为真表格）；
    导出 `<文档>.zh.md` 仅译文、结构保留、原文文件大小与 mtime 未变。
  - 实测修复两处：被取消的段被计入进度（提示比缓存多 1 段）；编辑后旧提示未失效，且编辑器 observe
    会因选区 / 焦点变化触发（内容未变也触发）→ `apply_source` 先比较内容再重建。
  - **真实 provider 网络调用未验证（not run：需要 API key / 端点）**。
- 看板：Q-001 ~ Q-007 ✅；**Q-008 未开始**。视觉等级：编辑器 / 预览 / 分屏 / 译文对照 / 翻译进度均记 L1
  （**待所有者目测**，助手不代判"视觉完成"）。
- git：main，无远端；本轮 Q-007 按授权主动提交。**提交无需再问**；
  推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。
- 门禁本轮实跑：fmt / clippy(`-D warnings`) / `test --workspace --locked` 三连绿；
  `check-size`、`check-secrets` 通过。

## 本轮完成了什么（3~5 条）

- Q-007 翻译闭环落地并真机验证（详见上），含中断、缓存命中、失效粒度、三种视图、导出五项行为。
- 修正翻译单元粒度（整表一个单元），并补齐 `tests/mapping.rs` 与新增 `tests/view.rs`（19 项集成全绿）。
- 沉淀 P-004（observe 噪声、进度口径、表格切分、中断测试要用长文档、表格译文退化）。
- roadmap：Q-007 行、决策日志三条（表格粒度 / 环境变量配置 / 派生文件路径）、backlog 三条、风险两条。

## 下一步（按优先级，注明阻塞项）

1. **真实 provider 验证**（阻塞：需要所有者提供 API key / 端点）：配 `LOOMMD_API_KEY` / `LOOMMD_BASE_URL` /
   `LOOMMD_MODEL` 跑一次真机翻译，核对 SSE 解析、鉴权失败与限流的错误提示、译文是否保留 Markdown 标记。
2. **Q-008（打磨）**：主题切换、配置目录（API key 不入库）、i18n、`xtask bench` 预算判定
   （滚动 16.7ms / 按键 33ms）。provider 配置从环境变量迁到配置目录也在这一轮。
3. 所有者顺手项（非阻塞）：对编辑器 / 预览 / 分屏 / 译文对照做一次目测（standards/10 §5）；
   日常首用时拖一下外层三栏分割线确认手感。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- **文件树侧栏与打开 / 保存 / 导出对话框的归属**：页面清单标 Q-005，看板未列——已记 backlog，待所有者确认。
- **保存功能**：方案 §2 范围内但 Q-005 ~ Q-007 交付形态均未列，编辑器改动目前不落盘——待所有者确认归哪一轮。
- 译文回填策略：译文保留 Markdown 标记（哈希键按此定），LLM 输出若丢标记需在 provider 层加固——
  真实 provider 验证时确认。
- 逐段对照下表格译文套引用前缀后格式退化（可读，原文表格完整）——backlog。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）；远端未建（push 需另行授权）。
- `markdown` 1.0.0 的 panic 缺陷无修复版——以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-004（Q-007 新增）**：`cx.observe(&editor_state, …)` 会因选区 / 焦点变化触发，内容没变也触发——
  回调里的副作用先确认触发条件成立；进度与落盘条数要能对账；测中断用长文档；表格必须整块翻译。
- **P-003**：编辑 → 全量重建派生视图必须防抖；Windows 重做是 `Ctrl+Y`；a11y 不暴露编辑器选中文本；
  性能结论必须写"文档规模 + 峰值/P95/DROP"。
- **P-002**：解析入口必须走 `Document::parse` 的 `catch_unwind`；`offset` 是**字节偏移**；
  TableCell 范围含前导管道、行末单元格还含尾管道；Code 的 `value` 无尾换行。
- **P-001**：release 全量编译用 `RUSTC_WRAPPER= cargo build --release -j 2`；gpui-kit 的 trait 需显式引入
  （`AppContext` / `InteractiveElement` / `Focusable` / `ActiveTheme` / `Disableable`）；ResizablePanel 禁用
  `.overflow_hidden()`；computer-use 手法见坑 5。
- 旧实例占用 `target/release/loommd.exe` 会让 release 链接失败——重编前先关掉运行中的 loommd 进程。
- gpui-fps 的 HUD 默认锚右上（遮挡顶栏右侧控件）——本项目锚右下并设 `frame_budget`（16.7ms）。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖（standards/01 §2）。
- 不引入 tokio；网络选 ureq；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code。
