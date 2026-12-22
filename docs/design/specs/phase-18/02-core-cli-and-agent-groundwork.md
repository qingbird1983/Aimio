# Phase-18 设计 02：MD 后端核心 CLI 化与 Agent 接入铺垫

- 状态：定稿（2026-12-23 所有者定稿，Phase-18 实施依据）
- 日期：2026-12-23
- 关联：[Phase-18 合同](../../plans/phase-18-backend-core-portability.md) ·
  [设计 00 内核下沉与可移植契约](00-core-extraction-and-portability.md) ·
  [设计 01 依赖与 plinth 适配代码保留](01-self-built-engines-and-deps.md) ·
  [ADR-0019](../../adr/ADR-0019-backend-core-portability.md) ·
  [ADR-0020](../../adr/ADR-0020-self-built-first-minimal-deps.md) · [standards/02](../../standards/02-coding.md) ·
  [standards/03](../../standards/03-security.md) · [standards/07](../../standards/07-testing.md)
- 何时读：实施后端核心 CLI、设计机器可读接口、为后续 Agent 接入写契约/文档前。

## 1. 目标

在下沉后的、与 UI 无关的 Markdown 后端核心之上，提供**无 UI 可运行、确定性、可脚本化/Agent 调用**的
CLI 入口：

- 命令覆盖后端核心能力（解析、文档模型、语义/大纲/链接/脚注、排版、场景、查询、校验/往返、后续编辑）。
- 输入/输出机器可读（JSON/JSONL）、版本化 schema、结构化错误与明确退出码；默认只读、无交互、无网络。
- CLI crate 只依赖后端 crate（`aimio-markdown` 及后续 `aimio-workspace`/`aimio-editor`/`aimio-translate`
  等），**绝不依赖 `cpui`/`aimio-app`**；字体度量/位图解码/文案通过核心端口的无头实现注入。
- 为后续 Agent 接入沉淀：命令清单、I/O 契约、能力自描述、权限/安全边界、测试护栏与文档骨架
  （本轮只写设计与契约，不实现 Agent，不预建对外文档空壳）。

## 2. 入口形态与目录（工作名，定稿时确认）

- 新 crate：`crates/aimio-cli`（工作名；bin 名 `aimio-core`，与 GUI 的 `aimio-md.exe` 分开），
  `publish = false`，零 UI 依赖；结构守卫检查其 `Cargo.toml`/源码无 `cpui`/`aimio-app`。
- 只声明对后端公开 API 的依赖（Phase-18 先接 `aimio-markdown`；后续再接 `aimio-editor`/
  `aimio-workspace`/`aimio-translate`/`aimio-config`，按命令分批接入）。
- 不放进 `aimio-app`、不借用 GUI 的 `App`/cpui 状态；不把逻辑写在 CLI 里（CLI 只做参数解析、
  端口注入、结果序列化与退出码映射）。

## 3. 无头端口实现（CLI 自己的适配，不污染核心）

| 核心端口 | CLI 实现（无 UI） | 说明 |
|---|---|---|
| `TextEngine` | 默认 `FixedMetrics`（按字号/角色确定性字宽表，测试可复现）；可 `--metrics <json>` 注入真实字体度量表 | 保证 layout/scene 命令不依赖系统字体/gpu 也能跑；真实字体表后续可由独立无头适配器提供 |
| `RasterCodec` | 默认 stub（不实际解码位图，可返回尺寸/占位）或后续纯 Rust 解码；`--no-media` 语义 | 解析/排版/场景不因缺图片解码崩溃；图片命令后续接后端解码 |
| `Localizer` | 内置 key→占位/英文或 `--locale <zh-CN|en-US>` 读取 `aimio-i18n` 纯逻辑 crate | 文案是可测的纯数据；不依赖窗口 |
| `PaintBackend` | CLI 不绘制；`scene` 命令输出核心 `Scene` JSON（DrawOp/HitRegion/A11yNode） | 换 UI 栈由该栈实现绘制；CLI 只验场景结构 |
| 远程图片 | 不联网；远程图返回占位/Blocked 状态（后续显式网络命令另设） | 网络红线不变 |

## 4. 命令集（v1 建议；渐进扩展）

统一约定：命令名 `aimio-core <verb> [options]`；`--input <path|->` 支持 stdin；`--output <path>` 默认
stdout；`--format json|jsonl|text`（默认 `json`）；`--schema-version 1`；JSON envelope 见 §5。

| 命令 | 作用（映射后端公开入口） | 主要选项 | 输出 |
|---|---|---|---|
| `capabilities` | 自描述：版本、schema 版本、命令清单、参数/能力、限制 | — | JSON 能力表（Agent 探测入口） |
| `schema [command]` | 输出某命令输入/输出 JSON Schema | `--command` | JSON Schema |
| `parse` | Markdown → 自有 AST（节点种类/原文范围/子节点/属性/定义/大纲） | `--input`、`--include-ranges`、`--math`/`--frontmatter`（默认开） | AST JSON |
| `document` | Markdown/HSV → `RichDoc` 块模型与往返校验 | `--input`、`--check-roundtrip`、`--output` | 块/区间/诊断 JSON |
| `outline` / `links` / `footnotes` | 大纲、链接与引用、脚注索引（纯查询） | `--input` | 条目 JSON |
| `layout` | L1/L2/L3：语义/样式/排版结果（块尺寸、items、media_requests、缓存统计） | `--width`、`--font-size`、`--line-height`、`--dark`、`--metrics`、`--editing` | LaidDoc JSON（核心自有类型） |
| `scene` | L4：核心场景（DrawOp/HitRegion/A11yNode）+ 可选的查询几何 | 同 `layout` + `--viewport`、`--query click|caret|selection` | Scene/查询 JSON |
| `validate` | 解析/模型不变量：范围合法、UTF-8 边界、往返无差异、媒体/限制诊断 | `--input`、`--strict` | 诊断列表 + `ok` |
| `edit`（后续） | 应用编辑命令计划（包裹/链接/块转换/源块编辑等，经 `aimio-editor`/document 事务） | `--input`、`--ops <json|->`、`--output`（显式写） | 结果源码/事务摘要；默认不覆盖原文件 |
| `batch`（后续） | stdin 每行一个 JSON 请求（`{"id","command","args"}`），stdout 每行响应 | `--format jsonl` | JSONL 响应；适合 Agent/CI |
| `version` / `help` | 版本、帮助；`--help` 不依赖 UI | — | 文本/JSON |

- **v1（Phase-18 必须）**：`capabilities`、`schema`、`parse`、`document`、`outline`、`links`、`footnotes`、
  `layout`、`scene`、`validate`、`version`、`help`。
- **后续（Phase-19/按需）**：`edit`、`batch`、`workspace` 扫描/索引命令、`translate` 命令、`export`
  等；每次纳入须更新能力表、schema 与测试。
- 其它域（workspace/translate/editor）后续以同一 CLI 命名空间扩展，先保证 MD 核心闭环。

## 5. 机器可读契约（Agent 铺垫）

1. **统一响应 envelope**（版本化）：
   ```json
   {"schema":"aimio.core/v1","ok":true,"command":"parse","data":{...},"warnings":[]}
   ```
   失败：`{"schema":"aimio.core/v1","ok":false,"command":"parse","error":{"code":"INVALID_INPUT","message":"…","details":{...}},"warnings":[]}`。
   stdout 只放结果 envelope（或 `batch` 的 JSONL 响应）；日志/进度/诊断去 stderr；`--format text` 仅供人读。
2. **错误码**（稳定枚举）：`INVALID_ARGUMENT`、`INVALID_INPUT`、`INPUT_TOO_LARGE`、`LIMIT_EXCEEDED`、
   `UNSUPPORTED`、`NOT_FOUND`、`PERMISSION_DENIED`、`IO_ERROR`、`INTERNAL`；与退出码映射：
   0 成功、2 参数/输入错误、3 不支持/超限、4 IO/权限、1 内部错误。错误对象含 `code`/`message`/
   `details`（位置/行号/原因），不把 panic/栈抛给调用方（命令边界兜底转 `INTERNAL`）。
3. **确定性**：同一输入/选项/度量 → 字节级稳定输出顺序（JSON 字段序固定、数组声明序稳定、无时间戳
   随机数；`capabilities` 可含版本号）；locale 不进入逻辑输出（除非显式 `--locale`）。
4. **输入模型**：`--input -` 读 stdin；默认只读、无交互确认、无网络；任何写盘命令必须显式
   `--output`/`--in-place`，写文件走原子写（临时文件+rename）；拒绝未授权路径/越界路径按错误返回。
5. **版本与兼容**：`schema` 字段/`schema_version` 随契约变更递增；新增字段为兼容扩展，删除/改语义须
   ADR/设计修订；`capabilities` 暴露 `commands`、`schema_versions`、`features`、`limits`（如 Mermaid
   节点/边、文档大小）。
6. **自描述**：`capabilities` 是 Agent 发现能力的第一入口；`schema <command>` 提供 JSON Schema，
   后续可生成文档/客户端类型（不手动维护多份）。

## 6. Agent 接入铺垫（文档与安全边界）

- **本轮交付的"铺垫"**：本设计（命令/契约/安全/端口/测试）+ 后续 CLI crate 实际落地时的
  `capabilities`/`schema` 自描述 + 设计 00 的 `headless_pipeline` 测试。不在本轮实现 Agent、工具调用、
  协议服务器或对外文档空壳。
- **后续对外文档**（CLI 落地后按 `docs/AGENTS.md` 规则渐进建立，不预建空目录）：`reference/` CLI
  命令参考 + JSON schema 示例、`internals/` 无头架构；Agent 接入规划另立设计（权限模型、会话/审批、
  工具 schema、网络/写盘白名单）引用本设计。
- **安全边界（写给后续 Agent）**：
  - 默认只读、无网络（网络仅显式命令且复用 `aimio-update`/`aimio-translate` 边界）；无 shell/任意
    进程执行；不读取未声明目录之外的文件；不输出密钥/配置敏感值（配置命令另设计脱敏）。
  - 写操作显式、原子、默认不覆盖原文（`--output` 必需；`--in-place` 也需显式）；失败不产生半截文件。
  - CLI 不含 UI/交互状态；不依赖 `cpui`/窗口/字体系统（默认确定性度量，真实字体度量需显式注入）。
- **给 Agent 的设计约束**：优先调用高层命令（`parse`/`document`/`scene`/`validate`）而非在 Agent 侧重写
  解析/布局；通过 `capabilities`/`schema` 发现能力；读取结构化错误并据此重试/降级；批量用 JSONL。

## 7. 测试与验收（Phase-18 范围）

- 单元/集成：每个 v1 命令有正常 + 无效输入 + 超限/不支持 + 空输入 用例；`layout`/`scene` 用固定
  `TextEngine` 做几何断言（宽/高/基线/命中区），不靠截图；确定性与 envelope/schema 校验（可加
  `jsonschema` 仅 dev 或自检字段）。
- 依赖守卫：`aimio-cli` manifest/源码零 `cpui`/`aimio-app`/窗口依赖；`cargo tree -p aimio-cli` 验证；
  CLI 集成测试不启动 GUI/不构建 `aimio-app` 即可通过。
- 契约快照：对代表性文档（公式、Mermaid、图片/SVG/GIF、脚注、表格、编辑态、frontmatter、HTML）
  固定输出结构断言；schema 变更走设计修订并同步 `schema_version`。
- 兼容/回退：错误输入不 panic；损坏/超大输入触发稳定错误码；`capabilities` 命令行可机器解析。
- 性能：`parse`/`layout`/`scene` 在 200KB/1MB 文档上的 CLI 端到端耗时不明显劣化核心基准；批量 JSONL
  不逐行重启进程（后续）。
- 验收归入 Phase-18 A 清单（`design/plans/phase-18-backend-core-portability.md`）：命令可运行、
  输出合法 JSON、无 UI 依赖、错误码/退出码符合契约、文档同步。
