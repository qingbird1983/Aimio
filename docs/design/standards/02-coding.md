# 规范 02：代码规范

- 状态：定稿（§1 工具链表格初始化时填写；修订走 ADR）
- 日期：2026-12-08
- 关联：[standards/01](01-repo-structure.md) · [standards/03](03-security.md) · [standards/04](04-size-control.md)
- 何时读：写码、引依赖、配工具链前

## 1. 工具链与硬门槛

> 原则：**每个坑位必须有自动化工序**——格式化器管风格、linter 管坏味道、CI 管执行；
> **能机械化的纪律优先机械化**（lint 规则 / CI 步骤），条文只管机器管不了的事；
> 没有工具支撑的规则等于没有规则。

| 坑位 | 工具 | 命令 | CI 强度 |
|---|---|---|---|
| 格式化 | rustfmt | `cargo fmt --all --check` | check 挂门禁 |
| Lint | clippy | `cargo clippy --workspace --all-targets -- -D warnings` | `-D warnings` error 级挂门禁 |
| 类型检查 | rustc（经 cargo） | `cargo check --workspace --all-targets` | 挂门禁 |
| 测试与构建 | cargo test | `cargo test --workspace --locked` | 挂门禁 |

- 锁文件一律提交入库（`Cargo.lock`）；依赖版本锁定。
- 本项目语言：Rust（edition 2024）；运行时/编译器版本：跟随 gpui-kit 的 MSRV（2026-12 要求 Rust 1.100+，随其升级同步修订），`rust-toolchain.toml` 固定 stable 工具链入库。

## 2. 错误处理

- 错误必须显式传播与分类（类型化错误 / error code），禁止裸抛/裸捕获后吞掉。
- 库层保留错误链来源；应用层给错误补充用户可读上下文后再展示。
- "不可能失败"的断言（unwrap/panic/assert）仅限测试与初始化早期；确属不变量处必须注释论证。

## 3. 并发与资源

- 共享状态优先消息/事件而非锁；必须加锁时注释注明锁序。
- 一切占用资源的对象（文件句柄/进程/网络连接）必须有确定性的释放路径；异步取消必须显式传递，禁止"吞取消"。
- 危险能力（FFI / unsafe / 反射执行 / 动态加载）默认禁用；确需先写 ADR。

## 4. 公共 API 纪律

- 对外接口（库的导出、HTTP API、CLI 参数、文件格式）100% 文档注释（首行一句话）。
- 公共 API 变更 = 语义级变更：先文档后代码；对外承诺一经发布按 semver + 弃用流程（标注弃用 + 迁移说明）。
- 内部实现默认最小可见性，扩大可见性须有理由。

## 5. 依赖准入

- 原则：少而稳。优先官方/主流维护包；同等功能不引入第二个。
- **新依赖流程**：在本篇**附录 A（依赖准入表）**登记——名称、版本、用途、为何必须、维护活跃度、备选与否决理由；**先登记后引入**。
- 禁止引入：未审计的 git 直引依赖、已撤回版本、与既有依赖功能重叠的包。
- **许可证红线**：本项目全部自研，不复制 GPL 代码（见 [ADR-0001](../adr/ADR-0001-clean-room-no-gpl.md)）；引入依赖前核对许可证，GPL/AGPL 类依赖需先写 ADR。
- "为了一个小功能引入一个大依赖"视为超标行为（[standards/04 §5](04-size-control.md)）。

## 6. 注释与可读性

- 注释写"为什么/约束"，不复述代码；**注释语言不设任何约束**。
- 公共 API 文档注释首行一句话摘要。
- 临时方案必须带 `TODO(ADR-xxxx)` 或 `TODO(说明+日期)` / issue 引用，禁止无主 TODO。
- 源码与测试分目录（布局见 [standards/01 §2](01-repo-structure.md)）：单元测试随源码；集成测试集中目录；workspace 每 crate 自带 README 说明书。

## 7. 写码纪律（ponytail，vendored 技能）

- 写任何代码前参照 `.agents/skills/ponytail/SKILL.md`（MIT，vendored，语言无关）：**最小完整改动**——只写任务必需的代码，优先复用仓库既有结构与依赖，不造没人要的抽象/包装/"为以后准备"的代码；一行能写清就不写三行；修 bug 先 grep 全部调用方、在共享代码处修根因一次。
- 但**绝不削减**：信任边界校验、防数据丢失的错误处理、安全、可访问性、用户明确要求的内容。
- 新增非平凡逻辑（分支/循环/解析器/资金与安全/全新脚本或应用）必须附带一个小测试或断言式自检；带已知局限的捷径用 `shortcut: <局限>, <何时升级>` 格式注释。
- 与本规范的关系：ponytail 是工作纪律（怎么想），本规范是硬门槛（必须过）；冲突时以本规范为准。其 `shortcut:` 标记在本项目按 §6 落地为 `TODO(...)` 形式。

## 附录 A：依赖准入表

> 2026-12-04 框架重选型（cpui → gpui-kit）后整表重写。原 cpui / cpui-icons / pulldown-cmark / ropey /
> unicode-segmentation / unicode-width 六项作废——rope、文本测量、折行由 gpui-kit 内部实现承接。
> Markdown 解析库已于 Q-003 定为 `markdown`（wooorm/markdown-rs），见下方已准入表与 ADR。

已准入：

| 依赖 | 版本线 | 用途 | 为何必须 | 备注 / 备选与否决理由 |
|---|---|---|---|---|
| markdown | 1.0.0（`^1.0.0`，与 gpui-kit 同版本线） | `aimio-md`：CommonMark + GFM → mdast，AST + 原文偏移对照 | 与 gpui-kit 渲染同源（gpui-kit 内部即 `to_mdast` + `ParseOptions::gfm()`），块结构与 TextView 预览对齐 | MIT；wooorm/markdown-rs；MSRV 1.56；`no_std`；经 gpui-kit 传递引入已在树中，避免双份编译；否决 pulldown-cmark（事件流不同源）；**已知坑**：1.0.0 在部分输入 panic（#275）→ 调用方必须 `catch_unwind` |
| gpui-kit | ^0.12 | UI 组件库（组件/主题/编辑器/Markdown 渲染/虚拟列表/分割布局） | 项目指定技术栈 | Apache-2.0；内置 Lucide 图标（`assets` feature）；features 另开 `tree-sitter-*`；上游 GPUI 快照由 gpui-kit 精确锁版，应用侧只跟随 gpui-kit 版本线；**0.x minor 可能破坏 API** |
| gpui-fps | ^0.12 | 性能 HUD（FPS / 帧耗时 / GPU / 内存，读 GPUI 帧跟踪） | 滚动预算实测的量具；与 `xtask bench` 预算判定同源 | Apache-2.0；与 gpui-kit 同步发版同版本线；若后续不再需要可移除并在此表注销 |
| serde | 1（`^1.0`，树中 1.0.229） | 配置与译文缓存序列化 | 缓存与配置要落盘与重载；Rust 事实标准 | MIT OR Apache-2.0；MSRV 1.56；经 gpui-kit 传递引入已在树中；开 `derive` feature |
| serde_json | 1（`^1.0`，树中 1.0.154） | 配置文件与译文缓存格式 | 与 serde 配套；本地小文件 JSON 可读可手改 | MIT OR Apache-2.0；MSRV 1.71；不为配置另引 TOML |
| sha2 | 0.10（`^0.10`，树中 0.10.9） | 块内容哈希键（SHA-256） | 缓存键必须跨版本 / 跨平台稳定，`std` 的 `DefaultHasher` 不作保证 | MIT OR Apache-2.0；RustCrypto；经 gpui-kit 传递引入已在树中 |
| ureq | 3.5（`^3.5`，最新 3.5.2） | 翻译 provider 与免费翻译源的 HTTP 调用（含 SSE 流式） | 同步客户端最贴"后台线程 + 事件回传"模型；SSE 用 `into_reader()` 逐行读，中断 = drop reader | MIT OR Apache-2.0；MSRV 1.85；features 开 `json`；否决 reqwest（见下方选型记录）；**修订触发**：需 HTTP/2、SOCKS 代理或与 GPUI 内部 HTTP 栈深度复用时重开决策 |
| trash | 5（`^5`，落 5.4.0） | Q-052：删除菜单项把文件 / 目录移入系统回收站 | Aimio 没有版本历史，`fs::remove_file` 不可恢复；跨平台回收站比自写 FFI 少一半代码 | MIT；跨平台（Windows / macOS / Linux）；备选 `windows-sys` 仅限 Windows；**修订触发**：需要「永久删除 / 清空回收站」或跨平台行为不一致时重开决策 |
| image | 0.25（`^0.25`，树中 0.25.10） | Q-054：窗口图标（PNG 转 RGBA） | gpui 的 `WindowOptions.icon` 只接受 `RgbaImage`；已在 gpui 依赖树中，同版本线不新增重复编译 | MIT OR Apache-2.0；只开 `png` feature；**修订触发**：gpui 换掉 `image` 或窗口图标改用其他格式 |
| winresource | 0.1（`^0.1`，落 0.1.34） | Q-054：构建期把 `.ico` 与版本信息嵌进 exe（Windows） | exe 在资源管理器 / 任务栏显示应用图标；仅 Windows build-dependency | MIT；仅构建期依赖，不进运行时；**修订触发**：改用其他资源工具或跨平台打包链 |

计划引入（**开工前必须补齐本表的版本线与许可证**，再写入 `Cargo.toml`）：

| 依赖 | 用途 | 何时引入 |
|---|---|---|
| 东南亚文字分词（icu_segmenter，可选） | 泰/老挝/高棉/缅甸按词折行 | 视需求（排版归 gpui-kit 后大概率不再需要） |

> **已否决（2026-12-04，Q-008）**：fluent-bundle / unic-langid（界面文案多语言）——
> 界面文案约 40 条、只有 zh-CN / en-US 两种语言，fluent 的 ICU 数据与解析器属"为小功能引入大依赖"；
> `aimio-i18n` 改用零依赖的类型安全文案表（枚举 key，漏译编译期暴露）。
> 修订触发：语言数超过 3 种、或需要复数 / 性别 / 变量插值时重开决策。

> 选型约束：HTTP 客户端只允许一个（reqwest 与 ureq 不同时引入）；异步运行时**不引入 tokio**——
> gpui-kit / GPUI 自带异步任务模型（`cx.spawn` + `BackgroundExecutor`），网络请求在后台任务或线程里跑、
> 结果经 GPUI 事件回传。
>
> **HTTP 选型记录（2026-12-04，Q-002 产出）**：定 ureq ^3（MIT/Apache-2.0 双许可）。
> 理由：① 网络调用固定放后台线程（红线：不用 tokio 做应用运行时）→ 同步客户端最贴 GPUI 模型，
> 结果经事件回传；② SSE 流式用 `into_reader()` 逐行读，**中断 = drop reader**，天然满足可中断要求；
> ③ 依赖树事实：reqwest 全家（改名包 `gpui-pre-reqwest`，锁 `=0.3.15`）已随 gpui-kit `assets` feature
> 在树中（连带 tokio / tokio-rustls），但那是 gpui-kit 内部实现细节——应用直引 reqwest 要么与改名包
> 双份编译，要么绑死 gpui-pre 发布节奏，均不可取；ureq 为标准包名、增量小（rustls 已在树中）。
> tokio 传递依赖的存在不破红线：应用代码不出现任何 tokio API。
> 修订触发：若需 HTTP/2、SOCKS 代理或与 GPUI 内部 HTTP 栈深度复用，重开决策。
