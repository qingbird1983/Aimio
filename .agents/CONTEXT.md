# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-007 翻译闭环 + Q-008 打磨完成，并修完真实 provider 实测暴露的两项**；
  看板 Q-001 ~ Q-008 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-006 ✅**（详见 roadmap 看板各行）。
- **Q-007 ✅**：provider 抽象 + `OpenAiCompatible`（SSE）+ `EchoProvider` + 对照视图 + 导出；
  mock 真机实测全部通过；**真实 provider 已验证（DeepSeek `deepseek-flash` + 关闭推理）**：
  单段与全文完成、Markdown 标记全部保留（导出文件逐项核对）、无效 key → 401 且失败段保留原文、
  长文档中断「保留已译 49 段」= 缓存 49 条、续译只补未译段。
  实测暴露的两项**已修并真机回归通过**：① HTTP 错误码按状态码给中文人话
  （实测「16 段失败：API key 无效或已过期（HTTP 401）」）；② `SYSTEM_PROMPT` 重写后整句英文已译、
  结构仍全保留。残留单词级漏译已记 backlog。滚动同步未做（backlog）。
- **Q-008 ✅**（四切片各自提交）：
  - `loommd-config`：配置目录（Windows `%APPDATA%\LoomMD\config.json`）+ JSON 读写 + 版本校验 +
    缺字段补默认；provider 改读配置，环境变量仍优先。
  - 主题：启动按配置应用、顶栏一键切换并写回；实测明暗全局生效、无裸色残留、重启保持、
    配置损坏时退回默认并提示。
  - `loommd-i18n`：零依赖类型安全文案表（`Text` 枚举 + 每语言一个穷尽 `match`），zh-CN / en-US；
    界面文案全部接入；测试覆盖"占位符跨语言一致"。实测英文界面全链路正常。
  - `xtask bench`：纯逻辑预算判定（parse / split / plan / render / 整条链路），5 轮取中位数与峰值。
  - **bench 当前报 FAIL（真实缺陷，不是判定 bug）**：10 万字 `parse` 约 138ms、`to_mdast` 单独约
    144ms——瓶颈在解析库 `markdown` 1.0.0。已记 backlog「解析性能」+ 风险簿（高）。
  - 不含 GUI 设置页（backlog）；语言通过配置文件切换。
- git：main，无远端；本轮 5 次提交（Q-007 + Q-008 四切片 + 错误码与提示词修复）。**提交无需再问**；
  推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。
- 门禁实跑：fmt / clippy(`-D warnings`) / `test --workspace --locked` 三连绿；
  `check-size`、`check-secrets` 通过。

## 本轮完成了什么（3~5 条）

- Q-007 翻译闭环落地并真机验证；修正翻译单元粒度（整表一个单元）；修两处状态准确性问题。
- Q-008 四切片：配置目录与主题、类型安全 i18n、xtask bench；顺带把 `app.rs` 拆出 `boot.rs`
  （单文件 600 行上限）。
- 修完真实 provider 实测暴露的两项：HTTP 错误码人话化（`ProviderError::Status { code }` + i18n）、
  提示词重写（翻译所有自然语言 + 不译清单 + 示例）；均做真实回归（整篇 16/16、无效 key 401）。
- 沉淀 P-004（observe 噪声 / 进度口径 / 表格切分 / 中断测试用长文档）、P-005（主题 API /
  命名冲突 / check-size 预判 / bench 必须 release 且 FAIL 是真实信号）、
  P-006（DeepSeek 接口事实 / ureq 错误类型 / 提示词验收边界）。
- roadmap：Q-007 / Q-008 行、决策日志、backlog、风险簿同步；CHANGELOG 三条。

## 下一步（按优先级，注明阻塞项）

1. **解析性能**（bench 持续 FAIL）：候选方向见 backlog——`parse_units` 移后台线程、块级增量解析、
   评估更快解析器。是否开工由所有者定（当前 200ms 防抖已把成本收在"停止输入后的一次"）。
2. **译文质量**（无阻塞）：单词级漏译（`with` / `virtualization` / 表头 `English`）已记 backlog，
   触发条件是所有者觉得影响阅读；候选方向是术语表与"不翻译"标记。
3. 所有者顺手项（非阻塞）：对编辑器 / 预览 / 分屏 / 译文对照 / 主题切换做一次目测（standards/10 §5）；
   日常首用时拖一下外层三栏分割线确认手感。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- **文件树侧栏与打开 / 保存 / 导出对话框的归属**：页面清单标 Q-005，看板未列——backlog，待确认。
- **保存功能**：方案 §2 范围内但各轮交付形态均未列，编辑器改动目前不落盘——待确认归哪一轮。
- 译文回填策略：译文保留 Markdown 标记，LLM 输出若丢标记需在 provider 层加固——真实验证时确认。
- 逐段对照下表格译文套引用前缀后格式退化（可读，原文表格完整）——backlog。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）；远端未建（push 需另行授权）。
- `markdown` 1.0.0 的 panic 缺陷无修复版——以 `catch_unwind` 兜底，升级时复核该 issue。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **P-006（真实 provider 轮新增）**：DeepSeek `base_url` 用 `https://api.deepseek.com`（**不加 `/v1`**，会 404）；
  模型名 `deepseek-flash` / `deepseek-v4-pro`（`deepseek-chat` 已退役）；思考模式**默认开启**、
  内容走 `reasoning_content`，翻译要发 `thinking: {"type": "disabled"}`——但该参数其他服务不认，
  所以是配置项 `disable_reasoning`（缺省不发）；真实网络每段 0.2~0.5 秒，测中断必须用长文档；
  ureq 3.5 的 `Error::StatusCode(u16)` 只在 4xx/5xx 出现，其余是 `Io`/`Timeout` 等变体——按码映射
  错误文案时不要一律 `to_string()`；提示词修复的验收边界：整句漏译算缺陷、单个术语保留算合理。
- **P-005（Q-008 新增）**：主题用 `Theme::change(mode, None, cx)`（全局、第二个参数被忽略）；
  不要 `Theme::global_mut`；界面一律读 token 不写死色值；`Language` 命名冲突用别名；
  单文件接近 600 行就拆；**bench 报 FAIL 是真实信号，不要改预算让它变绿**。
- **P-004**：`cx.observe(&editor_state, …)` 会因选区 / 焦点变化触发，内容没变也触发——回调里的
  副作用先确认触发条件成立；进度与落盘条数要能对账；测中断用长文档；表格必须整块翻译。
- **P-003**：编辑 → 全量重建派生视图必须防抖；Windows 重做是 `Ctrl+Y`；a11y 不暴露选中文本；
  性能结论必须写"文档规模 + 峰值/P95/DROP"。
- **P-002**：解析入口走 `Document::parse` 的 `catch_unwind`；`offset` 是**字节偏移**；
  TableCell 范围含前导管道、行末单元格还含尾管道；Code 的 `value` 无尾换行。
- **P-001**：release 全量编译用 `RUSTC_WRAPPER= cargo build --release -j 2`；gpui-kit 的 trait 需显式
  引入；ResizablePanel 禁用 `.overflow_hidden()`；computer-use 手法见坑 5。
- 旧实例占用 `target/release/loommd.exe` 会让 release 链接失败——重编前先关掉运行中的 loommd 进程。
- `cargo xtask` alias 固定 release（bench 预算按 release 设定）。
- gpui-fps 的 HUD 默认锚右上（遮挡顶栏右侧控件）——本项目锚右下并设 `frame_budget`（16.7ms）。
- gpui-kit 接触面收在 `loommd-app`；其余 crate 零框架依赖（standards/01 §2）。
- 不引入 tokio；网络选 ureq；网络只出现在 `loommd-translate`。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；quiet-md 的 Nucleo 图标不可提取。
- check-size / check-secrets：Git Bash 且 cwd 为项目根；管道（`| tail`）会吃掉真实 exit code。
