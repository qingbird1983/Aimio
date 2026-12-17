# 18-全仓健康审计(ponytail-audit,2026-12-17,Phase-8 侧栏/预览精修期间)

- 状态:定稿
- 日期:2026-12-17
- 关联:[research/16 上一轮审计](16-ponytail-audit-2026-12-16.md) · [research/15](15-ponytail-audit-2026-12-16.md) · 看板 backlog(发现清单供建 Q 行认领)
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。范围:当前 `main`(f9b374a)全仓。
  四路并行深审:① `aimio-translate` 全量(17 文件,含消费方接线核对);② `aimio-config` + `aimio-update` + `aimio-i18n`
  全量(21 文件);③ `aimio-md` 解析器 + 入口薄壳 + xtask;④ `aimio-app` 数据主线(保存/删除/后台线程接线/缓存落盘,
  预览渲染栈细节不在本轮)。首要任务是验证 Q-143(audit 16 修复)的落地质量与实机验收后的新代码(Q-144~Q-151)。
- 证据:`cargo fmt --check`、`clippy --workspace --all-targets -D warnings`、`cargo test --workspace --locked`
  (约 470+ 测试全绿)、`scripts/check-size`(2 项本地目录提醒:briefs/tmp 文件数)、`scripts/check-secrets` 全部通过。
  未发真实网络请求;未实测网络盘场景;未做实机 UI 验收。

What this repo does(本仓做什么): Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读器,Rust 编写,跑在 CPU 渲染的
immediate-mode `cpui` 之上。打开 Markdown 文件,提供源码/分栏/预览三布局与自研渲染管线(高亮/TeX/Mermaid/SVG/GIF/
HTML 子集/表格),逐段调用免费网页源或 OpenAI 兼容模型翻译,按文档+引擎 scope 存 SHA-256 块级缓存,可导出 `.zh.md`。
**本轮假设负载**(同 15/16 号):单人单进程(命名互斥单实例)、个人库几百~几千个 `.md`、文档 ≤100k 字符、
1-8 个翻译 worker 线程、本地文件为主但工作区/最近列表可能含 SMB/UNC 网络路径;用户常用其他编辑器(VS Code 等)
协同编辑同一文档是真实工作流。

## 上轮(audit 16)修复验证结论

**抽验 8 点全部真实落地**:缩略图 remote 会话内存双封顶(`MAX_DOCS=128`/`12MB`,state.rs:24-26,239)、转场接棒
`pending_handoff` 槽(transition.rs:128-349)、导出拒覆盖原文(translate_export.rs:108)、翻译 worker `catch_unwind`
(translate_run.rs:139)、远程图片下载并发上限 `REMOTE_IMAGE_MAX_INFLIGHT=4`(remote.rs:26,136 + 回归测试)、
下载资产名拒绝路径分隔符(download.rs:45-49,注释声明"审计 16 备忘")、`http_status_as_error(false)` 两处
(github.rs:178,191)、SSRF 保留段注释(NAT64/6to4/Teredo,remote_image.rs:338)。roadmap Q-143 行记录"20 项 + 备忘全修、
所有者实机验收、新增回归测试 16 个"。本轮四路深审未发现 16 号已修问题的复发;16 号遗留的 layout.rs 偶发 flake
本轮全量跑未复现(见发现 15 备注)。

## Must fix

**1. 深嵌套文档直接栈溢出杀死整个进程,catch_unwind 兜不住**(`crates/aimio-md/src/node.rs:152`、`node.rs:143`、`src/outline.rs:24`;调用侧 `crates/aimio-app/src/translate/mod.rs:139`、`gallery/thumb/prefetch.rs:235`)
- **What:** 解析管线自家代码(from_mdast、split_highlights、outline collect、递归 drop)全是无深度上限的递归下降。
- **Problem:** 实测(探针测试已复现并清理):blockquote `> ` 重复约 1500-2000 层(4KB 文件)→ `STATUS_STACK_OVERFLOW`
  (0xc00000fd),**进程直接死**——栈溢出不是 panic,`lib.rs` 的 catch_unwind 与 worker 兜底都拦不住。嵌套列表 1000 层
  同样崩;markdown-rs `to_mdast` 本身 2MiB 线程 5 万层都稳,**瓶颈在 aimio-md 自家递归**(连 mdast 的递归 drop 也会溢出)。
  宫格扫描在 2MiB 后台线程解析任意磁盘文档前缀 64KiB(`thumb/state.rs:401`),网页复制或生成的怪文件落入打开目录即触发,
  无保存无提示。`Cargo.toml` 注释声称"catch_unwind 兜底解析 panic"——该承诺对这类崩溃不成立。
- **Fix:** `Node::from_mdast` 加 `depth` 参数,超阈值(如 256)把子树折叠为保留 `range` 的 `Other` 叶子(翻译侧
  `unit.rs` 已把 Other 当原文保留,渲染侧 `md_view.rs` 有通配臂,两侧承接得住);树深有界后递归 drop 同步安全。
- **If skipped:** 几 KB 的文档可一键崩掉整个 GUI 应用,"panic 有兜底"的架构声明形同虚设。

**2. 删除当前文档不做未保存检查,未保存的编辑静默清空**(`crates/aimio-app/src/files/file_ops.rs:212-228`、`shell/prompts.rs:124`、`workspace/document.rs:213-255`)
- **What:** 删除链路:确认框 → `perform_delete` → `trash::delete` → `drop_path_prefix` → `clear_document`。
- **Problem:** 确认框只显示文件名与回收站说明,全程无 dirty 检查。编辑 2 小时未保存 → 侧栏删除该文档并确认 →
  磁盘旧版进回收站,`editor`/`saved_text` 全部清空——**未保存内容不在回收站里,无处可寻**。对比切换文档走
  `open_document` 的 unsaved 三选确认,删除绕过了它;目录删除(可能几十个文档)也只有一句通用描述。
- **Fix:** `perform_delete` 开头检查 `document_path` 命中待删路径且 `dirty`:复用现有 unsaved 三选框
  (`UnsavedProceed` 加 `Delete(PathBuf)` 落点),或最小增量——dirty 时在确认描述追加"当前文档有未保存改动,将一并丢失"。
- **If skipped:** 主力工作流(编辑中顺手清理文件)一次误删把整段未保存劳动清零。

**3. 保存无外部修改检测,外部编辑器的内容被静默覆盖**(`crates/aimio-app/src/files/save.rs:48-67`)
- **What:** Ctrl+S 直接 `write_document`;`saved_text` 是载入时的内存基线,载入后从不与磁盘对账(已 grep 确认
  files/ 目录无任何 `fs::metadata` 调用)。
- **Problem:** 打开 doc.md → 切到 VS Code 修改并保存 → 回来按 Ctrl+S → 无警告无备份直接覆盖,VS Code 的修改丢失。
  多编辑器协同是真实工作流,VS Code/Notepad++ 级别的编辑器都有 mtime 检测;`dirty` 判定同时与磁盘失真。
- **Fix:** `App` 记录 `loaded_mtime`(载入/另存成功时),`save()` 写盘前比对 `fs::metadata`,不一致时拒绝写入并提示
  "文件已在磁盘上被修改"(复用 message 通道,同 save_as 覆盖守卫模式)。
- **If skipped:** 用户以为"保存"是安全的,实际丢的是别处刚写的内容。

## Should fix

**4. 选区翻译落地只校验长度,等长编辑后译文插进错误位置**(`crates/aimio-app/src/editor/editor_commands.rs:127-171`)
- **What:** 过时防护:发起时记录 `(tail, content_len)`,落地时 `if self.editor.len() != content_len { return; }`。
- **Problem:** 等待翻译的几秒里删一个字符又在别处加一个字符 → 长度恢复相等 → 守卫通过 → 译文按旧 `tail` 偏移
  `insert_str` 插进无关位置;用户不注意直接 Ctrl+S 就把错乱内容写进原文。现有测试只覆盖变长场景。网络请求可达数秒,窗口不小。
- **Fix:** 发起时克隆一份 `editor` 快照,落地时整体比较不等即丢弃;`content_len` 字段换成快照。
- **If skipped:** 小概率但后果是原文被静默插坏——错误代价最高的那类边界。

**5. SSE 见到 `finish_reason` 后不收尾,不关流的网关把完整译文挂死 120 秒后丢弃**(`crates/aimio-translate/src/openai.rs:346-359`)
- **What:** 解析到 `finish_reason` 或 `[DONE]` 后只置 `saw_end`,循环继续等 EOF(已复核源码)。
- **Problem:** 部分 OpenAI 兼容网关发完最后帧后既不发 `[DONE]` 也不关 chunked 流(实现不完整的服务端并不罕见)→
  `fill_buf` 阻塞到 120s 超时 → 整段进 failures,**已生成的译文全部丢弃**,重试再等 120 秒。标准服务器不受影响,
  所以现有测试测不出。
- **Fix:** `if finished { saw_end = true; break; }` 一行;`saw_end` 语义不变。
- **If skipped:** 偶发网关上"译文出来了却又报失败",每次重试固定浪费 120 秒。

**6. 「清除译文缓存」清不掉 legacy 缓存,旧译文每次重开文档复活**(`crates/aimio-translate/src/view.rs:282-293`、`crates/aimio-app/src/translate/translate_export.rs:65-148`)
- **What:** `load_cache` 在新位置为空时回读文档目录的 legacy `<doc>.zh.cache.json`;而清除逻辑只在 cache 目录
  **不存在**的分支才删 legacy 文件(已复核两处源码)。
- **Problem:** 文档目录有旧版缓存 → 打开显示旧译文 → 点「清除译文缓存」→ 只删 `cache/translation/`,界面回未译 →
  重开文档 → legacy 命中,**全部旧译文复活**;复活后翻译几段,`save_cache` 把 legacy 条目写进新位置,"清除"从此永远不彻底。
- **Fix:** 清除的 cache-dir 分支同样删当前文档的 legacy 文件(把 `None` 分支已有那段提为两分支共用,一行调用)。
- **If skipped:** 凡有 legacy 文件的文档,"清缓存"名不副实。

**7. 手改配置写错一个枚举值 = 整份配置报废换默认,API key「消失」且无恢复指引**(`crates/aimio-config/src/lib.rs:426-435`、`crates/aimio-app/src/boot.rs:118-130`)
- **What:** 数值字段越界有 clamp,但 `theme`/`startup`/`ProviderKind` 等枚举与类型字段没有兜底,任何一个非法都让
  `from_value` 整体失败 → 配置改名 `.json.bad` → 全新默认配置启动。
- **Problem:** 手改 `"theme": "Dark"`(大写)或 `"rail_opacity": 300`(u8 溢出)→ 用户此后操作把默认配置写盘,
  API key/工作区/最近文档"消失"(实际在 .bad 里),提示没有 .bad 路径与恢复指引。与 clamp 系字段的宽容行为明显不一致;
  `LocaleChoice` 已有"未知值回默认"先例可循。另:version 非数字的报错文案是"读到 0"。
- **Fix:** 枚举字段照 `LocaleChoice` 先例加宽容反序列化;boot 错误提示补上 `.json.bad` 实际路径与恢复指引。
- **If skipped:** 一次手改笔误让用户以为配置全丢,需人工改文件名恢复。

**8. 远程图片坏缓存永不重试,图片永久显示失败**(`crates/aimio-update/src/remote_image.rs:139-145`、`crates/aimio-app/src/preview/md_image/remote.rs:176-181`)
- **What:** 缓存命中只看大小不验内容;app 端解码失败只标 `Entry::Failed`,不删坏文件。
- **Problem:** 缓存文件一旦损坏(杀软隔离恢复、断电残文件——`write_stream` 无 fsync 就 rename)→ 该 URL 每个会话
  命中坏缓存 → 解码失败 → Failed,**永远不重下**,直到 30 天 prune 或 LRU 淘汰。
- **Fix:** decode 失败分支加一行 `remove_file`(NotFound 忽略),下次渲染自然重下。
- **If skipped:** 一张图永久失败占位,用户无法自愈。

**9. 设置页五种探测共用单通道,目录更新结果静默丢失**(`crates/aimio-app/src/settings/settings_probe.rs:48-61,110-132,190-199`)
- **What:** 测试连接/拉模型/免费源测试/模型测试/models.dev 更新全部挤在 `probe_rx` 一个槽,spawn 无条件覆盖。
- **Problem:** 点「更新目录」(网络慢)期间点任意「测试连接」→ rx 被覆盖,catalog 结果发进已 drop 的旧通道 →
  **目录更新静默失败**,`catalog_loading` 卡到另一探测结束才复位,期间按钮错误禁用。反向顺序同样互踩。
  对比 parse/scan/rebuild 都有在途守卫,唯独 probe 没有。
- **Fix:** 目录更新独立通道分开收割;或最小改动——`probe_rx.is_some()` 时提示"有探测进行中"并拒绝覆盖。
- **If skipped:** "点了没反应/永远转圈",只能重启或碰运气;目录陈旧导致新模型选不到。

**10. SOCKS5 端口探测不检查认证方法,自动检测可产出必然失败的代理**(`crates/aimio-update/src/proxy.rs:201-213`)
- **What:** `probe_socks5` 只判 `reply[0] == 0x05`,不查 `reply[1]`(认证方法)。
- **Problem:** 要求用户名密码的 SOCKS5 回 `[05, 0xFF]`(无可接受方法)→ 探测判"可用" → 设置页展示为检测到的代理,
  实际握手即失败——与审计 16·12"显示有效、实际全断"同构。HTTP 侧无此问题(407 不在白名单)。
- **Fix:** `reply[0] == 0x05 && reply[1] == 0x00` 一行,补一个 `[05,0xFF]` mock 测试。
- **If skipped:** 自动检测把不可用代理当成果,用户选"自动"后断网。

**11. 读取失败的文档无法通过再次点击重试**(`crates/aimio-app/src/workspace/document.rs:95-98`)
- **What:** 相同路径短路 `if self.document_path == Some(path) { return; }`,不看 `Document` 状态。
- **Problem:** 文档暂时被占用(或网络盘瞬断)进入 `Failed` → 解除占用后再点同一文件 → 命中短路直接 return,
  界面永远失败态,必须先点别的文档再点回来。
- **Fix:** 短路条件加 `matches!(self.document, Document::Loaded { .. })`,Failed 时放行重载。
- **If skipped:** 偶发占用让用户以为文件坏了,没有"重试"入口。

**12. 宫格页稳态每秒一次全量后台重建,网络盘工作区持续 IO**(`crates/aimio-app/src/gallery/rebuild.rs:18,28-76`)
- **What:** 卡片缓存 1 秒过期 → 后台线程对每个文件夹卡递归 walk(不看目录是否真有变化,无 mtime/代次短路)。
- **Problem:** 停在宫格页 = 每秒 spawn 一个线程 + 每文件夹卡一轮 `read_dir` 递归。本地 SSD 无感;网络盘/NAS 上
  每轮多次 RTT,**每秒重复**的持续后台 IO 与电量消耗。`rebuild_cards_offline` 还对每卡做 `t!` 格式化,多数不变,纯浪费。
- **Fix:** 重建加短路键——`(scan_epoch, 目录集合, 各文件夹首文档 mtime)` 未变则只续期不 spawn;或无变化时指数退避
  (1s→4s→16s 封顶)。
- **If skipped:** 网络盘用户开着宫格页就是每秒一轮可感知 IO。

**13. Google 免费源逐段串行 HTTP:大表格每单元格一次请求,中途失败丢全部已完成结果**(`crates/aimio-translate/src/free/google.rs:77-85`、`free/markup.rs:168-192`)
- **What:** 免费源无批处理(微软源有 32 条/批,Google 的 dict 协议逐条);整张表是一个翻译单元,每 cell 一个 segment。
- **Problem:** 100 行 × 3 列表格 ≈ 200-300 次串行请求 ≈ 1-2 分钟,期间进度停在 0/1 无流式反馈;任一条 429 →
  `?` 传播 → **整段失败,已完成请求全部作废**。匿名接口限流并不罕见。
- **Fix:** 优先止损错误路径——循环攒失败到段结束再整体报错,避免"差最后一条全白等"(批量化取决于匿名接口能力,不凭空加)。
- **If skipped:** 免费源翻译表格类文档是"卡一分钟然后可能全失败"。

**14. 高风险路径缺失败测试簇:坏配置保护闸、SSE 跨块、删除×dirty、save 失败**(`crates/aimio-app/src/boot.rs:115-131`、`crates/aimio-translate/src/openai.rs:302-345`、`aimio-app/src/files/save.rs`)
- **What:** ① `.json.bad` 改名 + rename 失败禁写(防默认配置盖 key)零测试;② SSE"多字节字符被 fill_buf 边界切开"
  与"data 行中间 EOF"无测试(现有只测完整行后 EOF);③ 发现 2 的删除×dirty UI 流程零覆盖;④ save() 写盘失败时
  dirty 必须保持 true 的不变量无测试;⑤ `batches` 单条超限(见发现 16)无测试。
- **Problem:** 这些是防数据丢失/防静默错乱的核心不变量,重构破坏不会有测试失败。
- **Fix:** 修复对应发现时各补一条:坏文件 → `.json.bad` 存在断言;逐字节 split reader 喂 SSE;dirty+删除 Harness 用例;
  坏路径 save 直测;单条超限分批用例。
- **If skipped:** 数据保护路径靠人眼守,回归无警报。

**15. node.rs 四处注释与事实相反:Math/frontmatter 实际可达**(`crates/aimio-md/src/node.rs:19,46,82,184,219,258`)
- **What:** 注释声称"`gfm()` 不构造 math 节点,此臂不可达""frontmatter 等未开启构造"。
- **Problem:** `lib.rs:71-74` 开启了 `frontmath/math` 特性,`tests/parse.rs:273` 证明 Math/InlineMath/Yaml 真实产出,
  preview 侧有消费分支——按注释理解会误删 math 渲染路径。`Other` 臂真正不可达的只是 MDX/Toml(已核 mdast 变体全集)。
- **Fix:** 改 4 处注释,一行都不动代码。
- **If skipped:** 注释是"不可达"的反证,误导下一轮维护。

## Nice to have

**16. Microsoft 源:escape 膨胀可让单条文本超批字符上限,稳定 400**(`crates/aimio-translate/src/free/microsoft.rs:93-98`、`free/mod.rs:148-166`)
- **What:** 注释按 escape 后计预算,但只解决"多条相加超限",单条自身超限时 `batches` 照样放行。
- **Problem:** 一行大量无闭合 `<`(如 `t1<t2<...`,1600 字节)→ escape 后 ≈6400 字符 > 4500 上限 → 单条成批直发 →
  接口 400,**重试永远失败**。概率低(一行近千个比较符)但命中即死。
- **Fix:** `batches` 对单条超限按字符边界硬切(参照 `split_long`);或 escape 前按 5× 膨胀上界收紧 `MAX_TEXT_BYTES`。
- **If skipped:** 偶发段落永远翻译失败,文案只有 400 人话。

**17. LLM 源对超长单元无预切也无长度引导,超上下文段落恒失败**(`crates/aimio-translate/src/openai.rs:226-242`)
- **What:** 免费源层保证送译段有界(`MAX_TEXT_BYTES` 预切),LLM 层整段直发,同一规则两处不一致。
- **Problem:** 30KB 段落 + 8K 上下文模型 → 400 "context length exceeded" → 进 failures →「重试失败段」永远同样失败,
  错误文案是服务端原文,无行动指引。
- **Fix:** 不做切分(切分会破坏语义,是产品决策);最小止损——请求前字节检查,超阈值直接返回带明确原因的 Protocol 错误,省一次 HTTP。
- **If skipped:** 大段落用户反复重试反复失败。

**18. 首帧同步 canonicalize 断网的网络盘可冻结 UI**(`crates/aimio-app/src/boot.rs:206`、`workspace/mod.rs:103`)
- **What:** 首帧对每条 workspace + recent(≤50 条)各一次 `fs::canonicalize`,全在 UI 线程同步执行。
- **Problem:** 本地路径无感;SMB/UNC 工作区断网启动时,Windows 对不可达主机的 canonicalize 每条可阻塞数秒,
  50 条叠加 → 首帧长时间白屏(代码审查推断,未实测网络盘)。
- **Fix:** 仅对 `\\` 开头的 UNC 路径把 normalize 挪进已有后台 rescan 线程,或首帧只按字符串去重。
- **If skipped:** 网络盘用户离线启动假死数秒到数十秒。

**19. setext 图片标题的大纲文本 = 原始源码含 `===` 与换行**(`crates/aimio-md/src/outline.rs:47-58`)【运行验证】
- **What:** `collect_text` 只收 Text/InlineCode/InlineMath,`Image.alt` 不在收集范围,fallback 又只剥 `#`。
- **Problem:** `![alt](x.png)` + setext `===` 下划线 → 大纲条目文本是含换行与 `===` 的原始源码,大纲面板渲染出两行垃圾。
- **Fix:** `collect_text` 顺带收集 Image 的 `alt` 字段,一个 match 臂。
- **If skipped:** 罕见但合法文档的大纲出现多行垃圾文本,不崩。

**20. Lean:死代码与双实现一批**(`crates/aimio-md/src/references.rs:31-81`;`crates/aimio-config/src/lib.rs:497-510,266-295,339-395`;`crates/aimio-translate/src/free/mod.rs:101-145` ≡ `openai.rs:428-451`;`mock.rs:31-35`;`cache.rs:181-183`;`crates/aimio-update/src/github.rs:19,141-150`;`aimio-config/src/paths.rs:57-63`;`aimio-md/tests/parse.rs:268`)
- **What:** ① `footnote_definition`/`find_footnote` 全仓零生产调用(活的是 app 侧 `FootnoteIndex`,两套口径还不一致);
  ② `Config::add_workspace`/`remove_workspace` 零调用且去重口径与 `recent_key` 不一致(接线即埋雷);③ `status_error`/
  `error_reason` 两个 provider 各一份(free 版是超集);④ `EchoProvider::default`、`TranslationCache::len` 无使用者;
  ⑤ `Default`/`from_legacy`/`from_v1` 三份手写字面量,约 12 字段恒等 Default;⑥ `is_installer_for` 硬编码后缀没用
  `INSTALLER_ASSET_SUFFIX` 常量(双真源),`default_download_dir` 零调用;⑦ `ensure_config_dir` 注释与实现不符
  (create_dir_all 失败仍返回 Some);⑧ 测试内 `println!` 残留一行。
- **Fix:** 删 ①②③④;⑤ 改 `..Self::default()` 结构更新;⑥ 常量接入或删除;⑦ 修注释;⑧ 删一行。
- **If skipped:** 双实现漂移风险(16·20 已发生过);死代码每轮审计重复消耗注意力。

## 低危备忘(不计入编号,记录在案)

API key 明文存 config.json(同原工程,`key_env` 环境变量回退是好设计,可注释明示或将来走 DPAPI);更新资产 URL 未强制
`https://`(仓库入侵前提下降级路径畅通,M6 接线前一行收紧最便宜);md 未配对 `==` 的 O(N²) 配对扫描(40 万字符实测
141ms,当前规模可不修);译文缓存 prune 是按键序伪随机而非 LRU(单用户可接受,文档注释写明即可);关窗时缓存/配置落盘
失败被 `let _` 吞掉(丢的是派生缓存,重译即可,可登记为已知边界);`vendor_models` 子串互含匹配会误配相似域名
(`xopenai.com` 误配 `openai.com`,只影响设置页展示);mock 服务器 `fetch_with_limit` 与真实下载共用路径但无 fsync
(断电残文件由发现 8 的删除兜住)。

## 验证过没有问题的方面(摘要)

- **原子写与数据保护**:原文/配置/缓存全走 `write_atomic`(唯一临时名 + fsync + rename + 失败清理,有并发压测);
  坏配置 `.json.bad` + 本会话禁写防默认配置盖 API key(逻辑正确,缺测试见发现 14)。
- **原文边界**:除 `save`/`save_as` 外无写原文路径;`save_target` 只在 `Document::Loaded` 给目标(读失败不可能用空内容
  覆盖);`.zh.md` 导出纯派生 + 拒绝覆盖原文(有测试);红线守住。
- **后台线程接线**(本轮重点复核,质量高):全仓无 tokio;翻译 worker 有 catch_unwind + OrderedCommitter 保序 + 缺号
  panic 兜底测试;解析/扫描/重建/prefetch 均有代次丢弃 + 单在途 + pending 合并;无 channel 满阻塞(全 unbounded)、
  无线程泄漏、无旧结果覆盖新结果。
- **翻译正确性**:偏移映射(partition_point 双向定位、切片回原文不重叠)有测试钉住;哈希键归一化与失效粒度正确;
  SSE 整行聚合后转 UTF-8(无跨块截断)、三档字节上限 + 三档超时;API key 只进请求头,错误路径/日志/缓存均不含;
  重试只译 failures、stale key 自然过滤。
- **配置迁移**:v1→v7 各路径迁移不丢用户数据,version 非数字拒绝而非静默迁移(防覆盖,测试固化);`recent` 上限 50,
  三处缓存均有界(30 天+200MB LRU / per-scope 1000 条 / .bad 单文件),无只增不减目录。
- **解析器防护**:mermaid flow 解析层 `MAX_NODES=300`/`MAX_EDGES=500`/64KB 上限齐全;BOM/CRLF/块间隙/多字节边界
  契约一致(运行验证);xtask 写路径全在仓库内 `tmp/`(已 gitignore)。
- **门禁**:fmt / clippy -D warnings / 全量测试 / check-size / check-secrets 本轮全绿。

Verdict: 仓库整体健康度良好——16 号 20 项修复经抽验全部真实落地,门禁全绿,架构红线(分层/异步/原文边界/原子写)
四路深审未发现违反。新发现集中三类:①解析器自家递归无深度上限(唯一的进程级崩溃面,Must fix 1);②编辑工作流的
数据保护缺口(删除×dirty、外部修改覆盖、选区翻译等长错插,Must fix 2-3 与发现 4);③升级遗留与探测/检测路径的
边角失守(legacy 缓存、坏值配置、坏缓存图片、SOCKS5 认证)。先修 1-3(进程崩溃 + 两处数据丢失),随后 4-6(写坏
原文/丢完整译文/清缓存失灵),再按 Q 行批次收 7-15。

Lean: -~100 行, -0 依赖可能。(删 footnote/add_workspace 等死代码与测试、status_error 双实现合一、Default 三份
改结构更新语法、is_installer_for 接常量、println 残留。)

Not checked: `aimio-app` 预览渲染栈细节(`md_view`/`md_inline`/highlight lexer 语言表/math tex 排版/mermaid
sequence/svg/gif 内部)、`ui/` 组件目录、`examples/*` 逐行、`.ftl` 文案内容、docs 正文、cpui 上游源码(仅沿用
16 号已核的 pressed/local_mut 语义);未发真实网络请求、未实测网络盘与 OS 文件对话框、未做实机 UI 验收;
发现 2/3/4/9/18 为代码审查推断(未构造真实故障环境),其余标注处均经运行验证。

## 更新记录

- 2026-12-17:初稿(四路并行深审 + 上轮修复抽验;发现清单供建 Q 行认领)。
