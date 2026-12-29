# 43-全仓健康审计(ponytail-audit,2026-12-30,v0.1.3 发布之后)

- 状态:定稿
- 日期:2026-12-30
- 关联:[research/40 上一轮](40-ponytail-audit-2026-12-29.md) · [research/41](41-ponytail-audit-2026-12-29.md) · [roadmap 看板](../roadmap/00-roadmap.md) · [standards/03 安全](../standards/03-security.md)
- 何时读:认领本报告发现的修复 Q 行时;下一轮全仓审计时(先核对本篇 Should/Nice 的收口状态);改动链接解析 / 表格序列化 / TeX 解析 / IPC 前
- 方法:按 `ponytail-audit` 技能执行的只读全仓静态审查,**不改任何代码**。范围 = 全部 12 crate + xtask + bin + scripts + installer + CI(约 13.5 万行,93 个测试文件)。执行方式:5 路分区并行精读(translate+update / workspace+platform / markdown 核心 / app UI / 周边与工程层),主流程(保存 / 打开 / 翻译会话 / 更新下载 / IPC 唤醒 / 链接点击)逐条追到底;每条发现经第二遍独立取证(亲读代码行、全树 grep 符号调用方)后才收录;两个疑点(表格 `|` 往返、TeX 深链)以临时测试实证后删除,仓库无残留。Mermaid 递归/环收敛为审计中补查点(结论:行驱动状态机 + 三色标记迭代 DFS + Kahn 拓扑,无风险)。
- 证据:门禁沿用同日 v0.1.3 发布自验记录(CONTEXT「自验 2026-12-30」:fmt / clippy `-D warnings` / 全量 1412 passed / check-size / check-secrets 全绿,当前 HEAD `aa314f5` 与其同一代码状态);本轮全部结论有 文件:行 支撑,3 条 Must 均经复核坐实。

What this repo does(本仓做什么):单用户 Windows 桌面 Markdown 翻译阅读编辑器——打开外文 `.md`,逐段对照翻译(免费源 / OpenAI 兼容 LLM),译文不覆盖原文;CPU 渲染(cpui 0.4),无 Electron/WebView。**本轮假设负载**:单人单进程、几个~几十个工作区、每库几百~几千篇 `.md`、翻译源网络秒级延迟、60fps 交互;所有判定均按此负载。文档内容按「不可信输入」对待(下载 / 翻译导入场景),本机文件系统与命名管道按「仅本机用户可达」对待。

## 上轮处置核实

40 号(4 Should)与 41 号(2 Should + 2 Nice)共 8 条发现**已全部收口**(逐条核对代码在位):图片缩略缓存 `enforce_bounds`(`thumb/image.rs:143`)、typeset 缩放基准统一 `READING_FONT_SIZE_DEFAULT`(`footnote_layout.rs:56` 等)、更新直连超时按代理分支(`github.rs:88`)、JPEG EXIF 方向(`media/image/orientation.rs` + 测试)、`full_scan_done` 落地置位(`scan.rs:220` 测试)、页面历史上限 256(`history.rs:35`)。本轮不重复收录。

## 发现(编号连续;Must 3 / Should 17 / Nice 24)

### Must fix

**1. 文内 Markdown 链接解析零路径防线:Ctrl+点击可触发 NTLM 凭据外泄 / 打开任意盘上文档 / 路径逃逸**(`crates/aimio-workspace/src/links.rs:219-268`;消费端 `crates/aimio-app/src/workspace/links.rs:56-70`)
- **What:** Ctrl+点击分两路:`resolve_local_file`(非 Markdown/非开放格式 → 系统程序)与 `resolve_link`(md + Phase-28 开放格式 → 应用内打开)。前者有完整拒绝矩阵(拒 `:` / 绝对 / `has_root()` / 前导分隔符 / Prefix 组件 / canonicalize 前缀校验,注释「文档内容不可信,审计 36·6」);后者对 `percent_decode` 后的路径**一条防线都没有**,`base.join()` 遇绝对路径(含 UNC)整体替换,`is_file()` 直接探测,消费端拿到 `LinkTarget::Document` 后无二次校验直接 `open_document`。
- **Problem:** 三条具体链:①`[点这里](\\evil.com\share\a.md)` → `is_file()` 触发 SMB 连接,Windows 自动发送 NTLM 凭据给攻击者服务器(测试矩阵只测了 UNC + `.pdf`,恰好走另一路被拒,UNC + `.md` 从 resolve_link 绕过);②`[x](指向任意盘上 md 的盘符绝对路径)` → 本机任意 md 直接在应用内打开;③`[y](%2e%2e/../../secret.md)` → 解码后 `base.join("..")` 逃出文档目录。与同文件已确立的「文档内容不可信」防御自相矛盾。
- **Fix:** `resolve_link` 在解码后套用与 `resolve_local_file` 同款拒绝条件(`:` / 绝对 / `has_root()` / 前导 `/ \`,至少先做这组纯语法检查);补 UNC / 盘符 / `..` 拒绝测试(现有矩阵只覆盖 resolve_local_file)。
- **If we skip:** 点击恶意文档里的一个链接即触发内网凭据外泄或任意本机文档打开——「文档内容不可信」原则被 md 链接单点绕过。

**2. 表格 cell 内对象(图片 alt / url / 行内公式 tex)重序列化不转义 `|`:一次编辑即静默塌表丢内容(实证)**(`crates/aimio-markdown/src/document/inline.rs:442-455,486-503,506-522,524-537`)
- **What:** 表格是顶层块,任意 cell 编辑都触发整块 `serialize_block(Table)`。`write_code_span` 在 table_cell 模式正确转义 `|`(`:479` `text.replace('|', "\\|")`,证明该场景是已知要处理的);但 `write_alt`(只转义 `[ ] \`)、`write_link_dest`(url/title 原样)、Math tex(原样)三个对象出口全部裸输出 `|`。`set_inline_math` 只拒 `$` 与换行(`source.rs:225-240`),alt/url/tex 含 `|` 可从导入或编辑进入。
- **Problem:** 实证:`| ![a\|b](u.png) | c |` 导入得 2 列表格 → 编辑任一 cell → 输出 `| ![a|b](u.png) | c |`(`|` 裸露)→ 重导入解析为多列,表格塌成 Paragraph,**数据行整行消失**;保存后文件即此形态,数据损坏落盘。
- **Fix:** `write_alt` / `write_link_dest` / Math 输出路径增加 table_cell 感知(`|` → `\|`,tex 可用 `\vert`),与 `write_code_span` 同口径;补「表格 cell 对象含 `|`」往返测试(roundtrip 13 用例均未覆盖)。
- **If we skip:** 含转义竖线图片 / 含 `|` 公式的表格一经编辑即静默写坏用户文件,属数据损坏级故障。

**3. TeX `^`/`_`/`'` 长链排版递归栈溢出:一行公式即进程级崩溃(实证)**(`crates/aimio-markdown/src/media/math/tex/parser.rs:346-367`;排版递归 `src/media/math/layout/mod.rs:304-394`)
- **What:** `MAX_DEPTH=100`(`tex/mod.rs:16`)只护 `{}`/`\left` 等嵌套入口(`row()`/`argument()` 递归处检查);`^`/`_`/`'` 走 `argument()` 单字符分支不计深度,`attach`/`merge` 对连续 `^` 逐层包 `Node::Scripts`+`Node::Row`,树深随输入线性增长,无任何上限。
- **Problem:** 实证:`x` + 5000 个 `^` → `STATUS_STACK_OVERFLOW (0xc00000fd)` 进程直接崩溃(非 panic,`parse/mod.rs:274` 的 catch_unwind 只包 markdown-rs,拦不住;排版递归与递归 Drop 同样受害)。触发:文档含一行 `$x^^^^…^$`(数千字符),打开文档 UI 线程排版即崩,无法恢复。
- **Fix:** `attach` 遇 base 已是 `Node::Scripts` 时把新参数 Row 平铺并入既有 up/down(深度 O(1)),primes 分支同理;或对产出树深度设上限,超限整条公式回退 `Node::Error`。补 `^` 链深度测试(tex/tests.rs 只有 `{` 链用例)。
- **If we skip:** 一行恶意/极端公式让应用打开即崩,且崩溃不可捕获、无恢复路径。

### Should fix

**4. 侧栏扫描线程无 waker:扫描完成不唤醒 UI,大库扫描结果静默迟到**(`crates/aimio-app/src/workspace/sidebar/scan.rs:41-55`)
- **What:** `start_scan` 的工作线程 `tx.send` 后直接结束,不调 `ui.waker().wake()`;全仓其余 12+ 处 spawn 点(document/translate/viewer/probe/fonts/dir_cache/prefetch 等)全部带 waker,唯此一处不一致。立即模式只在有事件时跑帧,`poll_scan` 每帧收割但完成时无人请求帧。
- **Problem:** 大工作区点「重扫」或快速打开触发按需全量扫描 → 数秒后完成 → 侧栏/快速打开不更新,直到用户碰一下鼠标键盘才落地;窗口最小化时延迟更久。
- **Fix:** 线程内 send 后 `app.ui_waker` 克隆并 wake(与 `gallery/data.rs:156` 同款);修时补「扫描落地唤醒」接线测试。
- **If we skip:** 慢盘/大库上「扫描悄悄失效」观感,快速打开索引空白被误判为 bug。

**5. 设置页「清除缓存」在渲染帧内同步递归删盘,量大时全窗口冻结数秒**(`crates/aimio-app/src/settings/settings_storage.rs:240`;递归实现 `translate_export.rs:53-92`)
- **What:** 用户确认后 `clear_paths` 在 UI 线程帧内同步递归删除缓存目录(远程图片缓存可达数 GB);对照:启动期同类清理已在审计 35·14 移到后台线程,设置页两条路径漏掉。子窗口共享进程,冻结影响所有窗口。
- **Problem:** 重缓存用户点「清除全部」→ 白窗数秒,可能被系统判无响应。
- **Fix:** `clear_paths` 放入线程 + mpsc + waker(与 `storage_usage` 统计同款);内存态清理留确认帧立即做,磁盘结果收割后提示。
- **If we skip:** 重缓存机器上清理操作必然卡顿,观感等同「应用死了」。

**6. Google 免费源多段响应只取第一段,译文静默截断并固化进缓存**(`crates/aimio-translate/src/free/google.rs:40-51`)
- **What:** 解析 `translate_a/t` 响应时 `items.first()` + `pair.first()`,多元素响应无聚合、无报错;该函数零解析单测。
- **Problem:** 接口对多句/带换行分段返回逐句数组时,第 2 段起静默丢弃;缺句「译文」作为成功结果写进 TranslationCache,此后每次命中错误缓存,用户难察觉。
- **Fix:** `items.len() > 1` 时逐元素提取拼接,取不到文本的元素报 `ProviderError::Protocol` 拒绝写缓存;用离线 fixture 补解析单测。
- **If we skip:** 部分文档「已译」却缺内容且被缓存永久固化。

**7. `refresh_catalog` 吞掉缓存写盘失败,UI 误报「目录已更新」**(`crates/aimio-translate/src/probe.rs:39`)
- **What:** 拉取 models.dev 目录后 `let _ = catalog::save_cache(...)` 丢弃写盘结果,函数仍返回 `Ok(catalog)`。
- **Problem:** 磁盘满/权限拒绝时 UI 报更新成功;重启后目录回退旧版,表现为「拉取老是不生效」无任何线索,与「失败时不覆盖旧缓存」的设计意图不符。
- **Fix:** 上抛保存错误,UI 提示「目录已拉取但缓存保存失败: {error}」。
- **If we skip:** 静默失败反复出现且不可诊断。

**8. 清空全部译文缓存后,未打开文档的旧版 legacy 缓存让旧译文「复活」**(`crates/aimio-translate/src/view.rs:251-267`;清理面 `aimio-app/src/translate/translate_export.rs:54-58`)
- **What:** `load_cache` 在新位置无缓存时回读文档同目录 `<doc>.zh.cache.json`;「清空译文缓存」只删当前打开文档的 legacy 文件,再清 `cache/translation/`。
- **Problem:** 老版本翻译过的 A、B 两文档各有 legacy 文件,清空全部后打开 B → 回读 legacy → 旧译文全部命中;强制重译与释放空间两个目的对 B 都落空。
- **Fix:** 清空时按 recent 文档列表批量删 legacy,或移除 legacy 回读(布局已迁移数个版本)。
- **If we skip:** 升级老用户最易踩的清除死角,行为名不副实。

**9. 安装包 digest 缺失行为与注释矛盾:注释说「跳过校验」,代码是「拒绝下载」**(`crates/aimio-update/src/github.rs:35-36` vs `download.rs:47-49`)
- **What:** `InstallerAsset.sha256` 注释写「API 未提供时为 None(跳过校验)」,而 `download` 实际在 digest 缺失时返回 `UpdateError::MissingDigest` 拒绝下载(行为更严格、正确)。
- **Problem:** 维护者按注释语义理解,调整下载流程时可能把 `MissingDigest` 检查当冗余移除,安装包校验被静默拆除——「按文档修坏」的真实风险源。
- **Fix:** 注释改为「缺失时下载阶段直接拒绝」,README 同步。一行改动。
- **If we skip:** 安全注释失真留成未来改坏校验的伏笔。

**10. 重命名大小写折叠只按 ASCII,非 ASCII 纯大小写改名误报「目标已存在」**(`crates/aimio-workspace/src/files.rs:152-156` vs `path.rs:52-54`)
- **What:** `same_ignore_case` 用 `eq_ignore_ascii_case`;Windows 文件系统折叠是全 Unicode(NTFS upcase)。同仓 `component_eq` 用全 Unicode `to_lowercase`(注释明确口径),两处不一致。
- **Problem:** `café.md` → `CAFÉ.md`:`é/É` 非 ASCII → 判定为不同文件 → `target.exists()==true` → 误报 AlreadyExists,纯非 ASCII 大小写改名无法完成(不丢数据,功能错误)。
- **Fix:** `same_ignore_case` 改用与 `component_eq` 同口径的 Unicode 折叠。
- **If we skip:** 西文/希腊文等文件名的合法改名被静默拒绝。

**11. `aimio_workspace::create_document` 死代码:行为(立即落盘)与产品语义(内存草稿)相反**(`crates/aimio-workspace/src/files.rs:83-90`)
- **What:** 全树 grep 确认生产零调用(app 的 `App::create_document` 走 `next_path` + 内存草稿,首次保存才写盘);唯一使用者是 crate 内测试。
- **Problem:** 公开 API 面声称「新建空文档即写盘」,未来接入者误用会产生「点新建就落盘空文件」的偏差行为。
- **Fix:** 删除该函数与 `lib.rs:38` re-export,测试改用 `next_path` + `create_new` 自建。
- **If we skip:** API 面与实际产品语义背离。

**12. 命名管道监听无读超时:一个僵死客户端永久瘫痪单实例转发**(`crates/aimio-platform/src/lib.rs:288-346`)
- **What:** `listen_loop` 用阻塞模式(`PIPE_WAIT`)单线程循环,`ConnectNamedPipe`/`ReadFile` 均无超时;测试只覆盖「连上即关」的空连接,不覆盖「连上挂住」。
- **Problem:** 同机任意进程连上管道不写不关 → `ReadFile` 永久阻塞 → 监听线程死锁 → 之后所有第二实例转发重试 500ms 后失败,双击文件再无响应,直到重启,无自愈无诊断。
- **Fix:** 改 overlapped I/O(带 OVERLAPPED + 超时等待),超时 `DisconnectNamedPipe` 重开;或至少给单次读设上限。补「连上挂住」存活测试。
- **If we skip:** 低成本本机 DoS,表现为「外部打开失灵」且不可诊断。

**13. 管道名全机唯一而互斥体会话级 + 监听创建失败静默退出:多会话场景转发永久失灵**(`crates/aimio-platform/src/lib.rs:76,288-305`)
- **What:** 管道 `\\.\pipe\Aimio-single-instance` 在全局命名空间,互斥体是会话级 `Local\`;`CreateNamedPipeW` 失败时 `listen_loop` 直接 `return`,无任何诊断。
- **Problem:** 快速用户切换/RDP 下,会话 B 首实例 acquire 互斥体成功但创建同名管道被会话 A 管道默认 DACL 拒绝 → 监听静默退出 → B 的第二实例只弹「已在运行」,实际无人监听 B 的转发。
- **Fix:** 管道名拼接会话/用户限定,与互斥体 `Local\` 口径对齐;创建失败留诊断。
- **If we skip:** 特定但真实的多会话场景「双击没反应」且不可诊断。

**14. `lenient_enum` 对类型写错不宽容:一个非字符串枚举值报废整份配置**(`crates/aimio-config/src/lenient.rs:18`)
- **What:** lenient 策略自述目标是「手改写错一个枚举值只回退该字段,整份配置不再报废」(`lenient.rs:1-5`),但实现先 `String::deserialize`,JSON 值不是字符串时错误直接向上传播;同模块 `lenient_u8` 先取 `Value` 再解析,对类型错误宽容——两个 helper 行为不一致。
- **Problem:** 手改成 `"theme": 5` → 整份 `Config` 反序列化失败 → boot 改名 `.json.bad`、生效配置回默认,工作区列表/最近文档全部「消失」(有 `.json.bad` 可救,用户不一定会找);对照 `"theme": "midnight"`(字符串未知值)只回退该字段。
- **Fix:** `lenient_enum` 改为先 `serde_json::Value::deserialize`,非字符串回 `Default`(与 `lenient_u8` 同款);补类型错误用例。
- **If we skip:** 手改/损坏的一个类型错误导致全部偏好丢失。

**15. check-secrets 扫描面结构性缺口:`.rs`/`.iss` 不在范围,个人路径模式不含本仓实际盘符**(`scripts/check-secrets:32-35,41`)
- **What:** 扫描扩展名只有 `md sh yml yaml json toml env txt`;个人路径模式只有「C 盘用户目录」与 `/Users` 前缀两种,不含其它盘符泛化(本仓库即在此类盘符下)。
- **Problem:** 密钥硬编码进 Rust 源码、`installer/aimio.iss`、`.ftl` 都不会被拦;`E:\...` 个人绝对路径写进文档不命中(已全树 grep 确认当前无实际泄漏,缺口是结构性的)。
- **Fix:** `SCAN_EXTS` 补 `rs iss`;`PATH_PATTERNS` 增加盘符泛化(如 `[A-Za-z]:[\\/]Warehouse`)。
- **If we skip:** 守卫对最核心的源码载体不设防。

**16. release.yml 的 tag 版本与 exe 版本可失配,失败信息不指向真实原因**(`.github/workflows/release.yml:51-53`;版本源 `installer/aimio.iss:11`)
- **What:** 资产名按 tag 推断,安装包版本由 Inno 从 exe 资源读取(即 `CARGO_PKG_VERSION`);AGENTS 纪律「默认不升版本号」+「发布 = push tag」使两者天然可漂移。
- **Problem:** push `v0.2.0` 而 Cargo 仍 0.1.4 → 产物是 `aimio-0.1.4-setup.exe`,`test -f` 失败,报错只是一句 file not found,不指向「忘了同步版本号」;每次忘升号都挂一次流水线且报错误导。
- **Fix:** 发布步骤前加一步:读 exe 版本资源与 `${GITHUB_REF_NAME#v}` 比对,不一致时 throw 并说明 AGENTS 升号纪律。
- **If we skip:** 每次版本号失配都要人肉排查一次。

**17. 宫格旧 scan-树装配管线成批死代码(约 150 行)+ 注释把维护者引向错误入口**(`crates/aimio-gallery/src/index.rs:148-171,372-378,486`、`workspace_view.rs:23-66`、`sort.rs:3` 注释;`aimio-app/src/gallery/data.rs:6` 注释)
- **What:** 数据层已切换 `DirListing` 懒加载管线;以下 pub 导出全树 grep 确认生产零调用(仅孤岛测试或 re-export 触及):`entries_from`(连测试都无)、`entries_under`/`entries_under_sorted`(整条链,`entries_from_sorted`/`subtree_for` 仅被这条死链内部调用)、`workspace_entries`、`workspace_entries_from_listings`(零引用)、`From<&Entry> for GalleryEntry`。另 `aimio-editor/src/highlight.rs:50-52` `Highlights::sync`(无语言参数版)生产零调用。附带失真:`data.rs:6` 与 `sort.rs:3` 注释仍宣称旧入口是「唯一排序入口」。
- **Problem:** 两套装配管线并存,后续改动容易改到旧孤岛并误以为生效;注释指向错误入口。
- **Fix:** 删除上述导出与孤岛测试,修正两处注释。
- **If we skip:** 死管线与活管线长期并存,误改风险与阅读负担持续存在。

**18. CLI 自描述契约漏 `--paragraph-spacing`:机器可读文档与实际参数面漂移**(`crates/aimio-cli/src/commands/schema/mod.rs:107-118,174-175`)
- **What:** `capabilities`/`schema`/`help` 是脚本消费的唯一机器接口;layout 与 scene 的 options 列表漏列该参数,而 `parse_args`(`commands/mod.rs:150,159`)实际接受、`schema/input.rs:167` 已登记——三处自述源两处漏。
- **Problem:** 按 capabilities 文档编排的下游工具生成的调用缺参数、静默用默认值;两份机器文档互相矛盾。
- **Fix:** COMMAND_DOCS 补该参数,HELP_TEXT 两行同步。
- **If we skip:** 自描述契约继续漂移,下游静默偏差。

**19. 远程图片 `mark_pending` 覆盖 Ready 条目不扣字节,LRU 预算永久虚高**(`crates/aimio-markdown/src/media/image/remote.rs:156-158`)
- **What:** `mark_failed`/`insert_ready_with_budget` 都正确 subtract 旧条目 bytes,唯独 `mark_pending` 直接 insert 丢掉旧 Ready 记账;该转移无测试覆盖。
- **Problem:** URL 已就绪占 5MiB → 变宽升级链路重新 `mark_pending` → `self.bytes` 仍计着 5MiB 而条目已非 Ready → 预算虚高 → 其他在屏图片被提前淘汰、反复重载;每次升级重解码累积一次。
- **Fix:** `mark_pending` 前按同款方式扣减旧条目 bytes;补记账转移测试。
- **If we skip:** 图片缓存抖动(不崩溃不丢数据)。

**20. LayoutCache 块键缺界面语言与代码高亮主题维度:切换后整页混合新旧文案/配色**(`crates/aimio-markdown/src/typeset/cache.rs:53-69,116-125`、`types.rs:115-140`)
- **What:** `BlockCacheKey`/`DisplayKey` 只含 `dark` 布尔,不含语言 id 与高亮主题代次;app 侧只在切文档时 `clear_all`(`reading_base/mod.rs:68`),未见语言切换清缓存。
- **Problem:** 切换界面语言(或同明暗模式换代码主题)→ 已排块(公式失败文案、媒体占位、表格提示等本地化文本)按旧语言/旧配色继续绘制,直到该块因内容变化重排。
- **Fix:** `LayoutEnv` 增加语言 id / 主题代次并入 key,或提供失效 API 供切换时调用;补缓存键维度测试。
- **If we skip:** 切语言后整页混合新旧文案,观感为「切换不生效」。

### Nice to have

| # | 位置 | 问题 → 修复 |
|---|---|---|
| 21 | `aimio-cli/src/envelope.rs:67-73` | 无 `SetConsoleOutputCP`,中文消息在 GBK conhost 乱码(管道消费不受影响)→ Windows 启动设 CP_UTF8,一行 |
| 22 | `aimio-editor/src/source_box.rs:88-137` | `source_backspace/delete/cut_selection` 无 char_boundary 校验(insert 有),当前调用方恒边界 → 三入口补与 insert 同款校验 |
| 23 | `aimio-cli/src/commands/render.rs:85` | 错误消息格式串内嵌大段空格(换行排版残留)→ 删多余空格 |
| 24 | `.github/workflows/ci.yml:18,21`、`release.yml:17,20,22` | 第三方 action 按大版本 tag 引用,tag 可移动(供应链面)→ pin 到 commit SHA |
| 25 | `aimio-gallery/src/sort.rs:81-91` | 排序全量 clone 进 `keyed`(万条约 1ms,当前可接受)→ 未来大目录改 `sort_by_cached_key` |
| 26 | `settings_storage.rs:43,62-70`、`dir_cache.rs`、`gallery/data.rs:208` | 「首帧等待」100ms 上限远超一帧,慢盘/SMB 断连每次固定卡 100ms → 降到 16ms,慢盘收益靠已就位的 waker 回填(取舍已登记,参数越限) |
| 27 | `translate_run.rs:55,71` | 新旧翻译批次共用 `streamed` Arc,取消即重启时旧 worker `fetch_add` 污染新批次计数 → 每批换新 Arc |
| 28 | `editor/commands.rs:158-191` | 选区翻译 CancelToken 线程局部新建无句柄,在途无 UI 反馈,只能等超时 → token 挂 App + 「翻译中」提示 |
| 29 | `settings_provider.rs:122-126`、`settings_editor.rs:133-146,363,480` | 每帧克隆 API key 读环境变量构造 test_target(不落日志,属多余敏感串复制)→ key 获取移进点击分支 |
| 30 | `doc_windows.rs:147-156` | 子窗口打开的文档不进主窗口最近列表(config_file=None 避免并发写是正确取舍)→ remember 请求经队列发回根会话合并写盘 |
| 31 | `translate_window.rs:150-155` | 译文视图常驻 400ms 空转帧(静止阅读 CPU 常醒)→ `running` 或滚动未稳时才挂节拍 |
| 32 | `workspace/files.rs:173-188,100-113` | `move_to`/`duplicate` check-then-write TOCTOU 窗口(单用户极小)→ 留档取舍即可 |
| 33 | `workspace/document.rs:127-135` + `app/files/save.rs:54-86` | 保存时目标被外部删除 → 原路径静默「复活」文件(内容完整,行为意外)→ 非草稿保存前目标不存在改报错 |
| 34 | `workspace/files.rs:244-252` | `valid_component` 未拦 `con`/`nul`/`com1~9` 等保留设备名 → 校验 stem 不在保留名表 |
| 35 | `workspace/path.rs:206-212 vs 249-256` | 两个工作区根匹配入口排序键函数不同(`plain` vs `normalized_path_text`),极端 Unicode 下可能判给不同根 → 统一 key 函数 |
| 36 | `workspace/path.rs:13-19` | `native()` 普遍 `to_string_lossy`,未配对代理文件名路径漂移(需特殊工具构造)→ 留档即可 |
| 37 | `document/export.rs:353-460` | `RichDoc::edit_block`/`replace_block` 生产零调用(约 110 行),内嵌 `shift_range` 与 `sync.rs` 重复 → 删或登记为 CLI 公共面,测试迁 sync 路径 |
| 38 | `typeset/cache.rs:555-560` | LayoutCache 只限条数(4096)不限字节,超大块 × 4096 理论 GB 级 → 参照 ImageCache 64MiB 高水位补字节回收 |
| 39 | `query/caret.rs:278-317` | `move_horizontal` 向右逐字符扫到块尾,5 万字符代码块单键数万次 span 查找 → span 直接定位 |
| 40 | `aimio-update/src/remote_image.rs:401-403` | SSRF 拦截漏 NAT64 `64:ff9b:1::/48`(RFC 8215,需本地 NAT64 网关,概率低)→ 前缀判定补一条 |
| 41 | `aimio-update/src/proxy.rs:51-68` | 自动探测代理只做协议握手不做外网连通验证,坏上游被选中后全功能失败无诊断 → 命中后复用 `test_proxy` 一次 204 验证 |
| 42 | `aimio-update/src/download.rs:179`、`github.rs:236`、`github.rs:64` | `verify_file_sha256`/`is_installer`/`fetch_latest` 三个公开 API 生产零调用 → 删前两个或登记保留理由(fetch_latest 已有 README 声明) |
| 43 | `aimio-update/src/download.rs:32-118` | 下载 HTTP 交互层零测试(status 非 2xx/content-length/重定向/rename 失败清理)→ 复用 remote_image 的 TcpListener mock |
| 44 | `aimio-translate/src/catalog.rs:276-285` | `hosts_match` 的 `rsplit_once(':')` 切坏 IPv6 authority(`[::1]:11434` 永不匹配;models.dev 全是域名,影响小)→ 复用 `url_host` bracket 处理 |

## 缺测试汇总(高风险分支,修复对应发现时一并补)

表格 cell 对象含 `|` 往返(发现 2,零用例);TeX `^` 链深度(3,只有 `{` 链);resolve_link 拒绝矩阵(1,只覆盖另一路);扫描落地唤醒(4)与存储清理后台化(5)接线;Google 免费源解析分支(6,零解析单测);`mark_pending` 记账转移(19);缓存键语言/主题维度(20);IPC「连上挂住」(12);lenient_enum 类型错误(14);原子写 rename 失败后原文件完整的直接失败注入(数据安全核心承诺目前靠代码审查成立)。

## 查过、无问题(负结论,防下轮重复劳动)

- **原子写链**:`write_document` → `write_atomic` 同目录唯一临时名 → fsync → rename 同盘覆盖,失败删 tmp,PermissionDenied 退避重试,启动清扫残片,并发压力测试在位;原文覆盖守卫链完整(仅 Loaded 态可保存、草稿落点占名拒绝、mtime 基线、失败原文件不动,均有测试)。
- **删除/移动误删面**:删除只走回收站(IFileOperation),全仓无 `fs::remove_file` 删原文路径;`move_targets` 排除自身与子孙。
- **保存流程 UI 侧**:外部修改 mtime 守卫、另存补 `.md`、导出拒绝指向原文、未保存三选对话框双路径一致、更新安装前 `any_unsaved` 拦主窗+子窗——全部有回归测试。
- **会话代次失效**:`document_generation`/`units_generation`/`parse_token`/`scan_generation` + 选区翻译内容快照,「旧结果回填新文档」各入口已封死且有测试;通道断开自愈(Disconnected 分支)全覆盖。
- **SSE 解析**(openai.rs):半行、多字节跨缓冲、`[DONE]`/`finish_reason`、心跳、错误透传、2MB/16MB/1MB 三重限长,18 个失败流用例。
- **API key 泄露面**:key 只进 Authorization 头;ureq 3.6 重定向默认不重发 auth(核对过 ureq 源码);错误串只含状态码/服务端 message;明文存 config 有 UI 提示(已知取舍,`settings show` 已脱敏)。
- **更新校验链**:强制 https、强制 sha256(不符删 temp)、content-length 超限先拒绝、rename 原子、版本比较完整 semver 预发布规则(24 用例)。
- **远程图片**:仅 http(s)、`max_redirects(0)` 手动逐跳校验、20MB 双限、原子写、200MB LRU、`validate_public_url` 拦内网/链路本地/CGNAT/6to4/Teredo(有直测)。
- **markdown 深嵌套/panic 面**:mdast→Node `MAX_TREE_DEPTH=256` + 显式栈 drop;TeX `{`/`\left` 链受 `MAX_DEPTH=100`(仅 `^` 链例外,见发现 3);markdown-rs panic 有 catch_unwind + 失败测试;HTML 白名单深度 64、script 内容丢弃、事件属性无消费者;SVG 4MiB/8M px 上限且 href 禁本地探测(有 `win.ini` 用例);GIF 帧越界钳制 + 64MiB/512 帧上限;Mermaid 行驱动状态机 + 迭代 DFS/Kahn(本轮补查,无递归与死循环风险)。
- **编辑事务**:每事务 `check_invariants`(debug)、fuzz 把守、undo 整文档快照双上限(100 步/256MB);多字节按 `len_utf8` 推进,中文索引无错位(有测试)。
- **内存上界**:SSE/JSON/安装包/图片/缓存/缩略(LRU 高低水位)/页面历史(256)全部有界;唯一只增列表已在上轮收口。
- **扫描规模**:symlink/junction 不跟随、深度 64、条目 5 万预算、超限 truncated(均有测试);万文件目录懒加载常态零多余系统调用。

## 结论

- **Verdict:** 工程总体健康——门禁/守卫/测试密度高,原子写与数据安全主干可靠,负结论面广;但 **3 条 Must 应最先修**:发现 1(md 链接防线,安全)与发现 2(表格 `|` 数据损坏)、发现 3(TeX 栈溢出崩溃)都是「文档内容不可信 / 打开即受影响」级,建议先立一个 Q 行收 Must,再按域分批收 Should(每个域内部可合并修)。
- **Lean:** 约 **-330 行、-0 依赖**可删(发现 11 约 8 行、17 约 150 行、37 约 110 行、42 约 60 行,加孤岛测试)。
- **Not checked:** `third_party/cpui` 快照内部(仅经公开 API 使用,补丁清单未复审);markdown `render/highlight` 词法全部、`diagram` 布局细节、`semantic/footnote.rs`;app `richtext` 渲染细节与 `ui/` 纯视觉原语;`aimio-config` 其余模块主体;依赖漏洞扫描未做(Cargo.lock 未过 advisory 库,仅核了 ureq 重定向语义);本轮未重跑测试/门禁(静态审查,证据沿用同日 v0.1.3 发布自验)。

## 更新记录

- 2026-12-30:初稿(全仓健康审计,3 Must / 17 Should / 24 Nice;5 路分区并行 + 二遍独立取证)。
