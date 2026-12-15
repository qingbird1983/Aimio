# 13-全仓健康审计（ponytail-audit，2026-12-15）

- 状态：定稿
- 日期：2026-12-15
- 关联：[research/10 上一轮审计](10-ponytail-audit-2026-12-15.md) · [research/08](08-ponytail-audit-2026-12-14.md) ·
  [standards/07 测试](../standards/07-testing.md) · 看板 backlog（发现清单供建 Q 行认领）
- 方法：按 `ponytail-audit` 技能执行的一次性只读审查；**不改任何代码**。本轮范围与 10 号不同：
  审计 10 提交（73ec5b3，当日 02:03）之后 main 上又合入了三个修复批次（Q-109~Q-117）与
  Phase-2 动效、Phase-3 W0~W5 全部功能（约 +2.4 万行 .rs）。本轮回答两个问题：
  **① 上轮 20 个发现是否全部修复且修复质量达标；② 新合入的渲染管线（公式 / 高亮 / Mermaid /
  SVG / GIF / HTML / 脚注 / 表格 / lightbox / 远程图片）与动效层里还有哪些必须修、值得修、可精简的地方。**

## 方法与来源

- **通读**：
  - 上轮修复复核：20 个发现逐项回读源码与新增测试验证（证据见下表）。
  - 精读（逐行）：`preview/md_image/` 全部（mod/decode/remote/svg 入口）、`preview/html/` 全部
    （parse/build/mod）、`preview/lightbox.rs`、`preview/footnote.rs`、`preview/md_view.rs` 全部、
    `preview/md_extra.rs`、`aimio-update/remote_image.rs` 全部、`aimio-update/download.rs`、
    `aimio-update/proxy.rs` 探测判定、`aimio-md` 的 references.rs 与 node.rs 新增段
    （split_highlights）、`aimio-translate` 的 cache.rs / openai.rs / view.rs 现状、
    `aimio-config` 原子写与版本迁移现状、`editor_commands.rs` 选区翻译、`files/file_ops.rs`
    迁移与删除、`status_bar.rs`、`table.rs` 关键计算。
  - 扫描（panic 点 / 除法保护 / 缓存上限 / 死代码）：`preview/math/` 全部、`preview/mermaid/`
    全部、`preview/table.rs`、`preview/code.rs`、`ui/`、`settings/`、`gallery/` 数据层、xtask。
  - 委托深读（两个子审查并行）：`preview/highlight/` 全部（lexer + lang + code.rs，约 4300 行）、
    `gallery/` 动效子系统（motion/transition/snapshot/layout/card/data/mod，约 1900 行）。
- **验证**：`cargo test --workspace --locked` **416 例全绿**；`cargo fmt --check` 通过；
  `cargo clippy --workspace --all-targets` 0 告警；`check-size` 通过（briefs 100、tmp/ 93 两项
  既有提醒，CONTEXT 已登记）；`check-secrets` 通过（115 文件）。本轮未发真实网络请求。
- **假设负载**：与 08/10 相同——单用户 Windows 桌面；个人文档库几百~几千篇 `.md`；单篇最多约
  十万字；翻译 1~8 路并发；默认一个进程；无服务器、无多用户。

## 系统概览（Phase-3 收官态）

打开 UTF-8 Markdown → 后台线程解析（panic 兜底 + `==高亮==`/math 构造扩展）→ 窗口化预览渲染
（BlockWindow 只渲染可见块；块分发到环节模块：代码高亮 / 自研 TeX 公式 / Mermaid 子集 / HTML
白名单 / 脚注 / 表格 / 块级图片）→ 图片三条来源：本地文件 / data URL（内存缓存 32 条·64MB 双封顶）/
远程 http(s)（`aimio-update` 磁盘缓存 20MB·30 天·200MB LRU，会话内存态）→ 编辑 / 保存（唯一写
原文路径，`write_atomic`）→ 翻译（块切分 + SHA-256 内容键 + 作用域缓存 + 免费源 / OpenAI 兼容
流式 SSE，2s 节流落盘）→ 导出 `.zh.md`。配置与缓存全部原子写；单实例互斥；代理自动检测
（CONNECT 握手 + 状态码白名单）与手动代理接入翻译 / 图片 / 更新。

## 上轮发现修复复核（审计 10 → Q-109~Q-117）

**结论：20/20 全部修复，且修复质量普遍高于建议修法**——多数带回归测试与「审计发现 N」溯源
注释。逐项证据：

| # | 发现 | 状态 | 证据 |
|---|---|---|---|
| 1 | 选区翻译跨文档落地 | ✅ 修 | document.rs:122/219 清 `selection_rx`；editor_commands.rs:130 事件带内容长度快照、落地时长度不符丢弃；测试 252~340 |
| 2 | config version 类型写坏静默迁移 | ✅ 修 | config/lib.rs:428-445：缺 version → v1，存在但非数字/越界 → `ConfigError::Version`（走 .bad 备份） |
| 3 | 查找重叠命中 | ✅ 修 | find_replace.rs:245 `start = end` 跳过命中末尾 |
| 4 | rename 后 cache_file 不跟走 | ✅ 修 | file_ops.rs:237 `flush_current_cache_before_migration` + :260-264 按新路径重建 `cache_file`；测试 :410 |
| 5 | 批次主控 panic 后 UI 卡死 | ✅ 修 | translate_run.rs:209 Disconnected 分支收尾 |
| 6 | 代理探测误判普通 HTTP 服务 | ✅ 修 | proxy.rs:219-250 发 `CONNECT 0.0.0.0:0` 握手，状态码白名单 200/403/405/502，400/501 拒绝 |
| 7 | prune 不保护 fallback 在用条目 | ✅ 修 | cache.rs:151-157 keep 集合覆盖当前 + 全部 fallback scope 变体；回归测试 :324 |
| 8 | 缓存加载失败静默覆盖 | ✅ 修 | view.rs:275-284 坏文件改名 `.json.bad` 留档再返回空缓存（可诊断、不被覆盖） |
| 9 | 免费源字符/字节口径矛盾 | ✅ 修 | markup.rs:20 统一 `MAX_TEXT_BYTES = 1600` 字节口径，Google 私有切分已删 |
| 10 | SSE error / 4xx 原因被丢弃 | ✅ 修 | openai.rs:186 `error` 字段优先提取 message；:348 `status_error` 限量读 body 提原因；测试覆盖 |
| 11 | 高风险链路测试缺口 | ✅ 补 | 切文档事件失效、save/edit 分支、SSE 错误、prune fallback 等回归已在各 crate；总测试 273 → 416 |
| 12 | i18n 死文案 28% | ✅ 修 | en.rs/zh.rs 大幅收缩（-117/-101 行）；4 个 provider 文案与硬编码平行实现已归一 |
| 13 | 目录每帧 parse 标题 | ✅ 修 | outline.rs:167-277 `outline_titles` 缓存 + dirty 失效重建 |
| 14 | 面包屑 canonicalize 风暴 | ✅ 修 | gallery/data.rs:230-238 字符串归一比较优先，canonicalize 只兜底 |
| 15 | 代理输入每字符落盘 | ✅ 修 | settings_proxy.rs:24-95 300ms 防抖 + 切页兜底落盘 |
| 16 | 两处后台链小修 | ✅ 修 | settings_probe.rs:192 Disconnected 分支；清缓存后 fallback 作用域已走 apply_cache_scope |
| 17 | 死代码与未接线 API | ✅ 修 | aimio-md `node_at`/`block_at` 已删（全仓 grep 无）；doctest 同步更新 |
| 18 | 正确性小项合集 | ✅ 修 | 18a 空 APPDATA（paths.rs:36-38）；18b 缓存键大小写归一（view.rs + 测试）；18c recent 按 canonicalize 键去重（workspace/mod.rs:144-167）；18f Content-Length 超限直接 TooLarge（download.rs:113-118）；fill 注入与 rail_opacity 均已处理 |
| 19 | 性能小项合集 | ✅ 修 | 19a 状态栏 `app.source_counts` 缓存（status_bar.rs:33-35）；19d SSE 1MB 上限（openai.rs:281）；gallery_previews 回收已按目录 retain |
| 20 | 维护小项合集 | ✅ 修 | 20a `http_error` 已挪 free/mod.rs 统一；20c 快捷键冲突检测拒绝 + toast（shell/shortcuts.rs:257-397）；20d `sweep_temp_files` 挂配置目录初始化（paths.rs:60）；20e 选区代次校验随发现 1 修复 |

## 本轮发现（编号延续 10 号，自 21 起）

### Must fix

**26. Snapshot 转场收尾帧主区空白且不调度重绘，白屏可持续到下一次输入**（`crates/aimio-app/src/gallery/transition.rs:307-310`）
- **是什么**：转场动画的最后一帧（progress 首次 ≥ 1.0），本帧早前 `render_active` 因
  `running` 仍是 Some 而跳过了宫格真实渲染；随后 `render_over` 清掉 `running` 后在
  `ui.request_repaint()`（:311）**之前** return——该帧主区既无宫格也无位图层，露出窗口清屏色。
- **问题**：帧结束时没有任何东西调度下一帧（本帧有正常绘制、无人请求 repaint），cpui 不再
  自动来帧。指针静止在顶栏/窗口外时（点击后常见），白屏持续到下一次鼠标/键盘事件；指针恰好
  悬停主区时退化为一记白闪。关闭 reduce_motion 后每次 Snapshot 转场（进文件夹/返回）收尾都命中。
- **修法**：`progress >= 1.0` 分支清 `running` 后补一次 `ui.request_repaint()`，让下一帧渲染
  真实视图；顺带 `paint_plans.clear()`（见发现 29）。两行。
- **不修**：每次文件夹导航收尾都可能白屏挂住，等待下一次输入。

### Should fix

**21. 含脚注/引用式链接的文档每帧重建派生索引**（`crates/aimio-app/src/preview/md_view.rs:72`、
`crates/aimio-md/src/references.rs:23-64`）
- **是什么**：`render_document` / `render_markdown` 每帧执行 `FootnoteIndex::build(doc)`
  （全树两遍：引用收集 + 定义扫描）；渲染每个 `LinkReference`/`ImageReference` 时
  `doc.link_definition()` 又是**全树递归搜索**，且每访问一个节点都 `normalize(identifier)`
  （split_whitespace + collect + join + to_lowercase，两次堆分配）。
- **问题**：cpui 无帧缓存（md_window.rs:3 自述），含脚注与引用式链接的十万字文档（学术
  Markdown 常态）每帧 = 2 遍全树 + 每个可见引用一次全树扫描 + 每节点两次字符串分配；
  滚动预览时 CPU 明显空烧。审计 10 发现 13（目录每帧 parse）的同款模式在 W4/W5 的新环节里
  复现。对照：`FootnoteIndex` 与 math/mermaid 缓存都做了「构建一次 + LRU」，唯独这条路径漏了。
- **修法**：`Document::parse` 落地时一次性构建 `definitions: HashMap<规范键, LinkDefinition>`
  与脚注索引（或挂 `App` 在 apply_source 时重建），查找 O(1)；`FootnoteIndex::Entry` 直接存
  normalize 后的键，比较不再分配。
- **不修**：含引用式链接的大文档滚动预览持续空烧 CPU；与项目自身「缓存派生数据」的既定
  口径不一致。

**22. 远程图片会话缓存无淘汰、切文档不清空**（`crates/aimio-app/src/preview/md_image/remote.rs:26-31`、
`crates/aimio-app/src/app.rs:283`）
- **是什么**：`RemoteImages.entries`（URL → Ready(解码位图)/Pending/Failed）是 App 级字段，
  只增不减；`switch_to`/`clear_document` 不清它。对照同仓库的 `ImageCache`（本地/data 图片）
  有 32 条 × 64MB 双封顶且切文档 `clear_for` 整体清空（md_image/mod.rs:19-20,93-99）。
- **问题**：`Ready` 持有解码后 RGBA 位图（如 4000×3000 截图 ≈ 48MB/张），长会话浏览多个含
  远程图的文档，内存只涨不降；20MB 下载上限限制的是文件体积，解码后位图可达数倍。
  同一仓库两套图片缓存两种内存策略，后者（ImageCache）的纪律没套到前者。
- **修法**：最小修 = `RemoteImages::configure` 已有 `pruned_for` 模式，同款加「文档路径变了
  就 `entries.clear()`」；或给 Ready 加与 ImageCache 相同的字节预算。磁盘缓存（LRU）已保证
  重新打开时不用重新下载，清内存不费网络。
- **不修**：长会话内存单调增长，大图文档明显；与 ImageCache 口径不一致。

**23. 本地图片读入无大小上限，与远程 20MB 口径不一致**（`crates/aimio-app/src/preview/md_image/decode.rs:150-153`）
- **是什么**：`load_file` 直接 `std::fs::read(path)` 全量读入后按魔数解码；远程图片有
  20MB 上限（remote_image.rs:18，响应头与流式双重拦截），GIF 解码后有 64MB RGBA 限额，
  但本地文件的**读入**没有任何上限。
- **问题**：文档里引用一个本地大文件（误把视频/扫描件/巨型 PNG 写成图片路径）→ 全量读入
  内存（GB 级也照读），解码前 UI 已卡死。同一张图走远程有 20MB 闸门、走本地路径没有。
- **修法**：`load_file` 先 `metadata().len()` 超限（如 64MB）返回 `ImageError::Decode`，
  与 `REMOTE_IMAGE_MAX_BYTES` 注释互引；一行判断 + 一条测试。
- **不修**：误配置时全量读入卡 UI；口径不一致。

**27. 转场中快速二次导航：接棒转场沿用旧规格，返回动画以「进入」的视觉播放**（`crates/aimio-app/src/gallery/transition.rs:257-272`、`:174`）
- **是什么**：转场运行中 `poll` 直接丢弃新 intent（:174）；`start()` 的快速接棒分支（:257-272）
  只把 `new` 换成 `old`，**原样保留第一个转场的 `dir`/`target`/`anchor`**——第二次导航的方向
  与锚点没有任何消费点。
- **问题**：进入子目录的动画进行中（0.36s 内）点面包屑返回：栈已正确回退，但动画按 Enter
  规格播放（旧画面放大淡出、锚点还指向已不存在的卡），不是 Exit 应有的收缩。同类：转场中途
  从侧栏打开文档，`main_view` 已切走而转场继续在空白主区上播放旧宫格直到自然结束。
- **修法**：接棒分支从最新 intent 取 `dir`/`target`/`anchor`（poll 丢弃前暂存到 running）；
  或 poll 发现 intent 与运行中转场方向不同时直接取消 `running`。
- **不修**：转场期操作时动效方向错乱 / 盖在已切换的视图上；纯视觉，窗口小（360ms）。

**28. 大目录每 1 秒在渲染帧内同步全量重建卡片列表**（`crates/aimio-app/src/gallery/data.rs:43`、`:46-67`、`:326`）
- **是什么**：宫格缓存新鲜窗口仅 1 秒（`CARD_REFRESH_SECS`）；过期后在**渲染帧内同步**执行
  目录扫描 + 每卡构建，其中每个文件一次 `std::fs::metadata`（读 mtime）。
- **问题**：停在一个约 1000 篇 `.md` 的目录里，每隔 1 秒某帧串行做 1000 次文件系统调用
  （NTFS 热缓存下合计几十毫秒）——周期性掉帧，滚动/悬停动画可感知卡顿；目录越大越明显。
  预期负载（几千篇文档的库）下这是可感知路径。
- **修法**：1s 刷新改后台线程扫描 + 代次落地（仓库已有 scan 后台线程模式可复用）；
  或把 mtime 抽查分摊到多帧。
- **不修**：大目录停留时每秒一次帧尖刺。

**31. 内嵌代码块的跨行状态被 `compact` 压成 0，围栏内嵌 heredoc/块标量着色全错**（`crates/aimio-app/src/preview/highlight/lexer/mod.rs:58-77`、`lexer/markdown.rs:47-51`、`lexer/markup.rs:249-253`）
- **是什么**：markdown 围栏与 HTML 内嵌脚本走 `compact(next)` 把跨行词法状态压进一个 u8；
  `Heredoc` / `CppRaw` / `BlockScalar` / `Percent` 等状态没有编码分支，落入 `_ => 0`，
  下一行按 `Normal` 重新起扫。
- **问题**：```` ```markdown ```` 内嵌 ```` ```bash ```` 且含 heredoc：`cat <<EOF` 行置入的
  `Heredoc` 状态丢失，`hello $HOME` 不再是字符串色、`EOF` 结束行永远识别不到，后续整块按
  普通代码扫（内部引号错误配对）。内嵌 yaml 块标量同理——而顶层直连路径不经 `compact`、
  行为正确，同一段代码两条路径着色不一致。仅着色错误，无 panic。
- **修法**：为这四类状态补 compact/expand 编码（`LineState::Fence.inner` 从 u8 加宽到 u16
  即有余量）；至少先补 shell `Heredoc` 与 yaml `BlockScalar` 两个真实语言会用的状态。
- **不修**：markdown 里嵌 bash/yaml 的代码块着色错乱且与顶层不一致。

**32. 可见代码块每帧双重全量哈希 + 逐行测宽**（`crates/aimio-app/src/preview/code.rs:95`、`:119-126`、`highlight/mod.rs:114-150`）
- **是什么**：高亮 token 本身有缓存（`HighlightCache`，命中即复用），但 `render_block` 对每个
  可见块**每帧**：`hash_content` 整块 SipHash 一次 → `highlights.lines()` 内部 `cache_key`
  对同一内容**再哈希一次** → `split('\n')` 每帧新分配 Vec → 每行一次 `measure` 求
  `max_line_width`（O(块总字节)/帧）。
- **问题**：占满屏幕的大代码块（数千行）每帧做数千次 measure + 两次全量哈希 + 一次全量
  split——预览窗口化限制了块数，没限制单块尺寸；滚动大代码块时帧预算被无谓工作吃掉。
- **修法**：`BlockKey` 与 `cache_key` 共用一次哈希；`source_lines`/`max_line_width`/`digits`
  按 `content_hash` 与高亮结果一起缓存（内容不变不重算）。
- **不修**：大代码块滚动/悬停时的持续 CPU 空烧（与发现 21 同主题：缓存了结果、没缓存
  派生量）。

### Nice to have

**24. 选区翻译代次校验用「长度相等」，同长度编辑存在巧合窗口**（`crates/aimio-app/src/editor/editor_commands.rs:163`）
- **是什么**：发现 1 的修复用 `editor.len() != content_len` 判「等待期间编辑过则丢弃」。
- **问题**：等待期间删 3 字又加 3 字（长度复原）→ 校验通过，`tail` 指向的文本已变，译文
  插进错误位置。后果限于译文落点偏移（原文内容不被破坏——插入仍是合法字符串），触发需要
  巧合，概率低。
- **修法**：事件快照改带编辑代次（每次 edit 自增）或选区前后各取若干字节的锚文本比对。
- **不修**：罕见巧合下译文插错位置，用户手动删掉即可。

**25. footnotes/definition 每次查询重复 normalize 分配**（`crates/aimio-app/src/preview/footnote.rs:66-81`）
- **是什么**：`number()` / `definition_info()` 对每个 Entry 现场做
  `normalize(&entry.identifier)`（分配），渲染每个脚注引用每帧调一次。
- **问题**：与发现 21 同源但规模小（脚注数通常 <100）；修 21 时让 Entry 存 normalize 后的
  键即可顺带消除。
- **修法**：并入发现 21。
- **不修**：小文档无感；大脚注文档每帧多几千次小分配。

**29. 转场结束后 `paint_plans` 滞留两张全尺寸快照位图**（`crates/aimio-app/src/gallery/transition.rs:307-310`、`:317-318`）
- **是什么**：每个转场帧 push 两张主区物理分辨率的 RGBA 位图进 `paint_plans`；结束分支在
  `plans.clear()`（:318）之前提前 return，最后两张位图被 App 状态无限期持有。
- **问题**：一次 Snapshot 转场后约 2×21MB（3200×1625，高 DPI 更大）驻留到下一次转场；
  不再导航则驻留整个会话。有界但不小。
- **修法**：随发现 26 的收尾分支顺带 `paint_plans.clear()`。
- **不修**：一次导航后常驻几十 MB。

**30. 卡片弹簧状态按「位置 id + key」寻址，滚动窗口移动时槽位前移导致动画重置**（`crates/aimio-app/src/gallery/card/mod.rs:125-131`、`gallery/layout.rs:261-266`）
- **是什么**：卡片弹簧的 `local_mut` 状态 id 派生自**声明位置**计数 id；滚动窗口移动删除顶行
  槽位后，其后所有槽位前移、位置 id 全变，可见卡的弹簧状态（按压冲量、hover）整体重建。
- **问题**：长目录里按住一张卡滚动一行 → 按压回弹瞬间重置，且 `pressed_prev` 复位会在下一帧
  再触发一次冲量（「按一下弹两下」）；按钮 hover 高亮熄灭。纯视觉、不崩溃。
- **修法**：槽位声明顺序按 `(col,row)` 稳定排序、exiting 槽位统一附在末尾，减小漂移幅度
  （根治需 cpui 支持纯 key 寻址的 local，属上游能力）。
- **不修**：滚动中的按压动画偶发重置，视觉小瑕疵。

**33. Rust 原始字符串只支持 0–2 个 `#`，`r###"…"###` 着色错误**（`highlight/lexer/mod.rs:109-110`、`lexer/strings.rs:42`）
- **是什么**：`RAW_CLOSE`/`RAW_STATES` 固定 3 项表；3 个及以上 `#` 的合法 Rust 原始字符串
  查表落空，字符串从首个 `"` 提前闭合，内部引号与结尾 `###` 全部错色。
- **修法**：raw 状态参数化 hash 数（搜收尾 `"` + N 个 `#`），或上限提到 8。
- **不修**：嵌带引号的 Rust 文档示例着色错乱。

**34. >256 代码块的会话状态整表清空；`BlockKey` 含块起始偏移，编辑后键集体失配**（`preview/code.rs:21`、`:93-99`、`highlight/mod.rs:21`、`:120-128`）
- **是什么**：代码块会话表超 256 块时 `blocks.clear()` 整表重置（折行开关、复制反馈全丢）；
  键含块起始字节偏移，代码块上方编辑任意一行 → 其后所有块键平移失配；`HighlightCache`
  上限 64，>64 块的文档小幅滚动即反复逐出重词法。
- **修法**：超限改 LRU 逐出而非 `clear()`；`BlockKey` 去掉 `start`（content_hash 已含
  lang+value）；CACHE_LIMIT 上调或按块大小计费。
- **不修**：超长文档滚动时折行/复制态静默重置 + 高亮反复重算。

**35. markdown 强调匹配 O(n²)，病态单行可到 ~10⁸ 字符步**（`highlight/lexer/markdown.rs:215-245`）
- **是什么**：每个未配对的 `*` 触发向前扫整行剩余找收尾失败，反复 `**a ` 的 10k 字符单行
  约 10⁸ 次字符比较（百毫秒级）；按块缓存所以只在内容变更/首次渲染发生一次。
- **修法**：失败后从 `open` 直接跳到本次扫描到的最后一个 mark 位置。
- **不修**：构造性输入的偶发百毫秒卡顿，正常文档无感。

## 结论

底子健康且在持续变好：上轮 20 个发现全部修复且多数带回归测试与溯源注释，门禁从 273 例涨到
416 例全绿，fmt / clippy / size / secrets 全过。Phase-3 新增的渲染管线整体质量高：TeX 解析有
深度 + 字节双保护，SVG/GIF 解码有体积与溢出防护，HTML 白名单丢弃 script/style、链接打开有
scheme 白名单且 Windows 不经 cmd（防 `&` 注入），远程图片下载有原子写 + 三重限额，lightbox
状态机 take/put 对称；动效层与高亮词法器的 panic 面、除零、循环推进路径经逐项攻击验证均无
缺陷（全部索引/减法/推进逐一核对，未发现任何可 panic 的输入序列）。本轮唯一的 Must fix（26）
出在**帧调度**上：转场收尾分支清状态在前、请求重绘在后，一帧的顺序差让「动画结束」变成
「可能挂住的白屏」——这类 immediate-mode 帧生命周期问题测试很难覆盖，值得在 pitfalls 里沉淀
「清了渲染开关必须补 `request_repaint`」一条。Should fix 集中在两个主题：**派生数据/会话状态
的缓存纪律在新代码里执行不齐**（21/22/23/29/32：构建一次、有界、切文档清理、派生量随结果
缓存，四条口径各有缺位）与**同步重活在渲染帧内做**（28 + 32 的测宽），建议成批修复。
31/33/34 是高亮子集的着色正确性边角（内嵌跨行状态、原始字符串 `#` 数、超长会话表），
35 是病态输入，均在「自研高亮子集」的合理取舍范围内，随批次顺带即可。

- `Verdict:` 健康，但优先修 26（转场收尾白屏，每次文件夹导航可触发），随后 21~23、27~28、
  31~32（缓存纪律成批补齐 + 大目录/大代码块尖刺）。
- `Lean: -数百行, -0 依赖可能。`（highlight 词法器里未被 16 语言表启用的分支约数百行死代码，
  `#![allow(dead_code)]` 压住了告警——`Variables::Make/Dollar/InStrings/Ruby/Batch`、
  `Heredocs::Compact/Php`、`RawStrings::Swift`、`Markup::Xml`、percent/long-bracket 系列、
  `scan_line`；另有 `is_word` 与 `is_name` 两套同义实现可合一）
- `Not checked:` `document_theme.rs` / `diagram_theme.rs` / `fonts.rs`（纯样式表，扫描过）；
  `math/tex/table.rs` 与 `mermaid/flow.rs` 等布局算法逐行（扫描过 panic/除法/缓存上限）；
  `examples/*`、`xtask` 工具正文；`cpui`/`plinth` 外部 path 依赖不在本仓范围；真实网络端到端
  未发请求；docs 正文与 roadmap 内容未审计（本轮范围为代码）。

## 更新记录

- 2026-12-15：初稿（基于当前 `main` b94dee7；`cargo test --workspace --locked` 416 例全绿，
  fmt / clippy / check-size / check-secrets 通过）。
- 2026-12-15：定稿。并入 gallery 动效（发现 26~30，Must 级 26 由主审回读 transition.rs 核实）
  与 highlight 词法器（发现 31~35，Should 级 31/32 由主审回读 lexer/mod.rs 与 code.rs 核实）
  两片委托深读的结果；上轮 20 项修复复核、发现 21~25 为主审直接精读结论。
