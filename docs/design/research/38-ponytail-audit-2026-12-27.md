# 38-全仓健康审计(ponytail-audit,2026-12-27,Q-218 修复轮验收之后)

- 状态:定稿
- 日期:2026-12-27
- 关联:[research/37 上一轮](37-ponytail-audit-2026-12-27.md) · [roadmap 看板](../roadmap/00-roadmap.md) §1/§3 · Q-218 / Q-098 · [research/29 后端边界审计](29-core-boundary-dependency-audit.md)
- 何时读:建下一批修复 Q 行认领发现时;核对编辑页每帧成本、查找高亮、死导出与 same_path 合并范围时
- 方法:按 `ponytail-audit` 技能执行的只读静态审查,**不改任何代码**。基线 `48df7f8`(工作区干净;全仓 553 个 `.rs`、约 15.2 万行)。本轮重点:① Q-218 刚改动的 44 个文件逐一复核 diff;② 37 号 Not checked 区(settings/network 线程、shell、gallery transition、translate 会话窗口、update/config/platform 全量);③ 写盘/网络/IPC/密钥四类高风险路径逐行读;④ 每帧热路径、死代码、错误吞噬、测试缺口四路全仓扫描后逐处 grep 反证。
- 证据:结论均有 文件:行 与全仓 grep 调用点支撑;关键反例逐行核实。本轮**未运行** `cargo test` / clippy / 门禁(只读审计未改代码;留作修复轮门禁)。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读编辑器,Rust 写就,跑在 CPU 渲染 immediate-mode `cpui` 之上。parse→semantic→typeset→scene 唯一渲染基座,四页共用同一活文档与 `LayoutCache`(ADR-0023);逐段翻译并分级缓存、导出 `.zh.md`;另有宫格/列表文档库、无头 CLI `aimio-core`。**本轮假设负载**同前几轮:单人单进程、个人库几百~几千篇 `.md`、千级目录、本地文件为主、60fps 交互。

## 发现(按重要度排序;Should 前 6 条)

**1. 编辑页每帧 O(N²):`media_reveals` 对每块调 `find_block` 全树线性扫**(`crates/aimio-app/src/richtext/blocks.rs:85-98`;`crates/aimio-markdown/src/document/model.rs:284-297`)
- **What:** 源码卡展开进度每帧驱动,遍历全部顶层块,对每块调 `is_source_fold_block` → `doc.find_block(id)`,后者从头递归线性搜索全块表。
- **Problem:** 千块文档每帧约 50 万次比较(数 ms),3000 块再乘三倍;WYSIWYG 编辑页一打开就每帧跑,与视口无关。而 `is_source_fold_block` 用 `find_block` 只是取回**迭代中那一块自己**的 `kind`——查找完全多余。
- **Fix:** 把 `is_source_fold_block(doc, id)` 改成直接收 `&Block` 判 `kind`,循环体内零查找:O(N²)→O(N),约 -3 行。
- **If we skip:** 大文档编辑页帧成本随块数平方增长,以后只会更慢。

**2. 查找高亮对全部命中逐个量测,视口裁剪在量测之后**(`crates/aimio-app/src/richtext/find.rs:160-200`)
- **What:** 查找条打开期间每帧对**每个命中**构造 `DocPos`(含两次 `path.clone()`)调 `query::selection_rects`(块定位+逐行文本量测),量测完才按 `rect.y` 判视口。
- **Problem:** 常见词在长文命中数百上千,每帧做数百次全量测,视口外照样付费;`out.len() >= 4096` 上限在量测之后才生效。
- **Fix:** 帧首建一次 块id→(y,y+height) 表,命中先按所在块几何预筛,视口外的块直接 `continue`(顺带省掉两次 `path.clone()`)。
- **If we skip:** 查找是高频功能,命中越多每帧越卡,用户感知为「开查找就掉帧」。

**3. `modified_since` 防覆盖防线只有放行分支有测试**(`crates/aimio-workspace/src/document.rs:123-131`;测试 `document.rs:261-280`)
- **What:** 外部修改检测(审计 18·3):磁盘 mtime 与载入基线不一致时拒绝保存覆盖,防止外部改动被旧内容静默冲掉。
- **Problem:** 现有测试只断言「基线缺失/读不到 mtime/相同 mtime」三个放行分支;「mtime 变了 → 返回 true」的拒绝正例零断言——防线失效时现有测试全绿。
- **Fix:** 补一个用例:载入后 `file.set_modified` 或重写文件,断言 `modified_since == true`。约 +8 行。
- **If we skip:** 这条防线是唯一拦住「外部编辑器改动被覆盖」的闸门,回归只能靠丢数据发现。

**4. `DocumentColors` 约 18 个镜像字段零读取,靠 `#[allow(dead_code)]` 压警告**(`crates/aimio-app/src/preview/document_theme.rs:105-141`)
- **What:** app 侧逐字段镜像核心 `render::colors::DocumentColors`(32 字段 + `from_core` 拷贝),实际绘制只读 text/caption/code_line_number/syntax 等少数几个。
- **Problem:** Q-218 删掉 `diagram_theme.rs` 后,marker/quote_border/divider/task_*/image_shadow/code_header_*/code_pill_*/inline_*/table_* 等约 18 个字段全仓(含测试)零读取,整结构体还挂着 allow 掩盖。
- **Fix:** 删零读字段与 `from_core` 对应行,去掉 allow;后续页面要用再加回(核心真源仍在)。约 -30 行。
- **If we skip:** 每次核心调色板改字段,app 侧都要同步改一堆没人读的镜像。

**5. 5 个死导出:全仓含测试零调用**(`crates/aimio-markdown/src/media/image/decode.rs:205`、`media/image/remote.rs:141`、`media/image/cache.rs:420`、`typeset/cache.rs:296,300`)
- **What:** `decode_bytes`(自注「测试/兼容入口」,实际测试也不用)、`RemoteImageService::is_pending`、`local_entry`、`LayoutCache::math_cache()`、`diagram_cache()`。
- **Problem:** pub 导出编译器不报 dead_code,但调用点为零;math/diagram 缓存同 crate 内直接走字段,getter 是残留。
- **Fix:** 删 5 个函数(约 -20 行);`decode_bytes_scaled_raw` 有内部调用,保留。
- **If we skip:** 新人会把它们当公共 API 依赖,越晚删越难删。

**6. 三份 `same_path` / 两份路径折叠实现,改口径要改三处**(`crates/aimio-gallery/src/index.rs:435` vs `crates/aimio-translate/src/export.rs:9` vs `crates/aimio-workspace/src/path.rs:100`;折叠复制在 `translate/src/view.rs:126` `fold_path_text` vs `workspace/src/path.rs:53` `folded_path`)
- **What:** 「归一 + canonicalize 兜底」的同一性判定在 gallery 与 translate 各有一份近似副本(前者多一层非 Windows 的 ASCII 补折叠);workspace 版是刻意不做 IO 的轻量版;`\\?\`/UNC 还原+折叠逻辑在 translate 与 workspace 各写一份,path.rs:51 注释自认「同口径」。
- **Problem:** 审计 36·19 的「`None == None` 不算同文件」语义已修进两份副本;下次改口径(如远端大小写语义)容易只改一处。
- **Fix:** 把「归一 + canonicalize 兜底」的 `same_path` 收进 `aimio-workspace::path`(gallery/translate 改引),`fold_path_text` 并入 `folded_path`;workspace 无 IO 版保留并已在注释区分。约 -25 行,顺带删掉 translate 里的私有复制。
- **If we skip:** 路径同一性口径继续三处漂移,缓存桶与宫格判定可能对同一文件给出不同答案。

## Nice to have

**7. update 下载 `.part-*` 崩溃残留无清扫**(`crates/aimio-update/src/download.rs:50-56`)
下载中断进程即留下 `.part-` 文件,无启动清扫(config 侧有 `sweep_temp_files` 同款先例)。当前安装包更新 UI 未接线(Q-098 已登记 backlog),**接线时顺手**在下载目录先清旧 `.part`,几行。

**8. `bg_pool` 任务 panic 消息被完全丢弃**(`crates/aimio-app/src/bg_pool.rs:56`)
完成标记经 Drop 正确置位(有专测「panic 也放行在途登记」),行为无 bug;但 panic 原因零留痕,现场问题只能靠复现。加一行把 panic 消息送 `debug_log`/eprintln 即可。

**9. `folder_accessed` 无上限且持久化进配置**(`crates/aimio-config/src/gallery.rs:88,133-135`)
每进入一个目录插一条,无过期/无上限,跨会话单调增长;千级目录浏览后 config 膨胀几十~几百 KB 并拖慢 `recent_map` 重建。加保留窗口(如只留最近 N 条/过期半年)可封顶。

**10. `workspace_root_for` 与 `workspace_root_for_normalized` 同构骨架**(`crates/aimio-workspace/src/path.rs:208-239`)
同为「过滤 + 最长前缀 max_by_key」,仅 canonicalize 之差;可抽共享骨架。可与发现 6 同轮做,约 -8 行。

## 其余更小的项(未编号,合计约 20 处)

- 代理扫出的其余每帧小分配(侧栏行模型每帧重建 `sidebar.rs:71-186`、右键菜单未打开也每帧建 18+ 个 String `editor/view/mod.rs:218-227`、宫格时间列每行重复 `format_time` `gallery/list.rs:511-551` 等)属 immediate-mode 既有风格,单项微秒级,不占编号;若未来某页实测掉帧再按点回修。
- `typeset/cache_window.rs:43-50` `ui_signature` 每帧排序+哈希:代码注释已量化「3000 块 0.1-0.3ms/帧」,知情决策,不动。
- `scroll_sync.rs:155-170` `byte_to_anchor` 最坏 O(n²)(连续不可见块×全表 position):仅分栏+同步开启触发,典型线性微秒级,不列。
- `locale.rs:7` 既有 TODO(语言清单无编译期联动)沿用,不重复报。
- 37 号编号 12(`projection.rs` 参数 struct,可选)仍留待单独 Q,本轮不重复。

## 已核实无问题的重点链路(留档)

- **Q-218 全部改动复核等价**:`path.rs` 下沉有边界测试(兄弟前缀/盘根/`..`);`motion` 合并(fold=原 panel 同档、hover 保留快档、scroll 双档合一)行为不变;`menu_system_controls::opened` 去重、`anchor_overlay` Hash 键、`links` 归约、`style_key`/双 `version` 删除均无残留引用。
- **写盘链路全原子**:原文保存/另存(`workspace/save.rs` → `config/atomic.rs` 唯一临时名+fsync+rename+崩溃清扫+并发测试)、译文缓存(`translate/cache.rs:217-225`)、目录节点(`dir_view.rs:445`)、下载(`update/download.rs` sha256 增量+大小上限+资产名路径防御)、图片缓存(`remote_image.rs` SSRF/逐跳重定向/20MB 上限)。
- **platform IPC**(`platform/src/lib.rs`):固定名管道 `\\.\pipe\Aimio-MD-single-instance`,128KB 截断、坏 UTF-8 整条丢弃、`PIPE_REJECT_REMOTE_CLIENTS`、空连接不杀监听线程,均有测试;消息仅当路径打开,风险面与资源管理器命令行同级。
- **密钥处理**:Bearer 标准头(`openai.rs:253-254`),无日志/错误拼接;明文存配置为既有取舍(`key_env` 环境变量可替代)。
- **后台纪律**:settings 探测/模型目录、translate 会话、侧栏扫描/缩略全部 `std::thread`+`mpsc`+`ui.waker`,UI 帧只收割;死通道复位有测试(审计 18·9);「循环内 IO/锁」全仓零命中。
- **缓存与预算**:remote 图片 LRU 字节预算、缩略 128 篇/12MB、排版块缓存、`dir_cache` LRU、quick_open 索引双键缓存,均有测试;`rescan` 后台线程+代次丢弃。
- 更新链路(download/version/install)全仓零 UI 调用 = roadmap Q-098 已登记的「逻辑层就位、UI 未接」,非死代码;version.rs semver 规则测试完备。

## Verdict / Lean / Not checked

Verdict: 健康度高——无 Must 级;写盘/网络/IPC/密钥四条高风险链路防御齐全且多有测试。优先修编辑页两条每帧超线性(发现 1/2,都有近乎免费的修法)与 `modified_since` 拒绝正例测试(发现 3);发现 4~6 是 37 号清理轮的余波,可并成一个删除/合并 Q;7~9 低危择机。

Lean: `net: -80 lines, -0 deps possible.`

Not checked: `aimio-markdown` 的 semantic/typeset/scene/render 内部算法正确性(36 号刚全量审过,本轮只抽查 parse 兜底与缓存注释)、richtext 编辑事务与撤销大块、`third_party/cpui` 上游快照、`docs/` 内容、`installer/*.iss` 与 `scripts/`、实机 UI/性能实测;未运行构建/测试/门禁(只读审计,留作修复轮门禁)。

## 更新记录

- 2026-12-27:初稿(基线 `48df7f8`;只读静态审计;Should 6 + Nice 4 共 10 条编号项 + 未编号小项;汇总约 -80 行 / -0 deps;本轮新增覆盖:update/config/platform/translate 导出与密钥/gallery transition/quick_open 全量,及 Q-218 diff 逐文件复核)。
