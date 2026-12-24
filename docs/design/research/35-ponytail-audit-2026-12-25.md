# 35-全仓健康审计(ponytail-audit,2026-12-25,Phase-20/21 · Q-198~Q-214 之后)

- 状态:定稿
- 日期:2026-12-25
- 关联:[research/33 上一轮](33-ponytail-audit-2026-12-24.md) · [research/34 UI 审计](34-ui-audit-settings-editor-overlays.md) ·
  [roadmap 看板](../roadmap/00-roadmap.md) §1/§3 · [standards/12 交互优先](../standards/12-interaction-first.md) ·
  [ADR-0023 译文缓存分域](../adr/) · Q-198(33 号修复)/ Phase-20 M1~M4 / Q-202~204 / Phase-21 / Q-211~214
- 何时读:建下一批修复 Q 行认领发现时;复查 Q-211 渐进加载与 Phase-21 分域缓存/目录树快照现状时
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。范围:当前 `main`(`193ea36`)
  全仓约 11.0 万行源码 + 2.3 万行测试;重点 = 自上轮基线 `004b9b3` 以来的 40 提交、229 文件
  (+18.6k/−3.1k):33 号修复(Q-198 两批)、Phase-20 编辑器 M1~M4、Q-202~204 UI 统一、Phase-21
  分域缓存/目录树快照/级联移除、Q-212 缩略冻结、Q-211 渐进加载与内存回收、Q-213/214 列表视图与
  缩略链路。五路并行深审(app / markdown / workspace·gallery·config / editor·translate·小件 /
  33 号复查),关键发现经第二读者逐行交叉核实。
- 证据:本轮实地运行 `cargo fmt --all -- --check` 通过、`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings` 通过、`cargo test --workspace --locked --offline` **1110 通过
  0 失败**(上轮 992)、`scripts/check-size` 通过(briefs/tmp 两项既有提醒)、`scripts/check-secrets`
  通过(351 文件);代码卫生重扫:>600 行文件 0、md5 相同文件对 0、孤儿测试 0(tests/*.rs 为
  cargo 自动接线集成测试)。发现均为代码审查推导,Must 全部经逐行核实(行号已验);未做运行复现、
  未实机操作 UI。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读编辑器,Rust 写就,
跑在 CPU 渲染 immediate-mode `cpui` 之上。打开 Markdown,提供源码/分栏/预览三布局与自研渲染管线
(parse→semantic→typeset→scene 四层),逐段调用免费源或 OpenAI 兼容模型翻译并做**分域分级缓存**
(工作区桶 × 引擎域 × scope),可导出 `.zh.md`;文档库提供宫格/列表双视图与**分层按需目录树快照**;
编辑页为富文档模型 + 块级操作(M1 输入辅助 ~ M4 拖拽重排);另有 `aimio-core` 无头 CLI。**本轮假设
负载**(同 audit 23/27/28/33):单人单进程、个人库几百~几千篇 `.md`、文档 ≤100k 字符、千级条目目录、
本地文件为主但工作区可能含 SMB/UNC/映射盘;多编辑器协同改同一文档仍是真实工作流;远程图片(含
GIF)文档是正常输入;README 主打「内置免费源开箱即用」路径视为默认主路径。

## 上轮(审计 33)修复复查结论

Q-198 批次(4a32afe + f027f6e)质量高,逐行核对 **10 条中 9 条完整修复**(代码 + 回归测试均落地,
且发现 2 加了 64/48MiB 高低水位预算与真 LRU、发现 3 改 `stored_width` 并配 `covers()` 全尺寸豁免
防升级死循环);唯一缺口:

- **33·7 修复代码正确但缺报告点名要求的回归测试**(跳转钳制 `crates/aimio-app/src/workspace/panes.rs:211-219`
  与 `reading_base/shell.rs:101-107` 均已落地、逐行核实无误;「末尾标题跳转全程动画」测试未补)。
  顺带:钳制职责留在调用方,`maybe_start_jump` 自身无上界,建议文档注释标明前置条件。
- 修复代码自审未发现 panic 通道或边界问题;scene/build.rs→build_items/build_hits 与 flow
  graph_layout 拆分经逐分支对照确认为**纯搬运无语义漂移**。

## Must fix

**1. 「清除译文缓存」(阅读视图路径)对新分域布局完全失效:桶内文件一个都删不掉**
(`crates/aimio-translate/src/export.rs:27-44`;注释矛盾 :24-26;调用方 `crates/aimio-app/src/translate/translate_export.rs:69`,
入口 `crates/aimio-app/src/workspace/document.rs:563`;测试仅覆盖旧平铺 `export.rs:118-140`)
- **是什么:** 分域布局后译文落在 `translation/<桶>/<free|model>/<hash>.json`,而 `clear_cache_directory`
  递归条件仍是只进入名为 `translation` 的目录,进入后桶目录 `ws-*`/`_loose` 全部 `continue` 跳过——
  只有 `translation/` 直下的旧散落 `*.json` 被删。文档注释(:25)宣称"含工作区桶与免费源/大模型分域",
  实现删不到桶内任何文件。
- **问题:** 用户在阅读视图菜单点「清除译文缓存」→ UI 提示成功 → 重开文档译文全部还在、磁盘不降。
  设置页「全部缓存」走 `clear_all_caches`(`crates/aimio-workspace/src/storage.rs:101-105`,整目录
  remove,正确且有新布局测试)——同一产品两条"清译文缓存"路径行为分叉。
- **修法:** 递归遇 `translation` 子目录时直接 `std::fs::remove_dir_all`(与 `clear_all_caches` 同
  口径),散落 json 删除保留;测试补种 `translation/ws-a/free/doc.json` 断言删除。
- **不修会怎样:** 新布局下该功能永久名不副实,"清了缓存"的旧译文照常复活,与设置页行为互相矛盾。

**2. 开箱默认状态下免费源译文全部写进大模型缓存域:域判定与 provider 构建口径错位**
(`crates/aimio-workspace/src/document.rs:33-41` `translation_domain`、:142-156 `cache_scope`;对照
`crates/aimio-app/src/boot.rs:184-190` `build_provider` 回退默认免费源、
`crates/aimio-app/src/settings/settings_translation.rs:184-187` 设置页同款回退)
- **是什么:** `translation_domain` 要求 `engine == Free && free_source(config).is_some()` 才判 Free
  域;而 `build_provider` 在 `free_source` 为 None 时 `unwrap_or(FreeSource::ALL[0])` **仍构建默认
  免费源**(boot.rs:190,注释"开箱即用",测试 boot.rs:316-318 自证)。默认配置恰好 `engine = Free`
  (`#[default]`,aimio-config lib.rs:181)+ `free_source = None`(lib.rs:198),且只有设置页手动选源
  会写入 Some。
- **问题:** 每个没进设置页选源的用户(开箱主路径):provider 跑免费源 `free:microsoft`,译文却落
  `translation/<桶>/model/` 并打模型 scope。之后用户在设置页选定免费源 → domain 切 Free → 开箱期
  译文全部"消失"(分域设计明确互不回退,`crates/aimio-translate/src/view.rs:269-270`),整篇重翻;
  按域清缓存(`settings_storage.rs:169-172`)把免费源译文当模型译文清/留,model 域被污染。
- **修法:** 二选一:① `translation_domain`/`cache_scope` 的 free 分支与 `build_provider` 同语义
  (None 时按 `FreeSource::ALL[0]` 判域拼 scope);② 启动时 `free_source.get_or_insert(ALL[0].id())`
  落盘。项目未发布,无迁移负担。
- **不修会怎样:** 开箱用户首次"选源/切引擎"即遇译文集体重翻,且 model 域缓存语义永久不纯。

**3. 目录被删/移后节点 JSON 残留:重建同名目录读到"幽灵"内容;侧栏同名重建目录内容永不加载**
(`crates/aimio-workspace/src/dir_view.rs:352-368` 命中校验仅 version/workspace/dir 三项;删除路径
`crates/aimio-app/src/workspace/sidebar/tree_change.rs:48-86` 只重写父目录节点、从不删被移除目录
自身/子孙节点文件;dir_view 无"删单节点"公开 API,仅全工作区 `remove_workspace_nodes:486-491`)
- **是什么:** `TreeChange::Remove/Move` 后,`data/workspaces/<ws>/d-<hash>.json` 永久留盘;
  `forget_dir_cache_under`(app dir_cache.rs:241-246)只清内存 `dir_cache`,不清
  `sidebar_loaded`/`expanded`/磁盘节点。
- **问题:** ① 删除已浏览过的 `sub/` → 重建同名 `sub/` → 进入时读节点文件三项校验全过(version/
  workspace/dir 路径相同)→ **命中旧目录文件列表**,且命中即 `pending=None` 永不修正,点幽灵文件
  报错;② 侧栏展开过 `sub` → 应用内删除 → 同位重建 → `ensure_sidebar_dir_loaded` 第一行
  `sidebar_loaded.contains` 直接 return,**新目录内容永不加载**,侧栏显示假空目录;重启也不自愈
  (节点文件还是旧的)。
- **修法:** `apply_tree_change` 在 `write_dir_node(parent)` 前读父目录旧节点,diff 新旧 folders
  名单删除消失子目录的节点文件(一层即可);`forget_dir_cache_under` 补 `sidebar_loaded`/`expanded`
  同前缀 retain。
- **不修会怎样:** 删目录→重建/改名改回这类常见操作后,用户看到已删文件、点开报错、假空目录,
  只能手动重扫或清快照。

**4. 目录节点缓存对外部修改零失效:无 TTL、无 mtime 校验、无 watcher,多编辑器协同长期 stale**
(`crates/aimio-workspace/src/dir_view.rs:352-368`;调用方 app dir_cache.rs:184-207 内存命中同样直返)
- **是什么:** 刷新只发生在应用内文件操作(`apply_tree_change`)与手动重扫(全仓 grep 证实无
  watcher;boot.rs 注释明说日常进入目录不重扫);节点文件无过期机制,重启后依旧 stale。
- **问题:** 外部编辑器在已浏览目录新建/删除文件后,本应用宫格/侧栏永远不出现/不消失该文件,
  直到用户恰好在同目录做应用内操作或手动重扫——与负载假设"多编辑器协同是真实工作流"直接冲突。
- **修法:** 写节点时记录目录自身 mtime,`read_node_or_live` 命中后 `symlink_metadata(dir)` 比对,
  不一致走 live 重读(每次导航多一次 stat,子项增删在 Windows 上会更新目录 mtime)。
- **不修会怎样:** 协同场景"文件明明在但看不到/点开已被外部删掉的文件"成为常态且无法自愈。

**5. 宫格视图空文件夹卡片在摘要回填后消失,回归 Q-052「新建文件夹要立刻可见」**
(`crates/aimio-gallery/src/index.rs:163-165` `loaded && child_count()==0 { continue }` 无 keep_dirs
例外;对照列表视图 `index.rs:375` 注释"目录全部保留(含空目录)"、侧栏 `scan.rs:141` Q-052 决定)
- **是什么:** 占位卡(摘要未就绪)先显示,`folder_summary` 后台回填后 `summary_loaded=true`,空目录
  立即被 skip;`WorkspaceFilter.keep_dirs`(本会话新建目录例外)只作用于侧栏扫描树,宫格路径不经过。
- **问题:** 宫格新建空文件夹 → 占位卡出现 → 数秒后摘要回填 → **卡片消失**,用户以为没建成;
  同一目录在列表视图保留、宫格消失,行为矛盾。
- **修法:** `entries_from_listing` 增加 `keep: &[PathBuf]` 参数(调用方传 `filter.keep_dirs` +
  locator 链),空目录命中 keep 时仍生成占位卡。
- **不修会怎样:** 宫格里新建的空文件夹每次"闪现后消失",需切视图才能找到。

## Should fix

**6. 引擎域切换 × 后台读盘落地竞态:译文缓存按旧域落地,覆盖已切好的新域缓存并跨域混写**
(`crates/aimio-app/src/workspace/document.rs:252` spawn 捕获 domain、:307-308 落地无条件覆盖;对照
`translate/mod.rs:231-243` 切域时 save+load 新域)读盘在途(SMB 秒级窗口)期间切引擎 → refresh 正确
换入新域缓存 → 落地帧用旧域缓存 + 旧域文件路径整体覆盖:已译内容按新 scope 全 miss(重翻),
新 scope 条目写进旧域文件。修法:`DocumentLoad` 带上 domain,落地 Ok 分支比对当前域,不同则按
当前域重新 `load_document_cache` 一次(一次本地读)。与发现 2 同片区域,建议一并修。

**7. 切文档后远程图 Failed 终态跨文档滞留,同 URL 本会话永不再重试**
(`crates/aimio-markdown/src/typeset/cache.rs:206-214` `clear_remote_images` 只调
`ImageCache::clear_remote` → `crates/aimio-markdown/src/media/image/cache.rs:141-144` 只清注入表,
不动 `remote_service`;`:139-140` 注释宣称"与 service clear 同口径"与实现不符)文档 A 中某 URL
退避 4 次后 `mark_failed`(remote.rs:164-171,Failed 为终态)→ 切到文档 B 引用同一 URL → app 侧
`is_settled` 命中 Failed 后 return(`md_base/remote.rs:145-150,216-223`)永不重试,B 永远破图占位
直到宽度变化触发 `clear_all`。修法:`clear_remote_images` 追加
`self.images.borrow_mut().remote_service_mut().clear();`(一行)。

**8. Loading 态解锁编辑页:空会话 + 打字内容被磁盘文本静默覆盖**
(`crates/aimio-app/src/richtext/bridge.rs:119-137` 解锁分支无文档态检查、:167-198 空会话同步导入;
落地 `crates/aimio-app/src/workspace/document.rs:313-318` 无条件覆盖 editor/saved_text 且 dirty=false)
慢盘长文档 → 骨架页点锁 → 得到空文档会话 → 打字 → 落地帧被磁盘全文覆盖、输入丢失,且 rich_editor
与 editor 从此不同步。修法:解锁分支加
`if matches!(self.document, Document::Loading { .. }) { return; }`(骨架页本就无可编辑内容)。

**9. 读盘线程意外死亡 → 永久 Loading 骨架,且同路径重载入口被短路**
(`crates/aimio-app/src/workspace/document.rs:290-293` Disconnected 只清 `load_rx` 就 return;
:93-101 `open_document` 对 Loading 同路径短路)线程体 panic 后页面永久骨架,再点同一篇被短路,
只有打开别的文档才能逃出;正常 IO 错误都有 Failed 兜底,唯独此分支没有。修法:Disconnected 分支
在当前 document 仍是 Loading 且路径匹配时转 `Document::Failed`(复用读失败文案)。

**10. 新建草稿绕过外部修改检测:首次保存可无警告覆盖外部同名文件**
(`crates/aimio-app/src/files/save.rs:46-53` `modified_since(&path, self.loaded_mtime)`;草稿
`loaded_mtime=None` 恒放行——`crates/aimio-workspace/src/document.rs:114-118` 基线缺失不拦截)
旧机制先创建空文件取得 mtime 基线,新草稿机制基线恒 None:草稿窗口期外部(另一程序/同步盘)在
目标路径创建 `未命名.md` → Ctrl+S 直接覆盖,无警告。修法:`save()` 里 `was_draft && path.exists()`
时提示改走另存为并 return false。

**11. 窗口滚动路径的块缓存旧键变体无上限积累**
(`crates/aimio-markdown/src/typeset/cache_window.rs:194-201` `try_scroll_layout` 直接 insert 无
上限检查,对照整篇路径 `typeset/cache.rs:520-522` 有 `used` 集合 + `CACHE_LIMIT` retain;回收
`reclaim_far_blocks:107-114` 只按当前骨架键删)排版键含 `BlockUiState`,选中/焦点变化即产生新键,
旧键条目无任何路径回收:长文档依次点选几百块伴随滚动 → 排版数据 ×2-3。修法:`try_scroll_layout`
末尾复用整篇同款保护(`len > CACHE_LIMIT` 时按 skeleton 键集合 retain)。

**12. 远程图取消并发上限:极端首屏几十请求同时起飞**
(`crates/aimio-markdown/src/media/image/remote.rs:21-23` 删除 `REMOTE_IMAGE_MAX_INFLIGHT=4` 改为
重试上限;注释明示"首屏可见图片全部直接发起";app `md_base/remote.rs:224-228` 对视口全部远程图
直接 spawn)一屏几十张远程图的文档首帧同时起几十个下载/解码任务(每任务一线程),弱网互相挤占。
修法:恢复在飞计数信号量(app 适配层即可),或限制首帧登记数、其余下帧补发。

**13. 缩略预取"滚动让旧线程跑完"策略在慢盘/大目录下让可见优先失效**
(`crates/aimio-app/src/gallery/thumb/prefetch.rs:117-120` tasks/keep 变化不 cancel、:179 在途时不
起新任务;注释声明是"避免每帧取消重启"权衡但无 `shortcut:` 标记)滚过 2-3 屏后新可见行要等旧窗口
10-20 个文档解析完才启动,与 Q-211"可见优先"冲突。修法:tasks 变化且新旧窗口交集为空时同样
cancel(只丢在途 1 项);连续微滚动可用重叠度阈值区分。

**14. UI 帧同步 IO 三处(SMB 断连时冻结 UI,与 standards/12 精神不一致)**
(设置页存储统计首帧递归扫盘 `crates/aimio-app/src/settings/settings_storage.rs:41-46`;根摘要帧内
对每工作区根同步读盘 `crates/aimio-app/src/gallery/data.rs:135-139`;节点 miss 时动作帧 live 读一层
app dir_cache.rs:184-207)本地盘一层 read_dir 可接受;映射盘/SMB 断连时一次 read_dir 可阻塞数秒 →
UI 假死观感;缓存积累数万文件时设置页首帧卡数百毫秒且每次清完下一帧又同步重扫。修法:照
`folder_summary`/`prefetch` 同款 thread+mpsc+waker 后台统计与回填。

**15. 路径归一/哈希口径分裂四处(缓存分裂与残留,均非崩溃)**
(① 译文桶写入 canonicalize、删除原样路径:`crates/aimio-workspace/src/document.rs:45-49` 经
`path.rs:182-190` canonicalize vs `:74-82` 原样——映射盘/subst 双入口桶删不掉;② `path_hash`
ASCII 折叠 vs `cache_path` Unicode 折叠:`crates/aimio-translate/src/view.rs:245-254` vs `:276-279`,
重音字母路径分裂桶与快照,`:256` 注释宣称同口径不实;③ `\\?\UNC\` 剥前缀后与手写 UNC 不等:
`crates/aimio-workspace/src/dir_view.rs:139-147`;④ dir_cache 键不大小写归一:app dir_cache.rs)
修法:① 删除侧同样 canonicalize(失败回退)且两个候选桶都删;② `path_hash` windows 分支改
`to_lowercase()`(一行);③④ 收敛到共享 util 并补 UNC 前缀映射(顺带处理 dir_view/translate/
`folder_key`/`strip_path_prefix`/gallery `same_path` 五套并存)。

**16. 级联移除工作区漏清 `app.expanded`**
(`crates/aimio-app/src/workspace/sidebar/mod.rs:59-108` 清了 workspaces/scanned/dir_cache/
sidebar_loaded/folder_sorts/folder_accessed/recent/桶/节点目录,唯独无 expanded——grep 证实)
移除工作区后展开路径残留;重新添加同目录旧展开状态自动复活,与"新工作区默认展开到根"(mod.rs:46-47)
不符;配合发现 3 触发"展开后不加载"。修法:加一行
`app.expanded.retain(|p| strip_path_prefix(p, root).is_none())`。

**17. 任何文件操作后兄弟文件夹摘要整体丢失,卡片封面/计数闪消失数秒**
(`crates/aimio-workspace/src/dir_view.rs:437-454` live 重读不含摘要、节点文件也不持久化摘要 →
`refresh_dir_loaded`(app dir_cache.rs:228-238)整份替换 listing → `summary_loaded` 全归零 → 宫格
全占位 → poll 逐个重新读盘回填)删一个文件,其余文件夹卡的封面与「N 项」全部消失再回来(每卡一次
后台 read_dir),千级文件夹目录抖动明显。修法:`refresh_dir_loaded` 替换前按文件夹名把旧 listing
摘要字段合并进新 listing(`merge_loaded_children` 同款思路搬到 folders)。

**18. 窗口签名的"静止帧不再全篇遍历"宣称与实现不符**
(`crates/aimio-markdown/src/typeset/cache_window.rs:32-49` `doc_signature` O(n) 全块哈希 +
`ui_signature` O(n log n) sort+hash;执行点在窗口全命中检查**之前** `typeset/cache.rs:274-275`)
静止帧每帧仍全量遍历块表(3000 块约 0.1-0.3ms/帧,可接受但注释夸大)。修法:宿主侧 revision 递增
缓存签名,或改注释为"不再每帧归一化全文文本"。

**19. `try_skip_closer` 每次键入整篇 `RichDoc` 深克隆**
(`crates/aimio-markdown/src/document/inline_rules.rs:313-318` `finish_plan(doc, doc.clone(), …)`)
type-over 只移光标却整文档克隆(100k 文档几百 KB/次键入),走统一事务是为 Typing 分组一致,代价
不成比例。修法:仿 `tab_out_pair` 用 `set_selection`(不占撤销步不克隆),或 `finish_plan` 支持
"doc 未变"快路径。

**20. 本地图片 reading/rich 双宿主同请求多解码一轮**
(`crates/aimio-app/src/md_base/local.rs:57-70` `if wants_reading { } else if wants_rich`)
同一 (url, max_px) 两宿主同时登记时任务只注入 reading,rich 下帧重新起任务再解码一次(可自愈收敛,
仅浪费一次解码)。修法:收割后按各自 `wants_*` 分别 `apply_local_outcome`。

## Nice to have(未编号,列名)

- `move_block_to` 原位返回 `Err(Unsupported)`(markdown document/block_ops.rs:62-66):拖拽放回原位
  是正常结束非错误,`can_move_block` 也拦不住 from==target,调用方须吞假错误。
- `resync` 的 reused 查找 O(区间×全旧块)(markdown document/sync.rs:70-77):5000 块跨全篇拖拽
  10-30ms 单次可接受;可建 id→idx HashMap。
- `preview_prefix_len` 在松散列表内部空行处把列表切半(markdown parse/mod.rs:115-184):缩略图预览
  偶发编号跳变,全量解析纠正;空行后探一行可修。
- `safe_prefix_len` 的 `$$` 闭合判定过宽(markdown parse/mod.rs:79-83):行内代码含 `$$` 误判闭合,
  方向保守安全,与围栏同口径即可。
- `set_deferred_local_images` 失效口径与同类函数不一致(markdown typeset/cache.rs:217-221):当前
  无实害,建议改调 `invalidate_blocks_keep_estimates()` 统一口径。
- 未保存确认"取消"后 `suppress_sidebar_sync` 残留一次(app gallery/mod.rs:371 置 true,两个取消
  分支不清):下一次打开不联动侧栏一次,各补一行置 false。
- `debug_log` 的 `format!` 在门控关闭时仍求值(app gallery/rebuild.rs:36-45 等多处):改闭包或先查
  ENABLED。
- 宫格每帧对同一可见卡 clone 两次(app gallery/layout.rs:93-97 + mod.rs:175-183):immediate-mode
  常态量级,可改借用/索引。
- 启动期同步维护(旧缓存清理 + TTL/LRU prune)在 `apply_startup` 内联(app boot.rs:222-235):一次
  性,缓存巨大时可移后台。
- `dir_size`/`collect_files` 递归无深度上限且跟随符号链接(workspace storage.rs:55-66,174-195):
  自指环栈溢出,风险极低;`symlink_metadata` + 跳过链接即可。
- 每个 pending 节点 spawn 一个一次性写盘线程(app dir_cache.rs:196-202):快速导航线程抖动,可收
  单一后台写线程。
- deferred 路径在 UI 帧 clone 整个 DirNode(workspace dir_view.rs:419-427):数万条目录首帧一次
  尖峰,可改 Arc。
- 工作区卡「N 项」三种口径并存(gallery workspace_view.rs:6,101 子树文档数 vs index.rs:250-284
  直接项数):根视图数字随加载阶段跳变,统一为直接项数并改注释。

**另有 1 条 Should 未列入编号**(发现 8 同片,顺手收):`apply_tree_change` 的刷新条件漏掉「在侧栏树
但 dir_cache 已被 trim」的父目录(`tree_change.rs:59-82` `was_cached` 判定不含 `sidebar_loaded`,
收起分组后目录失去 trim 保护被淘汰仍留在扫描树,删其中文件侧栏不更新)——改
`app.dir_cache.contains_key(&dir) || app.sidebar_loaded.contains(&dir)` 一行。

## 已核实无问题的重点链路(留档,供复核)

- M4 拖拽双触发排除(`take_key` 同帧语义)、切文档/清文档清理组对称性、缩略图窗口冻结期三处门、
  `retain_docs` keep 窗口、远程重试状态机(退避→Failed→upgrade 去重)、宫格 `remote_images` take
  无泄漏路径、草稿应用内同名覆盖不可达(必经 unsaved 确认)。
- word_nav 搬移与 model.rs 删除段逐字一致;view 重构渲染函数 diff 零改动、流式回填/取消语义不变;
  export 写盘 `write_atomic` 原子 + `.zh.md` mtime 校验 + 源文件保护有测试。
- translate/update 网络面(API key/SSE/退避)本基线零 diff 不在变更面;cpui 补丁面 6 文件全部只
  围绕焦点环宽度进 Theme,`sizes()` 覆盖全部构造点,`Ink` 哈希纳入宽度保证主题切换重绘,
  AIMIO-MD-SNAPSHOT.md 台账一致。
- config 兼容:容器级 `#[serde(default)]` 旧配置补齐有往返测试;缩略任务规划 `saturating_mul`+
  seen 去重+字节预算边界正确;启动清理链 `ws-*.json` 有 `is_file()` 守卫不误删新桶。
- Cargo.lock 零新包零升级(仅 aimio-workspace 引用既有 serde/serde_json,必要且 lean)。
- 上轮"字符串前缀≠路径前缀"回归:现行口径全部组件级 `strip_path_prefix`,兄弟目录不再连带删除。

## Verdict / Lean / Not checked

Verdict: 仓库整体健康——门禁与全量测试全绿(1110)、33 号修复 9/10 落地质量高、M1~M4 与渐进
加载的事务路径扎实;但 Q-211/Phase-21 引入的**三条新状态层(译文分域缓存、目录树快照、渐进
加载)的"失效与清理"面是本轮系统性弱点**,带来全部 5 条 Must:清缓存失效(1)、开箱域错位(2)、
幽灵节点(3)、外部修改零失效(4)、空文件夹卡消失(5)。先修 1(一行级)+ 2(与 6 同片一并)、
3(+16 一行级),4/5 随批;7~10 建议同批(远程图/加载态/草稿各一处小改);11~17 随批或按
"一个函数一提"节奏。发现清单供建 Q 行认领。

Lean: 无纯删除批次;Cargo.lock 零新依赖, -0 行 -0 依赖可能(Nice 修复均为小改)。

Not checked: `crates/aimio-markdown` 未变文件(document/ 其余、semantic/render/typeset 其余、
math/mermaid/highlight 逻辑表——多轮审计未报且本轮无改动迹象,未逐行);`crates/aimio-app`
settings_editor*/proxy、richtext/bar.rs 与 inline_edit.rs 正文、本轮新增集成测试的断言强度未逐行
核对;workspace 的 links/recent/save/trail 正文与 gallery scale.rs 未读;`installer/*.iss`、
`scripts/` 本基线零变更未审;`.ftl` 文案仅抽样;所有发现未做运行复现(均为代码推导结论);未实测
SMB/映射盘断连与远程 GIF 大文档的真实冻结/内存曲线;未实机操作 UI;`docs/` 文档内容本身未审;
`third_party/cpui/` 其余未改文件未读(0.4.3 快照 + ADR-0022 补丁面 6 文件已审)。

## 更新记录

- 2026-12-25:初稿(基线 `004b9b3`..`193ea36` 40 提交深审 + 33 号复查 + 代码卫生重扫;
  20 条编号发现,Must 5 / Should 13 / Nice 2 编号 + Nice 13 未编号列表;另含 1 条未编号
  Should 顺手项;发现清单供建 Q 行认领)。
