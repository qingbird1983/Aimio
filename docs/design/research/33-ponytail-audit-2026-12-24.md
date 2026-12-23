# 33-全仓健康审计(ponytail-audit,2026-12-24,Phase-19/Q-194~Q-197 之后)

- 状态:定稿
- 日期:2026-12-24
- 关联:[research/28 上一轮](28-ponytail-audit-2026-12-22.md) · [roadmap 看板](../roadmap/00-roadmap.md) §1/§3 ·
  [Q-197 方案](../plans/q-197-cpui-syntax-compliance.md) · [ADR-0019 媒体引擎](../adr/) · roadmap §3.1 代码卫生/远程图解码条目
- 何时读:建下一批修复 Q 行认领发现时;复查 Q-197 大改与 Q-196 图片管线现状时
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。范围:当前 `main`(`004b9b3`)
  全仓 125,895 行(产品代码 93,015 行);重点 = 自上轮基线 `50e12b0` 以来的 66 提交、403 文件
  (+30.6k/−13.2k):Q-194 焦点恢复、Q-195 目录栏、Q-196 图片/SVG 渲染、Q-197 cpui 语法对齐(大量
  app 改动)、aimio-cli 新 crate(~3.1k 行)、config recent 拆分、richtext 门面并入;另做代码卫生
  backlog 全仓重扫。上轮已覆盖且未改动的区域(排版/解析/翻译会话主体)只抽验不重审。
- 证据:本轮实地运行 `cargo fmt --all -- --check` 通过、`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings` 通过、`cargo test --workspace --locked --offline` **992 通过
  0 失败**、Git Bash `scripts/check-size` 通过(既有 briefs/tmp 两提醒)、`scripts/check-secrets`
  通过(332 文件)。发现均为代码审查推导,关键发现(1/2/3/5/6/7)经独立第二读者逐行交叉核实;
  未做运行复现、未实机操作 UI。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读器,Rust 写就,
跑在 CPU 渲染 immediate-mode `cpui` 之上。打开 Markdown,提供源码/分栏/预览三布局与自研渲染管线
(解析→语义→排版→场景四层,媒体引擎已沉入核心),逐段调用免费源或 OpenAI 兼容模型翻译并做块级
缓存,可导出 `.zh.md`;文档库提供宫格/列表两种视图、根视图与目录栏;另有 `aimio-core` 无头 CLI
(parse/document/layout/scene/validate 等命令,JSON envelope)。**本轮假设负载**(同 audit 23/27/28):
单人单进程、个人库几百~几千篇 `.md`、文档 ≤100k 字符、千级条目目录、本地文件为主但工作区可能含
SMB/UNC/映射网络盘;多编辑器协同改同一文档仍是真实工作流;远程图片(含 GIF)文档是正常输入。

## Must fix

**1. 移除工作区按字符串前缀清理配置,误删「路径互为前缀的兄弟工作区」的排序覆盖与访问记录**
(`crates/aimio-app/src/workspace/sidebar/mod.rs:77-85`,配合 `crates/aimio-config/src/gallery.rs:96-100`)
- **是什么:** `remove_workspace` 对 `folder_sorts`(每目录排序覆盖)与 `folder_accessed`(每目录访问
  时间)做 `!key.starts_with(&root_key)` 清理并立即落盘;`root_key` = `folder_key(root)`——去 `\\?\`、
  斜杠统一、ASCII 小写的**纯字符串,末尾无分隔符**。
- **问题:** 字符串前缀 ≠ 路径前缀:`d:\data` 是 `d:\database` 及其全部子目录键的字符串前缀。移除
  `D:\data` 工作区会把**另一个仍在用的工作区** `D:\database` 的所有排序覆盖与访问记录一并从内存和
  config.json 删除,静默且不可恢复。同函数下方 `recent_workspaces` 的清理(:87-89)用的是组件级
  `strip_path_prefix`——同一函数两种口径,证实此处本意是路径前缀。此为 Q-185 修复审计 28·3 时
  引入的回归(`notes`/`notes-backup` 这类命名下必触)。
- **修法:** 清理前按 `strip_path_prefix` 组件级判定:`folder_sorts.retain(|key, _| { /* 反解或
  逐键 strip */ })`;最直接的是改为对 map 键构造 `Path` 后用 `strip_path_prefix(key_path, root)`
  判定(folder_key 只做了大小写/斜杠归一,`strip_path_prefix` 本身大小写不敏感、逐组件,可直接对
  原路径用)。补一条「移除 `D:\data` 不影响 `D:\database` 记录」的失败即红测试。
- **不修会怎样:** 多工作区用户移除其一,兄弟工作区的目录排序/访问时间永久丢失。

**2. 注入式远程图片缓存无预算、无释放,会话内存无界增长;远程图「变宽升级」链路同时死路**
(`crates/aimio-markdown/src/media/image/cache.rs:31,57-63,74-79`;注入点
`crates/aimio-app/src/workspace/reading_base/mod.rs:225-233` 与 `crates/aimio-app/src/richtext/mod.rs:340-346`;清理缺口 `crates/aimio-app/src/md_base/remote.rs:59-62`)
- **是什么:** `ImageCache.remote: HashMap<String, Rc<ImageContent>>` 只增不删(`set_remote_image`
  无预算无淘汰;`clear_local`/`reset_for_width` 都不动它)。远程图就绪时 app 把内容注入此 map,
  `remote_image()` 先查注入 map。持有缓存的 `base_reading`/`rich_editor` 是 App 启动创建、跨文档
  存活的单例;切文档时 `RemoteImages::clear()` 只清 `service`+`pending`,注入 map 从未被清。
- **问题:** 三层后果。① `RemoteImageService` 的 16/64MiB LRU 淘汰后,注入 map 的 `Rc` 仍持像素
  `Arc`,内存释放不掉——会话内浏览含远程图(尤其远程 GIF,单帧集可达 64MiB)的文档,内存随浏览
  单调增长直到退出;② 升级死路:注入命中后 `resolve_image_node` 不再登记 `media_request`,
  `needs_upgrade` 链路失去输入,拉宽窗口后远程图保持首解宽度;③ 即使 service 层拿到高清内容,
  `set_remote_image` 对已存在 URL **拒绝覆盖**且不清块缓存,升级内容被丢弃。
- **修法:** 切文档/清文档时对注入 map 一并置换或清空(`ImageCache::clear()` 语义扩为含 remote,
  或加 `clear_remote()` 挂进现有 `switch_to`/`clear_document` 清理点);`set_remote_image` 改覆盖
  语义(同 URL 新内容替换并返回 `true` 触发下帧重排);升级链路恢复:注入命中但请求宽度大于
  缓存条目 px 时仍登记 media_request。
- **不修会怎样:** 长会话浏览远程图文档内存单调上涨不回落;放大窗口远程图永久糊,与本地图行为
  (有重解码路径)不一致。

**3. 上一代图片缓存复用判定用逻辑宽度而非位图宽度,拉宽窗口后本地/SVG 图片永久变糊**
(`crates/aimio-markdown/src/media/image/cache.rs:104-111`)
- **是什么:** `reset_for_width` 后两级查找的 carry 判定是
  `content.size().0 >= request.max_px || content.size().0 < *old_px`;`ImageContent::size()`
  (`media/image/mod.rs:103-105,134-139`)返回的是**原图逻辑尺寸**(布局口径),不是解码存储的
  `pixel_size().0`。
- **问题:** 原图逻辑 5000px 的图先按 `max_px=800` 解码(存储 800px);窗口拉宽后 `max_px=1400`,
  当前代 miss → carry 判定 `5000 >= 1400` 为真 → 复用 800px 位图,与注释意图(「位图宽度已满足
  新上限」)相反。SVG 同理(logical = SVG 声明尺寸,存储 = 光栅宽;carry 后连进程级 SVG 缓存里
  更大的光栅都不会被查找)。GIF 分支按画布解码无缩放,不受影响。
- **修法:** 比较对象改 `pixel_size().0`(一行);补「小解码 + 拉宽 → 重解码更大位图」的回归测试
  (正是缺此测试才漏掉)。
- **不修会怎样:** 分栏切换/最大化/调大字号等任何使 `max_px` 增大的操作之后,图片以旧低分辨率
  位图拉伸显示,且宽度不再变化就一直是糊的。

## Should fix

**4. 解码失败图片的 `image_error` 不查缓存,每次块重排重新读盘/解码**
(`crates/aimio-markdown/src/media/image/cache.rs:135-156`;调用点 `crates/aimio-markdown/src/typeset/images.rs:105`)
- **是什么:** `load_image` 把失败结果负缓存为 `None`(键命中快速返回),但 `image_error` 为取错误
  文案每次都重新走 `load_file_scaled_raw`/`decode_data_url_scaled`,不查任何缓存。
- **问题:** 文档含损坏图片或超限 data URL 时,每次整篇重排(改宽、主题切换、缩放、块内容变化)
  都对该文件重复完整解码一次,只为生成一条占位文案;SVG 还要重新 `parse_tree`。
- **修法:** 给 `ImageCache` 加错误负缓存(如 `errors: HashMap<(u64,u32), ImageError>`),
  `load_image` 失败时记录,`image_error` 先查表;宽度变化清代时同步清。
- **不修会怎样:** 坏图文档连续拖宽窗口时每帧叠加一次无效解码,可感知卡顿。

**5. GIF 帧矩形无画布钳制,损坏 GIF 的 disposal 清除与合成越行写像素**
(`crates/aimio-markdown/src/media/image/decode.rs:297-300,305-313,356-364`)
- **是什么:** `decode_gif` 直接采用帧声明的 `left/top/width/height`(GIF 文件可声明超出逻辑画布
  的矩形);disposal 路径 `clear_rect` 的行内 `end` 不钳到行尾——`left+fw > width` 时
  `canvas[start..end].fill(0)` 跨过行边界,把**下一行开头**一并清成透明;合成路径逐像素
  `target+3 < canvas.len()` 只防越界 panic,`left+col >= width` 的像素会绕写下一行。
- **问题:** 构造/损坏的 GIF 逐帧污染画布,显示为错位透明条纹;不崩溃、不越内存界。
- **修法:** 帧矩形先钳到画布(`x0 = left.min(width)`、`x1 = (left+fw).min(width)`,空区间跳过),
  `clear_rect` 与合成循环共用钳制结果。
- **不修会怎样:** 只有损坏文件受影响(视觉错位),鲁棒性缺口,修法两处共 ~6 行。

**6. 根视图 Exit 转场锚点的排序 lookup 与真实渲染不一致,「最近访问」排序下回根收缩进错误卡片**
(`crates/aimio-app/src/gallery/breadcrumb.rs:235-240`;对照 `crates/aimio-app/src/gallery/data.rs:106-118`)
- **是什么:** 按住面包屑回根视图时,`roots_exit_anchor` 独立调 `workspace_entries(..., &|_| None)`
  算卡片序号;而真实渲染走 `roots_entries`,lookup 是 `recent ∨ folder_accessed` 并写入
  `entry.accessed` 参与排序。
- **问题:** 全局排序为「最近访问」时锚点侧所有条目 accessed=None、按平局规则(标题)排序,与渲染
  顺序不同 → 旧画面收缩到错误卡片中心。非父路径的 `exit_anchor`(:284)用带 lookup 的
  `entries_under`,口径正确——只有根视图这条路径漏了。
- **修法:** `roots_exit_anchor` 改用与 `roots_entries` 相同的 lookup(可抽共享 helper 或直接传
  `recent_map`/`folder_accessed` 的组合闭包),保证锚点序 = 渲染序。
- **不修会怎样:** 「最近访问」排序下按住「资料库」段返回,转场方向感错位(纯视觉,不崩溃)。

**7. 正文跳转动画目标无上界钳制,末段动画被误判为用户滚动而硬着陆**
(`crates/aimio-app/src/workspace/reading_base/shell.rs:56,103`;对照 `crates/aimio-app/src/workspace/outline.rs:358`)
- **是什么:** 目录/脚注跳转把目标块坐标直接作为 `set_scroll_offset` 目标,只有 `.max(0.)` 下界;
  cpui 内部会把写入值钳到可滚动范围,但 `last_written` 记录的是**未钳制值**,下一帧
  `interrupted()` 拿实际 offset 与之比,容差仅 24px(`scroll_motion.rs:12`)。
- **问题:** 目标块位于文档末尾约一个视口内(top 超出 max_offset > 24px)时,easeOutCubic 尾段某帧
  写入值超界,读回偏差超容差 → 动画整个丢弃、`jump_row` 清空;终点位置仍正确,但尾段被砍成硬着陆。
  outline 跟随动画同场景做了 `target.clamp(0., max_offset())`,两处不对称,证实是遗漏。
- **修法:** `maybe_start_jump` 与校正路径(:103)对 target 加 `min(max_offset)` 钳制(与 outline 同
  口径);补「末尾标题跳转全程动画」回归测试。
- **不修会怎样:** 点击文档末尾约一屏内的标题,跳转在 ~90% 进度骤停,手感像 bug。

**8. 长函数批次:非测试 200+ 行 28 个,4 文件贴 600 行门禁顶;backlog 记录需勘误**
(`crates/aimio-markdown/src/scene/build.rs:92 build` 505 行、`media/math/tex/table.rs:19 lookup` 488、
`media/diagram/flow/graph.rs:97 build` 448、`crates/aimio-app/src/richtext/context_menu.rs:116 render` 416、
`workspace/reading_base/overlay.rs:48 layers` 374 等)
- **是什么/问题:** 全仓静态扫描(括号深度解析,3,967 函数体):非测试 >200 行 **28 个**(测试另备案
  6 个,最长 fuzz_seed 520)。文件贴顶:`gallery/transition.rs` 599、`aimio-editor/src/model.rs` 599、
  `scene/build.rs` 596、`boot.rs` 593——Q-197 后贴顶压力从 1 个(app.rs,已拆)变为 4 个。
  **backlog 勘误:**`typeset/blocks_table.rs layout_table` 经上轮后批次重构已从 ~460 缩到 **265 行**,
  roadmap §3.1 的 ~460 记录过时;`scene/build.rs build` ~500 记录仍成立(实为 505)。
- **修法:** 沿用既定口径按「一个函数一提」分批:优先 450+ 三个(build/lookup/graph build)与 4 个
  599/596/593 贴顶文件的外移;更新 roadmap §3.1 该行数字。
- **不修会怎样:** 600 行门禁红线下轮功能即破;超大函数难测难改的阅读成本持续增长。

## Nice to have

**9. `outline_follow` 跨面板卸载残留,切回文档可能瞬跳过期目标**
(`crates/aimio-app/src/workspace/outline.rs:58-63,372-398`)
- 面板停渲染(切主页/设置)时无分支清跟随动画状态,而 cpui 侧动画条目因未被引用已被 prune;
  0.2s 窗口内切走再切回,可能以 t=1.0 瞬跳到过期 target 或被误判用户滚动丢弃。影响有界(目标
  本就是动画终点)。修法:表面切换处与文档切换同款清 `outline_follow`;或对该状态做「离开表面
  即失效」标记。

**10. `RemoteImageService` 的 "LRU" 实为插入序 FIFO,与注释语义不符**
(`crates/aimio-markdown/src/media/image/remote.rs:81-91,146-201`;对照 `svg/mod.rs:160-163`)
- `lookup` 是 `&self` 不 touch tick,tick 仅插入时更新,淘汰 `min_by_key(tick)` 退化为 FIFO:
  早期插入、当前仍在屏的条目可被后来者挤掉反复重解码。当前唯一消费路径(发现 2 的注入 map)
  多数场景屏蔽了此行为。修法:淘汰改查最近使用需把 `lookup` 借用改内部可变性,或最小改动是把
  文档注释与变量名改诚实(FIFO 预算)——二选一,不掩盖语义。

## 其余更小的项(未编号,5 项)

- 磁盘缓存远程图与 data URL 的解码在 UI 线程同步执行(`md_base/remote.rs:103-122` 首帧批量)——
  roadmap §3.1「远程图与 data URL 后台解码」已登记,不重复编号;修复发现 2 时若动注入路径可同批。
- `aimio-i18n/src/locale.rs:7` 已有 TODO:新增语言需手动同步 COUNT/ALL/tag/native_name,无编译期
  联动(已登记,随 i18n 批次收)。
- `#[allow]` 全仓 87 处:71 处 `too_many_arguments`(排版/绘制 API 系统性既有风格,登记豁免即可)、
  11 处 `dead_code`(10 处有注释登记;`aimio-config/src/model.rs:181 ConfigV1.version` 无注释,
  审计 28 已验证 serde 反序列化需要,建议补一行注释)。
- `examples/wysiwyg_lab`(1,640 行)自述「Q-194 后仅供留档、不再接入真实宫格」——留档定位写进
  README 或移除,避免误当活示例。
- `check-size` 提醒 briefs 82(软上限 30)、tmp 224(软上限 20)——治理面既有限制,按惯例待沉淀
  清理,不计入本报告发现。

## 验证过没有问题的方面(摘要)

- **门禁与测试**:fmt / clippy `-D warnings` / 全量测试 992 通过 0 失败 / check-size /
  check-secrets,本轮实跑全绿。
- **aimio-platform(Q-194)**:focus 消息与路径复用同一管道协议、分类正确(有测试);监听线程
  空连接不断活(审计 20·6 回归测试在);`PIPE_REJECT_REMOTE_CLIENTS` + 128KiB 消息上限 +
  失败句柄不拦用户;waker 单次登记;最小化时经 `update` 轮询的口径正确。
- **aimio-cli(新 crate)**:16MiB 输入上限双保险(metadata 预检 + `take` 限读)、UTF-8 校验带
  `valid_up_to`、`--output` 同目录临时名 + rename 原子写、非有限浮点降级 null、命令边界
  `catch_unwind`、全部 3,067 行零 `unwrap/expect/panic`;viewport/字号/行高参数校验齐全。
- **aimio-update(抽验)**:安装包下载三重上限(资产元数据预检、Content-Length 超限拒绝不降级、
  pump 累计超限中断)、流式 sha256、临时名 + rename、资产名拒路径分隔符;`run_installer` 只
  spawn 不等待,退出后安装器继续运行。
- **保存与文件操作**:外部修改 mtime 检测拒绝覆盖(审计 18·3 保持在);失败保 dirty;删除只走
  回收站;改名/移动前先 flush 译文缓存再迁移,`cache_file` 按新路径重建(幻影复活防护有测试);
  混合大小写路径变体跟随(有测试)。
- **SVG 引擎(resvg)**:4MiB 输入 / 单边 4096 / 总像素 8M / 2× 倍率上限,NaN/零尺寸拒绝,
  `Pixmap::new` 失败守卫;32MiB LRU 逐出 + `len>1` 保底;`resolve_string` 返回 None 拒绝本地文件
  引用(有测试);预乘→非预乘转换对 a=0/255/中间值三态正确;warm 与 render 复用判定一致。
- **远程状态机核心**:预算记账 saturating 且删除路径对称、淘汰循环必终止、oversized「至少留一条」
  已登记、inflight 计数由线程侧自减、URL 去重靠 pending map;失败无重试是已接受语义。
- **缩略图管线**:generation 令牌取消旧线程、rx 断连清理 inflight、收割按当前任务过滤、mtime
  校验 1s 节流 + stale marks 防覆盖新结果;`ThumbStore` 记账一致、缩放数学 `max(1.)` 防除零。
- **Q-197 动画与状态**:`animate_with` 全量核查——全部 0→1 归一化进度 + 固定时长,cpui 侧
  `progress.min(1.0)` 保证收敛,无永不结束动画;无动画中间值写入配置;`Presence`/自研 segmented/
  `ui/motion/layout.rs` 删除后全仓零引用;转场四槽位与位图在所有终止路径释放;`grid_window`
  下溢钳制完整且有边界回归测试(0193f0e)。
- **lightbox / quick_open / 大纲**:hot widget 判定防误关、hi-res 后台线程弃 channel 兜底、滚轮
  不透传有回归测试;quick_open take/restore 对称、钳制正确;大纲空文档全短路、切文档全量重置。
- **上轮(审计 28)遗留复核**:发现 5 快照滚动——列表与宫格分支的 `scroll_off` 均已在
  `SnapshotState` 计算并在渲染端消费,该项完整修复;发现 3 的 folder maps 清理已在(但引入
  本轮发现 1 的前缀口径回归);发现 10 的 `model_tests.rs` 孤儿副本已删,存活副本经 `#[path]`
  正常挂载;全仓 md5 相同文件对 **0**,src 下 29 个 test 文件全部接线无孤儿;发现 13 的
  `layout_table` 已缩至 265 行(勘误见发现 8)。

Verdict: 仓库整体健康——门禁与全量测试全绿、Q-197 大改没有引入状态机/动画回归、新基建
(aimio-cli / 平台焦点 / 更新下载)质量扎实;但媒体管线与一处上轮修复回归带来三个 Must:
工作区配置误删(1,数据丢失)、注入式远程缓存内存无界(2)、图片复用判定用错宽度(3,永久糊)。
先修 1(改为组件级前缀,小改 + 一条回归测试),2/3 同在 `media/image/cache.rs` 可一个 Q 批收;
4~7 随批,8 按既定「一个函数一提」节奏;9/10 顺手。发现清单供建 Q 行认领。

Lean: 无纯删除批次(上轮 -714 行已收);本批修复以小改为主, -0 依赖可能(resvg 为必要新增)。

Not checked: `third_party/cpui/` 内部未重读(0.4.3 快照 0 补丁,Q-170/Q-197 已实机验收;本轮只
引用其钳制/动画收敛语义佐证);`preview/math` 布局与 tex 命令表、`mermaid` 几何/路由、`highlight`
词法表未逐行(多轮审计未报且本轮无改动迹象);`aimio-cli` 的 `schema.rs`(549 行)与 `ast.rs`
仅做了 panic 面扫描未逐行(纯 JSON 构造、零 unwrap);`.ftl` 文案、`installer/*.iss`、`examples/*`
(除卫生统计)未审;所有发现未做运行复现(错位/硬着陆等为代码推导结论);未实机操作 UI、未实测
SMB 网络盘与远程 GIF 大文档的真实内存曲线;`docs/` 文档内容本身未审。

## 更新记录

- 2026-12-24:初稿(基线 `50e12b0`..`004b9b3` 66 提交深审 + 代码卫生 backlog 全仓重扫;
  10 条编号发现,Must 3 / Should 5 / Nice 2;发现清单供建 Q 行认领;含 backlog §3.1
  `layout_table` 行数勘误)。
