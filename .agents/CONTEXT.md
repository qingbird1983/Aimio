# 会话交接接口

- 更新：2026-12-30 · 会话主题：**侧栏详情首行彩标中心对齐微调：所有者验收通过、安装版已重建（0.1.3 未升；仅本地未推送），封存** · 分支 `main`
- 下一轮首项：无进行中任务，从 §3 backlog 取或等所有者指派。审计 43 全部发现已收口封存，下一轮全仓审计时先核对 43 号 Should/Nice 的收口状态。
- **侧栏彩标微调（2026-12-30，封存）**：详情首行彩标左缘 = 高亮 + 5（`sidebar/paint.rs`，Q-236 二轮 +2 → +5），中心与下方目录行图标槽中心（高亮 +17）竖向对齐；`sidebar_tree` 中心对齐断言 ±2、`reveal_tests` 采样点 42→45 随动。验收通过；release 构建（4m25s）→ ISCC（4.5s）→ `dist\aimio-0.1.3-setup.exe` 8,544,610 B（0.1.3 未升；仅本地，未推送）；target/ 已按 roadmap §3.5 清理。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-239（2026-12-30，所有者裁决「安排全部修复」）**：审计 43 的 3 Must / 17 Should / 24 Nice 全部落地（明细见 [CHANGELOG](../../CHANGELOG.md) Fixed 区 Q-239 条目与 [research/43](../docs/design/research/43-ponytail-audit-2026-12-30.md)）。测试基线 **1420**（1412 + 净增 8：链接拒绝矩阵、表格 `|` 往返、TeX 长链、Google 解析、Unicode 改名、IPC 僵死客户端、mark_pending 记账、下载层 mock×5、lenient 类型错误，扣除删除的死链孤岛测试）。

## 关键实现事实（下一轮排查/续作用）

- **Must 速查**：`resolve_link` 拒绝矩阵在 `aimio-workspace/src/links.rs`（解码后拒 `:` / 绝对 / `has_root` / 前导分隔符 / Prefix·RootDir 组件 + canonicalize 前缀校验防 `..`/symlink 逃逸，消费端 app 与 CLI 自动受益）；表格 `|` 出口在 `document/inline/inline_objects.rs`（alt/url/title 用 `\|`、tex 用 `\vert `〔带空格防 TeX 命令名贪婪〕、RawHtml 用 `&#124;`〔CommonMark 不解码 tag 内 `\|`，`\|` 会第二轮无限增长〕）；TeX 修在 `tex/parser.rs` 的 `attach`/`merge` 与 prime 分支（平铺进既有 `Node::Row`，MAX_DEPTH 不覆盖 script 链）。
- **IPC 重写**（`aimio-platform/src/lib.rs`）：overlapped I/O（自声明的 `Overlapped` repr(C) + CreateEventW/WaitForSingleObject/CancelIoEx/GetOverlappedResult），连接与读各有 10s 上限，`listen_loop_with_timeouts` 参数化（测试用短超时）；管道名 `ipc_pipe()` 拼会话 id（`ProcessIdToSessionId`），取不到回退全局名；创建失败 `eprintln!` 诊断后退出。
- **拆分后新文件**：`aimio-workspace/src/links_tests.rs`、`files_tests.rs`、`aimio-platform/src/windows/windows_tests.rs`、`aimio-markdown/src/document/inline/inline_objects.rs`（对象出口 + `|` 转义）、`typeset/cache_support.rs`（LayoutEnv + 字节估计）、`aimio-app/src/workspace/document_cache_scope.rs`（缓存作用域方法组）。
- **取舍登记**：`RichDoc::edit_block`/`replace_block` 保留（审计 43·37 备选项「登记公共面」——它们是 W0 往返保真测试〔编辑块 → 邻块字节不变〕唯一公共入口；删除需重写 8 个高价值测试，export.rs 注释已登记）；`sort_entries` clone、`move_to` TOCTOU、`native()` lossy 三处留档注释。
- **check-secrets 扩面教训**：新增「任意盘符 + 本仓实际个人根目录名」泛化模式与 `rs iss` 扫描面后，存量 6 文档 + CHANGELOG + 2 pitfalls 的本机盘符路径已批量改写为「cpui上游/原版Aimio/plinth上游」等去标识形态；third_party 官方文档示例的两处虚构用户名（me/ada）走 ALLOWLIST（复查 2027-03-30）。写守卫类文档时模式与样例都用非字面描述（本轮 CONTEXT 首稿两次字面命中自家新模式，与 43 号报告同款坑）。
- **Bash 工具坑**：heredoc 里的 `\\` 会被工具层吃成 `\`（Rust 源/正则都被害过两次）——写含反斜杠的代码一律用 Edit/Write 工具；python 批量替换用 `chr(92)` 构造反斜杠。
- 既有速查：`cargo test` temp PermissionDenied 时 TEMP/TMP 指仓库内 `target-scratch`；`aimio-workspace` 路径别名用例须系统 temp 单跑；**不要**自动启动 Aimio GUI 或桌面 bat。

## 自验（2026-12-30，Q-239 轮）

- **passed**：`cargo fmt --all -- --check`；`cargo clippy --workspace --all-targets --locked -- -D warnings`；全量 `cargo test --workspace`（**1420 passed / 0 failed**）；`scripts/check-size`（6 个本轮超限文件已拆分达标；1 项既有软上限提醒非本轮引入）；`scripts/check-secrets`（1280 文件 × 8+3 模式，含 rs/iss 新扫描面）。
- 验收与安装版（2026-12-30）：所有者通知验收通过；release 构建（4m17s）→ ISCC（5.0s，`%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe`）→ `dist\aimio-0.1.3-setup.exe` 8,544,549 B（FileVersion 0.1.3 未升；仅本地，未推送）。
- **not run**：push（授权边界：须所有者明确要求）。
- 提交：Q-239 实施 `0e08854`；本轮封板文档随验收集提交。此前 43 号报告轮提交 `6ee82b2` / `34b4fa2`。

## 风险 / 待留意

- IPC overlapped 重写是真重写（阻塞式 → 事件等待）：验收时重点测第二实例转发（双击文件唤起）、快速用户切换场景；测试已覆盖「连上挂住」恢复，真实多会话场景无法自动化。
- LayoutCache 失效接在语言/主题切换点（`settings/mod.rs` 两处 `invalidate_typeset_cache`）；若后续加第三种「影响排版文本/配色」的全局切换，记得同样接失效。
- 本机完整性标签坑（2026-12-29 实证）：仓库根曾被注入 Low 完整性 + Everyone DENY；写 APPDATA/temp 被拒先 `icacls <仓库>` 排查。
- 发布链路依赖代理 7897；git/gh 直连 github 常 reset；既有教训 P-072 / P-073 / P-010 / P-049 / P-070 / P-074 / P-075；cpui 快照补丁 13 文件/两组，升级按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放。
- 安装版构建后清理仓库 `target/` 缓存（roadmap §3.5）。
