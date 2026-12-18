# 23-全仓健康审计(ponytail-audit,2026-12-18,Q-161/Q-162 之后)

- 状态:定稿
- 日期:2026-12-18
- 关联:[research/20 上一轮](20-ponytail-audit-2026-12-18.md) · [research/22 cpui 官方优先对齐调研](22-cpui-official-alignment.md) · [roadmap 看板](../roadmap/00-roadmap.md)(发现清单供建 Q 行认领)
- 何时读:接手下一轮修复 / 建 Q 行 / 复查 Q-159~Q-162 新代码与此前未审逻辑层文件时
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。范围:当前 `main`(`f844116`)全仓;
  重点审 Q-159 修复抽验、Q-161 自研 UI 层新增/大改(`inline_text`、`menu_system`、`buttons`/`segmented`/`dialogs`、
  编辑器共享命令 `editor/commands`)、Q-162 顶栏冻结口径,以及此前审计未深读的逻辑层旧文件
  (`aimio-config` / `aimio-update` / `aimio-translate` / `aimio-md`)与图片缓存、预览解析链路。
- 证据:本轮实地运行 `cargo fmt --all -- --check` 通过;Git Bash 跑 `scripts/check-size` 通过
  (1 项本地目录提醒:`briefs` 文件数 66 > 30)、`scripts/check-secrets` 通过(209 文件)。**未重跑**
  `cargo clippy` / `cargo test`(本轮未改代码,沿用 Q-162 验收时的门禁结论);未发真实网络请求、未实测
  SMB 网络盘、未实机操作 UI;发现 1/2/4/6/7/8 为代码审查推导(触发条件见各条),未做运行复现。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读器,Rust 写就,跑在 CPU 渲染
immediate-mode `cpui` 之上。打开 Markdown,提供源码(自研编辑器)/分栏/预览三布局与自研预览渲染管线(含 HTML、
Mermaid、公式、SVG、图片),逐段调用免费源或 OpenAI 兼容模型翻译并做块级缓存,可导出 `.zh.md`。
**本轮假设负载**(同 audit 20):单人单进程、个人库几百~几千篇 `.md`、文档 ≤100k 字符、1-8 个翻译 worker、
本地文件为主但工作区可能含 SMB/UNC/映射网络盘;图片可能来自本地、data URL 或远程 http(s);多编辑器协同
(VS Code 改同一文档)仍是真实工作流。

## Must fix

**1. 同一帧渲染超过 16 张本地图片时缓存整窗反复淘汰重解码(线程风暴 + 永不收敛)**(`crates/aimio-app/src/preview/md_image/cache.rs:95-140,160-222`)
- **是什么:** `ImageCache` 只有 16 条上限;`lookup` 每次命中把 `entry.tick` 更新为当前 tick,未命中则在
  `spawn_load`/`sync_load` 里 `store` 新条目并立即 `enforce_bounds` 按最小 tick 淘汰。
- **问题:** 一帧内按顺序渲染第 17 张图片时,新插入条目的 tick 最大,最小 tick 是**后面还没轮到 lookup 的旧条目**
  (如 `image2`),于是它先被淘汰;循环走到 `image2` 时又 Miss、再插入、再淘汰 `image3`……整帧形成瀑布式淘汰。
  17 张图时每帧结束缓存又回到"缺第一张"的状态,下一帧被任一解码线程 `waker.wake()` 后,17 张全部重新
  `spawn_load`/同步解码,永不收敛。`sync_load` 的 SVG/data URL 同样每帧重解。触发场景:一帧可见超过 16 张
  本地 PNG/JPEG/WebP/GIF(例如含 17 张截图的 README 预览)或 17 个本地 SVG/内嵌图。
- **修法:** 淘汰时跳过"本次渲染 pass 已访问/插入"的条目(给 `lookup`/`store` 传 pass 代号或在帧边界统一裁剪),
  或至少保证刚插入条目不会被同帧后续插入驱逐;同时把 16 条/16MiB 预算在测试里用一屏 >16 张图的场景锁定。
  补一条测试:同帧 N=17 张图跨两帧渲染,断言后台加载调用次数不逐帧增长、缓存稳定命中。
- **不修会怎样:** 含十几张图片的文档预览持续占满解码槽与 CPU,图片反复闪占位、线程不断积累,整机卡顿。

**2. 远程图片 `oversized` 只有单槽:两张超 16MiB 图可见时 UI 线程每帧互相置换并同步全量重解码**(`crates/aimio-app/src/preview/md_image/remote.rs:110-118,182-201,202-252,294-307`)
- **是什么:** 解码后字节数超过 16MiB 的远程图不进 `entries`,只放进 `oversized: Option<(url, px, content)>` 单槽;
  `render` 只有当前 url 命中 `oversized` 时才提前返回,否则若 `entries` 里没有该 url 就从磁盘缓存读字节并
  在**当前渲染线程**同步 `decode_bytes_scaled_raw` 后 `insert_ready`,再次覆盖 `oversized`。
- **问题:** 一段可见窗口里同时有两张超预算远程图(如两张 1600×4000 长截图 ≈24MiB,或两个长 GIF 动画总帧
  字节 >16MiB)时:渲染 A 把 `oversized` 设为 A,接着渲染 B 发现不是自己 → 同步解码 B 并覆盖单槽;下一帧 A
  再次被同步解码覆盖……两图每帧各做一次全量解码 + 1 次读盘,UI 卡死。两张图都命中磁盘缓存,不涉及网络也会触发。
- **修法:** 让超预算条目按 URL 保有独立归属(如 `oversized: HashMap<url, ...>` 加总预算/LRU,或把超预算条目
  纳入 `entries` 并只对该 URL 记账),不要让第二个大图把第一个大图的记录挤掉;补两张超预算远程图同帧渲染的回归测试。
- **不修会怎样:** 同时出现两张超预算图的文档滚动到该处时每帧 CPU/内存尖峰,页面几乎不可交互。

**3. Windows 路径大小写写法不同 → 改名/移动/删除不更新当前文档状态,保存会写回旧路径复活文件**(`crates/aimio-app/src/shell/menu.rs:243-251`、`crates/aimio-app/src/files/file_ops.rs:252-320,323-353`、`crates/aimio-app/src/workspace/mod.rs:103-111`)
- **是什么:** `map_path` 用 `Path::strip_prefix`、`drop_path_prefix` 用 `==`/`starts_with`,在 Windows 上仍是
  **大小写敏感**比较;而 `absolute()` 对已经是绝对路径的输入直接返回原样(不 `canonicalize`),命令行/文件关联
  可以带着 `c:\docs\note.md` 这种与磁盘 `C:\Docs\note.md` 不同的大小写进入 `document_path`。
- **问题:** 工作区扫描树/对话框路径是磁盘实际大小写;当前文档路径是命令行的另一写法时,在侧栏把 `C:\Docs\note.md`
  改名为 `memo.md`:磁盘改名成功,但 `rewrite_path_prefix` 的 `map_path` 匹配失败 → `document_path`、`cache_file`、
  `image_base`、`Document.name`、recent 全部保留旧写法;随后 Ctrl+S 走 `save_target()` 写 `c:\docs\note.md`
  (改名后的旧路径),重新造出一个旧文件;移动/删除同理,删除后文档若仍有脏改动也会被保存复活,译文缓存也留在旧键。
- **修法:** Windows 上做分量级大小写不敏感前缀映射/删除(去 `\\?\` + ASCII 折叠,复用或抽公共 helper 于
  `workspace` / `gallery/data.rs::same_spelling`),或在打开文档时把已存在路径规范化统一写法;补混合大小写
  改名/移动/删除测试。
- **不修会怎样:** 用户改名/删除文档后文件"复活"或改名后的新文件没被保存,译文缓存错位,静默丢改动。

**4. 工作区扫描递归无深度上限:极深目录树能在 2MiB 后台线程栈溢出直接杀死进程**(`crates/aimio-app/src/workspace/mod.rs:193-248`、`crates/aimio-app/src/workspace/sidebar/mod.rs:68-89`)
- **是什么:** `scan` → `read_dir` 按目录层级递归,预算 `SCAN_MAX_ENTRIES = 50_000` 只限总条目数,不限深度;
  后台重扫线程由 `std::thread::spawn` 创建(默认 2MiB 栈)。
- **问题:** 一个嵌套数千层的目录树(解压产物/脚本生成,`\\?\` 长路径在 Windows 允许,5 万预算内可到数千~上万层)
  会让 `read_dir` 递归耗尽线程栈;Rust 栈溢出不是 panic,进程直接 abort,`catch_unwind`/兜底都拦不住。即便扫描
  侥幸通过,`Entry` 的递归 Drop、`filter_entries`、侧栏模型递归在更深的树上同样会溢出。
- **修法:** 在扫描入口加深度上限(如 64/128,与 HTML 解析器 `MAX_HTML_DEPTH` 同思路),超过即不再下探并把
  `truncated` 置真(或改显式栈迭代构树);补深目录树测试锁定递归上限。
- **不修会怎样:** 工作区里出现一个极深目录(无需用户点击展开)即整进程闪退。

**5. 可选富文本段落的 Ctrl+A 在没有既有选区时什么都不做**(`crates/aimio-app/src/preview/inline_text/state.rs:198-213`)
- **是什么:** `interact` 的 `select_all` 分支写成 `if let Some(sel) = cell.borrow_mut().as_mut() && (sel.owner == id || inside)`,
  只有全局 `SELECTION` 已经是 `Some` 时才写入 0..len。
- **问题:** 打开预览后不先点击/拖选任何段落,直接按 Ctrl+A:`SELECTION` 为 `None` → 分支不进入、无选区、无重绘,
  接着 Ctrl+C 也无内容可复制。现有测试 `double_click_selects_word_and_ctrl_a_selects_all` 先双击建立了选区,
  掩盖了这条路径。三击有独立分支,不受影响。
- **修法:** `select_all` 在 `None` 且 `inside` 时也创建 `Selection { owner:id, anchor:0, focus:layout.text.len(),
  dragging:false, hash, rect, len }`;补"未点击直接 Ctrl+A → Ctrl+C 复制全文"的测试。
- **不修会怎样:** 文档说明的"Ctrl+A 全选"在正常打开后首次按键失效,只能先点一下正文。

## Should fix

**6. 首帧同步规范化配置路径:映射网络盘/慢盘上的工作区或 recent 会让启动冻结**(`crates/aimio-app/src/workspace/mod.rs:121-189`、`crates/aimio-app/src/boot.rs:214-225,283-288`)
- **是什么:** `apply_startup` 首帧同步调 `normalize_and_save` → `normalize_config_paths`,对每个非 `\\` 开头的
  工作区与 recent(最多 50 条)分别做 `absolute(native(...))` + `std::fs::canonicalize`。
- **问题:** 只有字面 `\\` 开头的 UNC 被跳过;映射网络盘(`Z:\docs`)、离线外置盘或 `//server/share` 正斜杠 UNC
  仍逐条同步 `canonicalize`。离线 SMB 每次可阻塞数秒,工作区 + recent 几十条叠加,窗口首帧长时间白屏/无响应;
  备注里已假设工作区可能是网络路径,这是该负载下的真实启动路径。
- **修法:** 首帧不做阻塞式 `canonicalize`:把规范化挪到后台线程(结果落地再写回配置),或对非本地固定盘/recent
  只做纯字符串去重;至少对映射盘与 `//` 前缀同样跳过文件系统调用;补"网络路径不在 UI 首帧 canonicalize"的
  行为测试(注入/可测判定)。
- **不修会怎样:** 工作区或最近文档在网络盘时,应用启动卡住数秒到数十秒,系统可能标记"未响应"。

**7. 进入宫格/扫描代次变化时 `dir_tasks` 在 UI 线程逐文件 `metadata`(≤128+ 次)**(`crates/aimio-app/src/gallery/thumb/prefetch.rs:89-107,172-204`、`crates/aimio-app/src/app.rs:531-532`)
- **是什么:** `App::ui` 每帧调 `rebuild::poll_rebuild` → `prefetch::poll`;`tasks_changed` 时 UI 线程同步执行
  `dir_tasks`,对根文档与文件夹前纸逐个 `std::fs::metadata(&path)` 估算字节预算(最多 `MAX_DOCS = 128` 条,
  加前纸可到 256 次)。
- **问题:** 本地 SSD 只在小目录感知不到;工作区是 SMB/NAS 时进目录那帧要串行发上百次 stat,单次 20~100ms
  RTT 即冻结 2~6 秒。审计 20·5 只把周期性 mtime 校验与清理移到了后台,任务表构建这一处仍留在 UI 线程。
- **修法:** `dir_tasks` 去掉文件系统调用:按固定最坏估算(`PREFIX_BYTES * 2 + DOC_FIXED_BYTES`)计预算,或让扫描
  阶段把文件大小带进 `Entry`/任务表;预算计算若必须真实大小则在后台线程完成。
- **不修会怎样:** 网络盘用户每次进宫格/切目录/重扫后 UI 卡一下,取消或切走也卡在渲染帧里。

**8. Mermaid 流程图没有节点数上限:64KiB 纯节点图可绕过 500 边上限生成上万节点**(`crates/aimio-app/src/preview/mermaid/parse/flow.rs:124-157,214-246`、`crates/aimio-app/src/preview/mermaid/parse/mod.rs:22-26`)
- **是什么:** `MAX_NODES = 300` 只在 class/state/er 解析里检查;flowchart 只有 `MAX_EDGES = 500`,且每处理一条
  语句才查边数;`FlowBuilder::node` 新建节点无任何上限。
- **问题:** 64KiB 的 `flowchart TD` + 约 1 万条互不相同的 `n0001; n0002; …`(或 `a & b & c` 列表)没有边,
  `TooManyEdges` 永不触发;随后 `layout_flow` 在 UI 线程对 1 万节点排布并量测文字,首次渲染消耗大量 CPU/内存。
- **修法:** `FlowBuilder` 加 `MAX_NODES` 上限(超过返回 `MermaidError::TooManyNodes`),并补"无边大量节点"测试。
- **不修会怎样:** 文档里一个 64KiB 的生成/异常 mermaid 块可让预览长时间卡顿。

**9. 两个内容相同的段落会同时显示同一个选区高亮**(`crates/aimio-app/src/preview/inline_text/state.rs:31-41,82-84`、`crates/aimio-app/src/preview/inline_text/mod.rs:285-295`)
- **是什么:** `state::visible(hash, len)` 只比 `sel.hash == hash && hash == hash_text(layout.text, size)`;段落身份
  只在 `interact` 的复制/拖选分支里用 `owner == id` 校验,绘制可见性没带 owner。
- **问题:** 文档里有两段完全相同的文字且字号相同(例如重复的提示段/模板段),在第一段选中文字后,第二段用同
  哈希也算"可见选区",两段同时出现高亮带;复制仍正确、高亮却错位。
- **修法:** 可见性判定带上当前段落身份(在 canvas 创建后以 `body.id()` 或调用方传入的稳定段落 ID 比较
  `sel.owner == id`),不要只用文本哈希;补重复段落测试。
- **不修会怎样:** 含重复句子的文档选区看起来多选了一份,误导用户。

**10. 上述高风险路径缺少失败即红的回归测试**(`crates/aimio-app/src/preview/md_image/remote.rs:479-561`、`crates/aimio-app/src/preview/inline_text/tests.rs:272-293`、`crates/aimio-app/src/files/file_ops.rs:415-446`、`crates/aimio-app/src/gallery/thumb/prefetch.rs:347-438`)
- **是什么/问题:** 现有测试都走快乐路径:远程图升级只放 1 张;inline_text 的 Ctrl+A 测试先双击建立选区;
  文件操作测试全部同大小写;prefetch 用本机临时目录不注入延迟;`ImageCache` 测试最多只验证 16 条 LRU,没有
  "同帧 >16 张"场景。
- **修法:** 修 1/2/3/5/7/9 时各补一条当前会失败的测试(17 张同帧图加载次数稳定、两张超预算远程图不反复解码、
  混合大小写路径改名后跟随当前文档、未点击直接 Ctrl+A、UI 线程任务表不 stat、重复段落不重复高亮)。
- **不修会怎样:** 这些缓存/状态不变量只能靠人眼守,后续 Q-161/Q-162 一类重构很容易再次踩中。

## Nice to have

**11. 远程图重定向解析不支持仅 `?query` / `#fragment` 的相对 Location**(`crates/aimio-update/src/remote_image.rs:231-253`)
- **是什么/问题:** `resolve_url` 只处理 `//host`、`/path` 和普通相对路径;收到 `Location: ?token=1` 时会算成
  `origin + dir + "?token=1"`(丢掉原文件名),`Location: #x` 同样拼错,合法重定向被当成错误 URL。
- **修法:** `location.starts_with('?')` 时保留 base 路径去掉旧 query 后拼接;`#` 直接视为 base(或忽略 fragment)。
- **不修会怎样:** 使用查询串做鉴权跳转的图片 CDN 无法加载;极少数站点可见。

**12. 右键菜单的撤销/重做不触发光标滚入视口**(`crates/aimio-app/src/editor/commands.rs:102-103`、`crates/aimio-app/src/editor/model.rs:332-354`、`crates/aimio-app/src/editor/view/input.rs:352-354`)
- **是什么/问题:** 键盘路径 `handle_input` 在 `(rev, cursor)` 变化后置 `follow = true`;右键菜单直接调
  `run_editor_command` → `EditorState::undo/redo`,二者只 `bump()` 不置 `follow`,大段编辑后从菜单撤销可能把
  光标移回长文上方但视口不滚动。
- **修法:** `undo()` / `redo()` / 共享命令层执行后置 `source_editor.follow = true`。
- **不修会怎样:** 菜单撤销后光标在屏幕外继续输入不可见。

**13. Lean:删除未使用的菜单勾选列与只写不读的 `deferred` 记账**(`crates/aimio-app/src/ui/menu_system.rs:152-157,311-316,332-334,463-491`、`crates/aimio-app/src/ui/menu_row.rs:23,108`、`crates/aimio-app/src/preview/md_image/remote.rs:52,156-165,474-475`)
- **是什么/问题:** `Item::checked`/`any_check`/勾选列只在 `menu_system_tests` 里使用,生产菜单没有任何 checked
  项(注释也写了"当前应用菜单未使用");`RemoteImages::deferred` 只被 `admit_download` 写入、`clear` 清空,没有
  任何读取方驱动重试(重试实际靠"仍无 entry → 下帧再渲染"),属于只写不读的状态。
- **修法:** 直接删除这两块(连同对应测试断言);等真的出现多选/勾选菜单项再加回。预计 -~35 行、-0 依赖。
- **不修会怎样:** 继续增加读者要维护的死状态与测试噪声。

## 验证过没有问题的方面(摘要)

- **Q-159 修复抽验**:`Node::from_mdast` 的深度折叠已转为显式栈 `drop_mdast_iteratively`;编辑 follow 在
  layout 未重建时保留;每帧开头的 `source_editor.focused = false` 与写命令 `readonly/running` 门控在位;
  单实例空连接不再终止监听;空目录卡片缓存帧间保留;远程图升级有英文/中文测试覆盖。
- **Q-161 新增 UI 层**:`segmented` 的 pointer/keyboard/disabled 行为与 `buttons` 禁用态有 Harness 测试;
  `menu_system` 的遮罩/键盘/禁用与测试通过静态审查;`dialogs` 走 `rfd` + 线程 + `mpsc` 且 mock 注入没有真实
  系统窗泄漏;`more_menu` 分栏/源码冻结分段测试齐全。
- **逻辑层**:`aimio-config` 原子写使用 pid+序号唯一临时名并 fsync/清理残片,版本迁移/范围钳制/坏文件改名保护
  完整;`aimio-update::download` 有体积上限/取消/摘要校验,`remote_image` 有 SSRF 地址校验与重定向逐跳校验;
  `aimio-translate::cache` 作用域/prune/原子落盘与 `OrderedCommitter` 顺序提交逻辑正确;`aimio-md` 公开 API
  偏移/转义/大纲与引用索引单测齐全。

Verdict: 仓库整体仍健康(编译格式与体量/密钥门禁干净、Q-159 修复真实落地、Q-161/Q-162 主体门控与测试到位),
但本轮抓到 5 个 Must fix:图片缓存两处会在真实文档下反复解码/卡死 UI(同帧 >16 张本地图、两张超预算远程图)、
Windows 路径大小写导致改名/删除后保存复活旧文件(数据风险)、工作区扫描深度溢出可杀进程、可选文本 Ctrl+A
首次按键无效。先修 1-5(尤其 1/2/3),再修 6-10;11-13 随批次收。
Lean: -~35 行, -0 依赖可能(删菜单未用勾选列与远程图只写不读的 deferred 记账)。

Not checked: `third_party/cpui/` 未逐文件重读(仅 grep 确认 `request_close` 不回调 `close_requested`、cpui 快照
0 补丁的验收结论沿用 Q-160);`preview/mermaid/layout` 与 `mermaid/flow/*` 的几何/路由算法未逐行推导(只核了
解析上限缺口);`preview/math/tex` 余下命令表、`preview/highlight` 语言词法表、`preview/svg` 渲染细节、`ui/`
图标/logo 绘制细节未逐行;`examples/*` 与 `xtask/*` 未审;`.ftl` 文案与语言切换显示未审;未实机运行、
未实测网络盘与真实远程服务器、未跑 `cargo test`/`clippy`(见文首证据说明)。

## 更新记录

- 2026-12-18:初稿(全仓深审新代码 + Q-159~Q-162 抽验 + 逻辑层旧文件;发现清单供建 Q 行认领)。
- 2026-12-18:Q-163 修复全部 13 项并补回归测试(见 roadmap Q-163 / CHANGELOG);原结论冻结不改。
- 2026-12-18:所有者验收通过，重建安装版 `dist/aimio-md-0.1.0-setup.exe`（0.1.0 未升）；随后补做全仓死代码/重复代码/复杂度静态检查，发现项登记 roadmap §3.1「代码卫生」backlog。
