# 规范 02：代码规范（T1 精简版；T2 升级时替换为全文版）

- 状态：定稿（§1 工具链表格初始化时填写；修订走 roadmap 决策日志或升级后 ADR）
- 日期：2026-12-04
- 何时读：写码、引依赖、配工具链前

## 1. 工具链与硬门槛（初始化时回填；语言栈建议见模板 stacks/ 预设）

> 原则：**每个坑位必须有自动化工序**；能机械化的纪律优先机械化，条文只管机器管不了的事。

| 坑位 | 工具 | 命令 | CI 强度 |
|---|---|---|---|
| 格式化 | rustfmt | `cargo fmt --all --check` | check 挂门禁 |
| Lint | clippy | `cargo clippy --workspace --all-targets -- -D warnings` | error 级挂门禁 |
| 类型检查 | rustc（经 cargo） | `cargo check --workspace --all-targets` | 挂门禁 |
| 测试 | cargo test | `cargo test --workspace --locked` | 挂门禁 |

- 锁文件一律提交入库（`Cargo.lock`）；本项目语言：Rust（edition 2024）；运行时/编译器版本：跟随 gpui-kit 的
  MSRV（2026-12 要求 Rust 1.100+，随其升级同步修订），`rust-toolchain.toml` 固定 stable 工具链入库。

## 2. 注释与可读性

- 注释写"为什么/约束"，不复述代码；**注释语言不设任何约束**。
- 临时方案必须带 `TODO(说明+日期)`，禁止无主 TODO。
- 源码与测试分目录（布局见 standards/01 §2）；monorepo 每包自带 README 说明书。

## 3. 依赖准入

- 少而稳：优先官方/主流维护包，同等功能不引入第二个；"为小功能引入大依赖"视为超标。
- 新依赖**先登记**（本篇附录 A）后引入；禁止未审计的 git 直引依赖。
- **许可证红线**：本项目全部自研，不复制 GPL 代码（决策见 roadmap §4）；引入依赖前核对许可证，
  GPL/AGPL 类依赖需先写决策记录。

## 4. 写码纪律（ponytail，vendored 技能）

- 写任何代码前参照 `.agents/skills/ponytail/SKILL.md`（MIT，语言无关）：**最小完整改动**——
  只写任务必需的代码，优先复用既有结构与依赖，不造没人要的抽象；修 bug 先 grep 全部调用方、在共享代码处修根因一次。
- 但**绝不削减**：信任边界校验、防数据丢失的错误处理、安全、可访问性、用户明确要求的内容。
- 新增非平凡逻辑必须附带一个小测试或断言式自检。
- 本规范是硬门槛（必须过），ponytail 是工作纪律（怎么想）；冲突时以本规范为准。

## 附录 A：依赖准入表

> 2026-12-04 框架重选型（cpui → gpui-kit）后整表重写。原 cpui / cpui-icons / pulldown-cmark / ropey /
> unicode-segmentation / unicode-width 六项作废——rope、文本测量、折行由 gpui-kit 内部实现承接。
> Markdown 解析库已于 Q-003 定为 `markdown`（wooorm/markdown-rs），见下方已准入表与 roadmap §4 决策日志。

已准入：

| 依赖 | 版本线 | 用途 | 为何必须 | 备注 |
|---|---|---|---|---|
| markdown | 1.0.0（`^1.0.0`，与 gpui-kit 同版本线） | `aimio-md`：CommonMark + GFM → mdast，AST + 原文偏移对照 | 与 gpui-kit 渲染同源（gpui-kit 内部即 `to_mdast` + `ParseOptions::gfm()`），块结构与 TextView 预览对齐 | MIT；wooorm/markdown-rs；MSRV 1.56（远低于本项目 1.100）；`no_std`；deps 仅 serde（可选）+ unicode-id；经 gpui-kit 传递引入已在树中，跟随 gpui-kit 版本线避免双份编译；**已知坑**：1.0.0 在部分输入 panic（wooorm/markdown-rs#275）→ 调用方必须 `catch_unwind` |
| gpui-kit | ^0.12 | UI 组件库（组件/主题/编辑器/Markdown 渲染/虚拟列表/分割布局） | 项目指定技术栈 | Apache-2.0；内置 Lucide 图标（`assets` feature）；features 另开 `tree-sitter-markdown`（Q-002 起，Editor 的 Markdown 高亮）；上游 GPUI 快照由 gpui-kit 精确锁版（CI 强制校验），应用侧只跟随 gpui-kit 版本线；**0.x minor 可能破坏 API** |
| gpui-fps | ^0.12 | 性能 HUD（FPS / 帧耗时 / GPU / 内存，读 GPUI 帧跟踪） | Q-002 滚动预算实测的量具；Q-008 `xtask bench` 预算判定同源 | Apache-2.0；与 gpui-kit 同步发版同版本线；Q-002 经实测后若不再需要可移除并在此表注销 |
| serde | 1（`^1.0`，树中 1.0.229） | 译文缓存的序列化 | 缓存要落盘与重载；Rust 事实标准 | MIT OR Apache-2.0；MSRV 1.56；经 gpui-kit 传递引入已在树中；开 `derive` feature |
| serde_json | 1（`^1.0`，树中 1.0.154） | 译文缓存文件格式 | 与 serde 配套；缓存是本地小文件，JSON 可读可手改 | MIT OR Apache-2.0；MSRV 1.71 |
| sha2 | 0.10（`^0.10`，树中 0.10.9） | 块内容哈希键（SHA-256） | 缓存键必须跨版本 / 跨平台稳定，`std` 的 `DefaultHasher` 不作保证 | MIT OR Apache-2.0；RustCrypto；经 gpui-kit 传递引入已在树中 |
| ureq | 3.5（`^3.5`，最新 3.5.2） | 翻译 provider 的 HTTP 调用（OpenAI 兼容接口，SSE 流式） | 同步客户端最贴"后台线程 + 事件回传"的模型；SSE 用 `into_reader()` 逐行读，中断 = drop reader | MIT OR Apache-2.0；MSRV 1.85（低于本项目 1.100）；features 开 `json`；选型理由见下方选型记录；**修订触发**：需 HTTP/2、SOCKS 代理或与 GPUI 内部 HTTP 栈深度复用时重开决策 |
| trash | 5（`^5`，落 5.4.0） | Q-052：删除菜单项把文件 / 目录移入系统回收站 | Aimio 没有版本历史，`fs::remove_file` 不可恢复；`trash` 在 Windows 走 `IFileOperation`、在 macOS / Linux 走各自回收站，比自写 FFI 少一半代码 | MIT；跨平台（Windows / macOS / Linux）；新增传递依赖 `urlencoding`；**修订触发**：需要「永久删除 / 清空回收站」或跨平台行为不一致时重开决策 |

| image | 0.25（`^0.25`，树中 0.25.10） | Q-054：窗口图标（PNG 转 RGBA） | gpui 的 `WindowOptions.icon` 只接受 `RgbaImage`；`image` 已在 gpui 依赖树中，同版本线不新增重复编译 | MIT OR Apache-2.0；只开 `png` feature。**修订触发**：gpui 换掉 `image` 或窗口图标改用其他格式 |
| winresource | 0.1（`^0.1`，落 0.1.34） | Q-054：构建期把 `.ico` 与版本信息嵌进 exe（Windows） | 没有它，exe 在资源管理器 / 任务栏里是默认图标；只在 Windows 的 build-dependency 里 | MIT；仅构建期依赖，不进运行时；**修订触发**：改用其他资源工具或跨平台打包链 |
计划引入（**开工前必须补齐本表的版本线与许可证**，再写入 `Cargo.toml`）：

| 依赖 | 用途 | 何时引入 |
|---|---|---|
| 东南亚文字分词（icu_segmenter，可选） | 泰/老挝/高棉/缅甸按词折行 | 视需求（排版归 gpui-kit 后大概率不再需要） |

> **已否决（2026-12-04，Q-008）**：fluent-bundle / unic-langid（界面文案多语言）——
> 界面文案约 40 条、只有 zh-CN / en-US 两种语言，fluent 的 ICU 数据与解析器属"为小功能引入大依赖"；
> `aimio-i18n` 改用零依赖的类型安全文案表（枚举 key，漏译编译期暴露）。
> 修订触发：语言数超过 3 种、或需要复数 / 性别 / 变量插值时重开决策（roadmap §4 决策日志）。

> 选型约束：HTTP 客户端只允许一个（reqwest 与 ureq 不同时引入）；异步运行时**不引入 tokio**——
> gpui-kit / GPUI 自带异步任务模型（`cx.spawn` + `BackgroundExecutor`），网络请求在后台任务或线程里跑、
> 结果经 GPUI 事件回传。
>
> **HTTP 选型记录（2026-12-04，Q-002 产出）**：定 ureq ^3（MIT/Apache-2.0 双许可）。
> 理由：① 网络调用固定放后台线程（红线：不用 tokio 做应用运行时）→ 同步客户端最贴 GPUI 模型，
> 结果经事件回传；② SSE 流式用 `into_reader()` 逐行读，**中断 = drop reader**，天然满足 Q-007 可中断要求；
> ③ 依赖树事实：reqwest 全家（改名包 `gpui-pre-reqwest`，锁 `=0.3.15`）已随 gpui-kit `assets` feature
> 在树中（连带 tokio / tokio-rustls），但那是 gpui-kit 内部实现细节——应用直引 reqwest 要么与改名包
> 双份编译，要么绑死 gpui-pre 发布节奏，均不可取；ureq 为标准包名、增量小（rustls 已在树中）。
> tokio 传递依赖的存在不破红线：应用代码不出现任何 tokio API。
> 修订触发：Q-007 若需 HTTP/2、SOCKS 代理或与 GPUI 内部 HTTP 栈深度复用，重开决策（roadmap 决策日志）。
