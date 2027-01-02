# 规范 02：代码规范

- 状态：定稿
- 日期：2026-12-12（2026-12-21 修订：增补 §8 分层与后端优先，见 standards/11）

## 1. 工具链与硬门槛（初始化时回填）

> 原则：**每个坑位必须有自动化工序**——格式化器管风格、linter 管坏味道、CI 管执行；
> **能机械化的纪律优先机械化**（lint 规则 / CI 步骤），条文只管机器管不了的事；
> 没有工具支撑的规则等于没有规则。

| 坑位 | 工具 | 命令 | CI 强度 |
|---|---|---|---|
| 格式化 | rustfmt | `cargo fmt --all --check` | check 挂门禁 |
| Lint | clippy | `cargo clippy --workspace --all-targets -- -D warnings` | `-D warnings` error 级挂门禁 |
| 类型检查 | rustc(经 cargo) | `cargo check --workspace --all-targets` | 挂门禁 |
| 测试与构建 | cargo test | `cargo test --workspace --locked` | 挂门禁 |

- 锁文件（lockfile / requirements hash 等）一律提交入库；依赖版本锁定。
- 锁文件一律提交入库(`Cargo.lock`);依赖版本锁定。
- 本项目语言:Rust(edition 2024);MSRV 1.89(跟随 cpui 0.5,随其升级同步修订),`rust-toolchain.toml` 固定 stable 工具链入库。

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
- "为了一个小功能引入一个大依赖"视为超标行为（standards/04 §5）。

## 6. 注释与可读性

- 注释写"为什么/约束"，不复述代码；**注释语言不设任何约束**（模板不作约定，项目自定）。
- 公共 API 文档注释首行一句话摘要（语言随项目约定）。
- 临时方案必须带 `TODO(ADR-xxxx)` 或 issue 引用，禁止无主 TODO。
- 测试位置按语言惯例（细则见 stacks/ 栈预设回填）：单元测试随源码；集成测试集中目录。

## 7. 写码纪律（ponytail，vendored 技能）

- 写任何代码前参照 `.agents/skills/ponytail/SKILL.md`（MIT，vendored，语言无关）：**最小完整改动**——只写任务必需的代码，优先复用仓库既有结构与依赖，不造没人要的抽象/包装/"为以后准备"的代码；一行能写清就不写三行；修 bug 先 grep 全部调用方、在共享代码处修根因一次。
- 但**绝不削减**：信任边界校验、防数据丢失的错误处理、安全、可访问性、用户明确要求的内容。
- 新增非平凡逻辑（分支/循环/解析器/资金与安全/全新脚本或应用）必须附带一个小测试或断言式自检；带已知局限的捷径用 `shortcut: <局限>, <何时升级>` 格式注释。
- 与本规范的关系：ponytail 是工作纪律（怎么想），本规范是硬门槛（必须过）；冲突时以本规范为准。其 `shortcut:` 标记在本项目按 §6 落地为 `TODO(...)` 形式。

## 8. 分层与后端优先

- 新功能/能力遵循 [standards/11](11-backend-first.md) 与 [ADR-0016](../adr/ADR-0016-ui-only-app-backend-core.md)：
  先判能否独立成后端核心逻辑块；除必须 UI 接管的绘制/交互/平台界面适配外，纯逻辑不得写入 `aimio-app`。
- 后端暴露自有类型与唯一公开入口（命令/查询/事件/数据结构）；依赖方向 `aimio-app → 后端`，后端
  不依赖 `cpui`/`aimio-app`/UI 状态；混合文件先拆接缝，新能力先开后端入口再接 UI 适配。

## 附录 A：依赖准入表

| 依赖 | 版本线 | 用途 | 为何必须 | 维护方 | 备选与否决理由 |
|---|---|---|---|---|---|
| cpui / cpui-icons / cpui-render / cpui-test | 0.5(**固定快照** `third_party/cpui/`，上游 0.5.0 + 2 组本地补丁：焦点环宽度（ADR-0022）、运行时换字体（Q-225-B）；来源与补丁表见 [AIMIO-MD-SNAPSHOT](../../../third_party/cpui/AIMIO-MD-SNAPSHOT.md) 与 [ADR-0007](../adr/ADR-0007-cpui-dependency-for-remote.md)；后续升级 = 替换快照 + 重放补丁 + 跑门禁) | UI 框架(CPU 渲染 immediate-mode)、图标、渲染器与离屏测试 | 项目指定技术栈(ADR-0001) | Apache-2.0;上游 0.x minor 可能破坏 API |
| markdown | 1.0.0 | `aimio-markdown::parse`:CommonMark+GFM → mdast,AST+原文偏移 | 与原版同源;MIT;已知 panic(#275)→ 调用方 `catch_unwind` | 否决 pulldown-cmark(事件流不同源) |
| serde / serde_json | 1 / 1 | 配置与译文缓存序列化 | 事实标准;MIT OR Apache-2.0 | 开 derive;不为配置另引 TOML |
| sha2 | 0.10 | 块内容哈希键(SHA-256) | `DefaultHasher` 不跨版本稳定;RustCrypto | MIT OR Apache-2.0 |
| ureq | 3.5(json + socks-proxy) | 翻译 provider HTTP(OpenAI 兼容+SSE)与更新通道 | 同步客户端贴 thread+mpsc+Waker 模型;**禁 tokio,HTTP 全仓唯一** | MIT OR Apache-2.0;否决 reqwest |
| trash | 5 | 删除走系统回收站 | 原版口径:防不可逆误删;MIT | aimio-app |
| winresource | 0.1 | 构建期嵌 .ico 与版本信息(Windows) | exe 图标/版本资源;仅 build-dependency | aimio-md/build.rs |
| gif | 0.14(已锁 0.14.2;W3 移入 aimio-app `[dependencies]`;Winc/plinth 同版本线) | GIF 解码首帧为 RGBA(`Bitmap::from_rgba`) | 本地 GIF 图片支持;MIT/Apache-2.0;cpui 仅解码 png/jpeg/webp;成熟小库(闭包约 3 包) | gif 社区 | 否决 image 大包(仅需 GIF,避免与 cpui 解码重叠);否决自写 LZW/调色板/透明处理(不值得) |
| zune-jpeg | 0.5.17（`aimio-markdown` 直接依赖，`default-features=false, features=["std","x86"]`；原经 cpui 传递依赖已在 Cargo.lock，审计 45·15 仅升级该 crate） | 大 JPEG（>16MP）DCT scale-to-fit 目标尺寸缩放解码（`decode/scaled.rs`），避免全尺寸解码内存尖峰与 cpui 256MB 像素上限失败 | 与 cpui 同一 JPEG 解码库（口径一致）、无新增包；MIT OR Apache-2.0 OR Zlib | zune 社区 | 否决仅报错拒绝大图（现代手机照片不可用）；否决自写 JPEG 解码/缩放 |
| rfd | 0.15（锁定 0.15.4；仅 Windows 目标依赖；`default-features = false`） | 应用层系统文件对话框（打开/另存/选文件夹），取代 cpui 内置旧式文件框（ADR-0012） | Windows 现代 COM `IFileOpenDialog`/`IFileSaveDialog`（含选文件夹）；Winc/plinth 同线；MIT；应用层线程 + mpsc + Waker 贴合禁 tokio | rfd 社区 | 否决继续打 cpui `IFileDialog` 补丁、自写 Win32 COM、异步 rfd（需异步运行时）；详见 ADR-0012 |
| resvg / usvg | 0.49.0（`aimio-markdown` 依赖，`default-features = false, features = ["text", "system-fonts", "raster-images"]`，Q-196 / ADR-0021） | SVG 图片完整解码并后台光栅成 RGBA 位图（渐变/裁剪/蒙版/滤镜/内嵌位图/CSS/文本布局），交 cpui `ui.image` 显示；移除自研 SVG 子集与 `roxmltree` | Apache-2.0 OR MIT；真实徽章与图表 SVG 超出旧子集能力，旧架构无法承载 mask/滤镜/旋转文字；闭包新增第二套 `harfrust 0.12`/`skrifa 0.44` 字体栈与约 60 包（可接受，ADR-0021） | resvg 社区（linebender） | 否决继续扩自研窄子集（零散补丁无法根治）；否决复制当前 GPL-3.0 plinth SVG 引擎；否决在线渲染/不解析（离线与安全边界） |
| icu_segmenter | 2（已锁 2.4.0；Q-161 P4 移入 aimio-app 直接依赖，`default-features = false, features = ["compiled_data"]`，与 cpui 同版本同特性） | 自研行内富文本的 Unicode 行断点（UAX#14，与 cpui `wrap.rs` 同口径，不增新 crate） | 折行需完整断行规则（CJK 禁则/拉丁词界）；该库已是 cpui 传递依赖，Cargo.lock 无新增包 | icu4x；Unicode-3.0；Apache-2.0 | 否决自写简化断行（难保与当前 `ui.rich_text` 同口径，"至少不劣于"难证明）；否决新增断行库 |
| unicode-segmentation | 1（与 cpui 同版本线，已在 Cargo.lock） | 行内折行的字素边界（超宽单元拆分、禁则标点回退，与 cpui `wrap.rs` 同一套调用） | 组合字符/emoji 字素拆分标准实现；传递依赖、不增包 | unicode-rs；MIT OR Apache-2.0 | 否决按 `char` 拆分（组合字符与 emoji 会被拆开）；与 cpui 同版本同依赖 |
