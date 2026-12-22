# 28-全仓健康审计(ponytail-audit,2026-12-22,Phase-16 之后 + 代码卫生专项)

- 状态:定稿
- 日期:2026-12-22
- 关联:[research/27 上一轮](27-ponytail-audit-2026-12-21.md) · [roadmap 看板](../roadmap/00-roadmap.md) §1/§3 ·
  [Phase-16 方案](../plans/phase-16-gallery-list-view.md) · 代码卫生 backlog(roadmap §3.1)
- 何时读:建下一批修复 Q 行认领发现时;复查 Phase-16 新代码(`50e12b0`)与代码卫生 backlog 现状时
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。范围:当前 `main`(`50e12b0`,
  Phase-16 已提交)全仓约 99k 行;重点 = Phase-16 全部新增/改动(列表视图/排序/菜单子菜单/转场收尾/
  侧栏拆分,上一轮审计未覆盖)+ 代码卫生 backlog 条目的全仓重新静态扫描(长函数/死状态/重复代码/
  未用入口)。此前多轮审计已覆盖的 preview/md_image、mermaid、translate、update、config 原子写等
  本轮只抽验不重审。
- 证据:本轮实地运行 `cargo fmt --all -- --check` 通过、`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings` 通过、`cargo test --workspace --locked --offline` 86 target
  970 通过 0 失败、Git Bash `scripts/check-size` 通过(2 项本地目录提醒:briefs 73>30、tmp 157>20)、
  `scripts/check-secrets` 通过(278 文件)。发现均为代码审查推导并经第二读者交叉核实(触发条件见各条),
  未做运行复现、未实机操作 UI。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读器,Rust 写就,
跑在 CPU 渲染 immediate-mode `cpui` 之上。打开 Markdown,提供源码/分栏/预览三布局与自研渲染管线,
逐段调用免费源或 OpenAI 兼容模型翻译并做块级缓存,可导出 `.zh.md`;文档库提供宫格/列表两种视图与排序。
**本轮假设负载**(同 audit 23/27):单人单进程、个人库几百~几千篇 `.md`、文档 ≤100k 字符、千级条目目录、
本地文件为主但工作区可能含 SMB/UNC/映射网络盘;多编辑器协同改同一文档仍是真实工作流。

## Must fix

**1. 列表行缓存每帧失效,列表模式每帧全量重建排序**
(`crates/aimio-app/src/gallery/list.rs:52-59`、`crates/aimio-app/src/gallery/rebuild.rs:43-69`)
- **是什么:** `rows_for` 命中缓存时 `take()` 把行 Vec move 走、缓存槽变 `None`,由渲染方在帧末 `store_rows`
  放回。宫格路径有这个放回(`gallery/mod.rs:112` 空态、`:303` 正常末尾),列表渲染入口 `list::render`
  **没有任何 `store_rows` 调用**(全文件 grep 零命中)。
- **问题:** 列表模式下帧 1 命中缓存取走行,帧 2 缓存已是 `None` → miss → 重走 `entries_for` →
  `entries_under_sorted`(每目录 `entry_with_front` 克隆全部直接子项 + 排序)→ 顶层 `sort_entries` 全排序
  → `recent_map`(BTreeMap 重建)→ `list_rows`(克隆每行 path/name)。千行目录每帧 O(N log N) 比较加
  千次堆分配,Phase-16 的行缓存形同虚设;与发现 8 叠加时重建成本更高。
- **修法:** `list::render` 帧末(滚动偏移写回之后)加一行 `crate::gallery::rebuild::store_rows(app, rows);`,
  与宫格对称。一行改动。
- **不修会怎样:** 列表视图的低内存、流畅卖点在 CPU 渲染下被每帧排序抵消;千项目录可感知掉帧。

**2. 宫格/列表缓存键不含 recent 状态:「最近访问」排序在「打开文档 → 返回」主流程下不更新**
(`crates/aimio-app/src/gallery/rebuild.rs:14-40`、`crates/aimio-app/src/gallery/data.rs:61-72,174-182`、
`crates/aimio-app/src/workspace/document.rs:272-273`)
- **是什么:** 卡片与行缓存键 = (目录, scan_epoch, 语言, 生效排序)。条目 `accessed` 字段装配时读
  `config.recent`(文档打开记录)与 `config.gallery.folder_accessed`(目录访问记录);打开文档
  (`remember_document`)与进目录(`remember_access`)只更新这两个配置,**不清两个缓存槽、不触发重扫**。
- **问题:** 切到「最近访问」排序 → 点击 a.md 打开 → 返回宫格:目录/epoch/语言/排序全命中缓存 →
  a.md 仍停在旧位置、时间列还是旧值,直到下一次重扫(新建/删除/重启)才修正。进子目录再返回父目录同理
  (子目录的 accessed 已更新但父目录缓存命中)。Phase-16 核心能力之一在最高频使用流下表现为「不生效」。
- **修法:** 在 `remember_document` 调用点与 `remember_access` 里把 `gallery_cards`/`gallery_rows` 置
  `None`(导航/打开是低频操作,重建一次成本可接受);或缓存键追加 recent 代次。补一条「打开文档 → 返回 →
  顺序更新」的失败即红测试(正是缺此测试才漏掉)。
- **不修会怎样:** 用户按最近访问排序打开文档后回来,顺序纹丝不动,只能靠碰别的操作触发刷新。

## Should fix

**3. `folder_sorts` / `folder_accessed` 无界增长,移除工作区不清理**
(`crates/aimio-config/src/gallery.rs:86-88`、`crates/aimio-app/src/workspace/sidebar/mod.rs:49-69`)
- **是什么:** 每进入一个目录就向 `folder_accessed`(BTreeMap,key = 完整路径)插一条,`folder_sorts` 同理;
  对照 `recent` 有 `RECENT_LIMIT = 50` 截断,这两个 map 无上限无清理。`remove_workspace` 清了扫描态、
  译文缓存与宫格栈,但不清这两个 map(全仓无按前缀清理的调用点;同函数里 `expanded` 已有按前缀
  `retain` 的先例可照抄)。
- **问题:** 库含几千目录逐个浏览后 config.json 积累几千条长路径;移除该工作区后条目永久残留;此后每次
  保存都全量序列化这份单调膨胀的配置(在 SMB 配置目录上更明显)。roadmap 方案 §6 只登记过
  `folder_sorts` 堆积风险,`folder_accessed`(每次进目录都写,更易堆积)未登记。
- **修法:** `remove_workspace` 里按工作区前缀 `retain` 清两个 map;可选给 `folder_accessed` 加条数上限。
- **不修会怎样:** config.json 无界膨胀、保存变慢;已删工作区的目录结构永久留在配置里。

**4. 每次进入/返回目录都同步全量写盘配置**
(`crates/aimio-app/src/gallery/mod.rs:49-58`)
- **是什么:** `remember_access` = `set_accessed_at`(内存)+ 立即 `save_config`(全量 JSON 序列化 +
  fsync + rename,无去抖)。连续下钻或逐级面包屑返回,每步一次完整写盘。
- **问题:** `folder_accessed` 越大(发现 3)单次越慢;慢盘/网络盘配置目录上点文件夹有可感知停顿;写失败
  还在导航瞬间弹错误消息。改排序/改视图/打开文档本来就会 `save_config`,导航自身无需立即落盘。
- **修法:** 导航只改内存,持久化挂到伴随动作已有的 `save_config` 时机,另加帧尾防抖兜底
  (同 `settings/reading.rs::poll_save` 模式)。
- **不修会怎样:** 功能不受损,但每步导航一次多余 fsync;配置膨胀后放大为可感知卡顿。

**5. 转场快照忽略滚动位置:滚动后导航,旧画面跳回列表顶部**
(`crates/aimio-app/src/gallery/data.rs:113-162`、`crates/aimio-app/src/gallery/list_snapshot.rs:105-118`)
- **是什么:** `snapshot_state` 列表分支取 `rows[..take]`(从第 0 行起),`SnapshotState` 不带滚动偏移;
  `render_snapshot` 也从第 0 行画。宫格分支同款缺口(`entries[..take]`),列表把缺口带进新视图。
- **问题:** 列表滚到中部后点击某行/面包屑返回 → 帧首捕获的旧画面是列表头部,而用户眼前是中部 →
  转场开始瞬间画面从「中部」跳到「顶部」再淡出。每次滚动后导航都触发。
- **修法:** `SnapshotState` 增加 `scroll: f32`,capture 传 `app.gallery_scroll`;`render_snapshot` 行定位
  减去 scroll、break 条件改相对视口(宫格可后续同修)。
- **不修会怎样:** 滚动后导航的转场动画都带一次明显位置跳变,看起来像 bug。

**6. 空目录消耗 `gallery_scroll_reset` 但滚动值不归零,滚动位置跨目录残留**
(`crates/aimio-app/src/gallery/list.rs:54-59`、`crates/aimio-app/src/gallery/mod.rs:108-114,336`)
- **是什么:** `std::mem::take(&mut app.gallery_scroll_reset)` 在 `rows.is_empty()` 判断之前执行;空态
  提前 return 不执行 `set_scroll_offset` 也不写 `app.gallery_scroll = 0`;`render_empty` 不碰滚动值。
  宫格侧同款(列表复刻)。
- **问题:** 目录 A(滚到 5000px)→ 进空目录 B(flag 被消耗、`gallery_scroll` 仍 5000)→ 在 B 新建文档 →
  行出现那帧用旧 offset 做窗口化:`first = 104`、`end = min(..., 5) = 5`、`.take(5).skip(102)` 空迭代,
  **首帧不声明任何行(内容区空白)**,下一帧 cpui 钳制后才恢复;若残留值在范围内则新目录不从顶部打开。
- **修法:** 空态分支也归零:把 `take` 移到非空判断之后,或空态时 `app.gallery_scroll = 0`(两处同修)。
- **不修会怎样:** 经空目录中转的导航偶发一帧空白/滚动错乱,难复现难排查。

**7. 纯键盘/读屏用户无法展开子菜单**
(`crates/aimio-app/src/ui/menu_panel.rs:159` vs `:116-118`)
- **是什么:** 普通菜单项有 `row.focused() && (Enter || Space)` 键盘激活;子菜单父行只有
  `row.hovered() || row.clicked()`。焦点自动跟随在 `has_submenu` 行被跳过,子面板行也不参与键盘导航。
- **问题:** 键盘用户把焦点移到「仅此文件夹」父行按 Enter 无反应;无鼠标时整个目录级排序覆盖功能不可达;
  `aria_role=MenuItem` 的读屏用户同样卡死。与菜单其余部分(Up/Down/Enter/Esc 全套键盘支持)自相矛盾。
- **修法:** `Entry::Submenu` 分支补上与普通项相同的 `row.focused() && (Enter || Space)` →
  `hovered_submenu = Some(index)`。
- **不修会怎样:** 无障碍与键盘路径在 Phase-16 新功能上断裂;项目已有 aria 角色标注,行为却不支持。

**8. `entry_with_front` 每目录克隆并全排序全部直接子项,只为取第一份 `.md`**
(`crates/aimio-gallery/src/index.rs:34-64`)
- **是什么:** 为求「当前排序下的文件夹前纸」,把 `entry.children` 整体 map 成 `Vec<GalleryEntry>`
  (克隆 path/name 字符串)再 `sort_entries` 全排序,只为了拿第一个 File。旧实现只做一次 `find`。
- **问题:** 千目录工作区(平均几十子项)每次切目录/改排序/改语言 → 数万次分配 + O(Σc·log c) 比较,
  且与发现 1(每帧重建)叠加时每帧发生。排序语义只需要最小元素,不需要全排序。
- **修法:** 改一次遍历:对每个 File 子项用同一 `compare` 与当前最优比较保留最小者;layers 计数顺带完成,
  不分配 Vec。顺带 -15 行左右。
- **不修会怎样:** 大工作区切目录/排序出现可感知卡顿;它是重建路径上的最大成本项。

**9. 列表快照与实时行是两份手写近似实现,口径已漂移**
(`crates/aimio-app/src/gallery/list_snapshot.rs:105-118` vs `crates/aimio-app/src/gallery/list.rs:358-371`)
- **是什么:** 快照行图标 16px、字号 `theme.font_size`;实时行图标 18px、字号 `theme.font_size + 1`。
  宫格快照复用 `render_grid` 同管线,列表却重写了一套静态渲染(与实时行 10 个 8 行相同滑窗)。
- **问题:** 转场第一帧旧画面位图与被覆盖的实时页文本/图标尺寸不一致,肉眼可见轻微「缩一下」;今后任何
  行渲染改动都要同步两处,必然继续漂移(违反 Phase-16「共用同一套管线」的既定口径)。
- **修法:** 行内容提取成带 `interactive: bool` 参数的共享渲染函数(命中层/菜单仅交互态声明),
  快照与实时调用同一份;图标/字号常量共用。
- **不修会怎样:** 转场视觉瑕疵长期存在,行样式两处维护持续产出不一致。

**10. 死状态批次 ≈ -350 行(代码卫生 backlog 主体,逐条经全仓 grep 核实)**
(`crates/aimio-app/src/editor/model_tests.rs`、`crates/aimio-markdown/src/typeset/inline_html.rs` 等)
- **是什么/问题:** ① `aimio-app/src/editor/model_tests.rs`(201 行)是 `aimio-editor/src/model_tests.rs`
  的**逐字节相同副本**,app 侧零引用、不参与编译——模型迁入 aimio-editor 后的孤儿残留;②
  `typeset/inline_html.rs` 整模块(57 行)`consume_html_tags`/`HtmlCounters` 全仓零引用;③ 死函数:
  `typeset/callout.rs:7 parse_callout_head`(零调用,且与 `document/callout.rs:47 parse_head` 权威实现、
  `document/import.rs:522` 内联副本构成三重重复)、`typeset/table.rs:20 layout_widths`、
  `typeset/inline_query.rs:239 line_metrics_for_offset`(带 allow 标注);④ 死 getter:
  `document/history/mod.rs:74-82 redo_steps/undo_bytes/redo_bytes`;⑤ 死字段(只写不读):
  `LayoutBlock.synthetic`、`LayoutGroup.source_index`、`Span.own_baseline`、`InlineLayout.font_size`、
  `ImageOp.clip`(唯一构造是 `clip: None`);⑥ `tests/common/mod.rs:144 count_rgb` 零调用(三个测试文件
  反而各自复制本地像素统计)。
- **修法:** 全部直接删除(死字段连同构造实参与构造链简化);`import.rs:522` 的内联 callout 解析改调
  `parse_head`(重复 3→1)。已核实**非死、刻意保留**的不动:`DocumentColors`/`CalloutTone` 镜像+测试消费、
  `TokenKind` 配色穷尽匹配、`ConfigV1.version` serde 需要、`EngineFingerprint.detected_proxy` 参与指纹。
- **不修会怎样:** 201 行未编译副本会误导读者以为它参与编译;死函数/字段持续消耗阅读与维护成本,
  clippy/门禁无法代拦。

**11. 重复代码批次 ≈ 净 -200 行(代码卫生 backlog)**
- **是什么/问题(8 行规范化滑窗扫描,非测试优先):** ① `preview/mermaid/class.rs` vs `er.rs`:66 个相同窗
  (成员/实体区块排版,两文件过半同构)→ 提取共享成员块排版 helper,净 -60~80 行;②
  `translate/translate_base.rs` vs `workspace/panes.rs`:34 个相同窗(阅读列脚手架:scroll 容器+列宽+
  窗口化行循环+跳转)→ 提取窗口化阅读列构建 helper,净 -100 行上下,是最大单项;③ `gallery/list.rs` vs
  `list_snapshot.rs` 标题行单元格 10 窗(与发现 9 一并解决);④ `richtext/callout_bar.rs` vs `lang_bar.rs`
  12 窗(浮层条骨架)→ 提取按键/焦点协议 helper,净 -25 行;⑤ `aimio-markdown/tests/` 5 个文件各自复制
  `MockText`/`MockMedia`/`lay()` 构造 → 提炼该 crate 的 `tests/common/`,净 -120 行(仅测试);⑥
  `preview/mermaid/parse/class.rs` vs `parse/er.rs` 上限校验 9 窗,净 -15 行。
- **刻意 mirror、维持现状(登记豁免即可):** `document_theme.rs` vs `render/colors.rs` Token→颜色镜像
  (注释已声明);`semantic` 的 `BlockFamily` vs `source.rs LayoutFamily`(文档 02 §2.1 规定的分层镜像);
  `dependency_guard.rs` 5 份复制属每 crate 自带门禁惯例(可选提炼,优先级低)。
- **不修会怎样:** 同构改动必须多处同步,漂移风险与阅读成本持续增长。

**12. 关键交互零测试:子菜单交互、列表滚动边界、空目录往返**
(`crates/aimio-app/src/ui/menu_system_tests.rs` 仅 2 个测试;`crates/aimio-app/tests/gallery_list_view.rs` 无滚动用例)
- **是什么/问题:** 子菜单的展开/收起/指针移入二级面板保持/悬停普通项收起全部无测试(`prev_submenu`
  兜底状态机改坏不会被发现);列表无「滚到底末行可见可点」「reset 归零」用例;空目录往返(发现 6 场景)
  无用例。发现 2/5/6 所在分支全是「失败即红」盲区。
- **修法:** 修对应发现时各补一条当前会失败的测试:① hover 父行→移入二级面板→保持→悬停普通项收起;
  ② 列表滚到底末行可点击;③ 空目录往返后新目录从顶部打开;④ 打开文档后返回宫格顺序更新(发现 2)。
- **不修会怎样:** 状态机类修复无法验证回归,后续重构重新引入同类 bug。

## Nice to have

**13. 长函数批次:>200 行 30 个(非测试);`app.rs` 600 行贴顶**
- Top:`mermaid/sequence.rs:25 layout_sequence` 534 行、`aimio-markdown scene/build.rs:91 build` 502、
  `typeset/blocks_table.rs:77 layout_table` 463、`query/caret.rs:17 resolve_block` 462、
  `richtext/input.rs:84 apply_move` 451。全部 37 个(含测试)不改行为、仅提取子函数;第 2 条所在文件已
  592 行。`aimio-app/src/app.rs` 600 行**纯主体**贴顶,下一个功能即爆线。建议分批 Q 任务按「一个函数
  一提」推进,优先 450+ 的四个与 app.rs 拼装外移。
- **不修会怎样:** 可读性与 600 行门禁压力持续增长,大函数难测难改。

**14. `FileTimeToLocalFileTime` 不按历史 DST 换算**(`crates/aimio-app/src/gallery/list_snapshot.rs:233`)
- 列表时间列用该 API 做 UTC→本地分解,按当前时区偏移而非时间点判断夏令时:DST 时区用户 12 月看 7 月
  文件时间早 1 小时(UTC+8 用户不受影响;排序本身用 UTC 秒,正确)。修法:换
  `SystemTimeToTzSpecificLocalTime`,两行 API 替换。**不修会怎样:** DST 时区历史时间戳偏 1 小时。

**15. `folder_key` 大小写折叠在大小写敏感共享上会折叠两个真实目录**
(`crates/aimio-config/src/gallery.rs:92-96`)
- Windows 客户端连大小写敏感 Samba/ext4 共享时,`Docs/` 与 `docs/` 两个真实目录共用同一条覆盖 key,
  覆盖排序与 accessed 互相串写;NTFS/映射盘主场景不受影响。纯函数无法获知远端大小写语义,修法 =
  文档注释登记此限制即可。

**16. 重复选择相同视图也写盘**(`crates/aimio-app/src/gallery/display_menu.rs:106-111`)
- `Choice::View` 的 `save_config` 在 `view != view` 判断之外,重复点当前视图仍落盘一次。把 save 移进判断,
  一行。

**17. 窄窗隐藏当前排序列时排序箭头无处显示**(`crates/aimio-app/src/gallery/list.rs:198-229`)
- 排序字段为 Created/Accessed 而窗宽低于阈值时表头不渲染该列,激活箭头不可见,用户不知当前排序依据。
  可在 title 列尾追加当前排序小箭头提示。

**18. Esc 在子菜单展开时直接关闭整个菜单**(`crates/aimio-app/src/ui/menu_system.rs:364-368`)
- Windows 菜单惯例是 Esc 先收子菜单;当前一层直达关闭。`open.submenu.is_some()` 时先清子菜单,两行。

## 其余更小的项(未编号,5 项)

`ui/segmented.rs:112` 的 `#[allow(dead_code)]` 挂整个 impl 应收窄(其中 `icon()` 在用);
`preview/md_image/remote.rs:46` `Failed(String)` 的 String 载荷从不读取;
`document/meta.rs:217 image_meta` 仅测试消费,建议注释登记预期消费方;
`aimio-app/tests/` 三个测试文件各自复制的像素统计可改用 `tests/common`(随发现 10⑥);
`editor/model_tests.rs` 孤儿副本删除时顺带核查同模式(`#[path]` 声明链全仓对账)。

## 验证过没有问题的方面(摘要)

- **排序核心(`aimio-gallery/sort.rs`)**:文件夹优先不随 Desc 翻转、tiebreak 链确定性、空时间值双向恒
  组内末尾、非 ASCII 走 Unicode lowercase + 原名 tiebreak;5 个单测锁定。文件夹前纸随排序重建跟随正确。
- **配置往返与坏值回退(`aimio-config/gallery.rs`)**:`#[serde(default)]` 全字段、未知枚举值回默认、
  旧版本 v6/v7 缺 gallery 字段补默认、FORMAT_VERSION 未动;save/load 往返有测试;写入原子性
  (临时名+fsync+rename+清理残片)沿用既有实现且测试齐全。`folder_key` 对 `\\?\`/斜杠/大小写三变体
  归一,set/lookup 同函数自洽(大小写敏感共享限制见发现 15)。
- **扫描 metadata 错误处理(`aimio-workspace/scan.rs`)**:`symlink_metadata` 失败跳过条目不 panic;
  created 不可用回退 modified;早于 1970 → None → 排序末尾。
- **列表视口与点击(`gallery/list.rs`)**:viewport 计算、first/visible/start/end 钳制无 off-by-one
  (空目录残留场景除外,见发现 6);整行 hit canvas +「⋯」双层命中正确;窗口化不影响行绝对定位。
- **子菜单指针交互(`menu_panel.rs`/`menu_system.rs`)**:「移入二级面板主行 hover 保持」的 prev_submenu
  兜底正确;展开态跨帧存 `OpenMenu.submenu` 无脏状态;Esc/外点关闭正确(键盘缺口见发现 7)。
- **转场收尾与预取暂停**:帧首 poll 到点即清时序正确(有失败即红测试);`poll_rebuild` 的
  `snapshot_running` 暂停自动恢复(有测试);暂停只是不收割,channel 消息不丢失,generation 原子取消无竞态;
  切列表清缩略缓存只执行一次(有测试)。
- **红线**:纯逻辑归位(`aimio-gallery`/`aimio-config` 零 UI 依赖)、kernel32 直调属 app 层平台适配、
  无 tokio、所有新文件 ≤600 行;门禁全绿(fmt/clippy -D warnings/全量测试 970 通过/check-size/
  check-secrets,本轮实跑)。
- **上一轮(审计 27)修复抽验**:Q-171 后无回退迹象——27 修的图片缓存宽度键、场景视口剔除、翻译防抖
  代次门控等在 Phase-16 改动中未被破坏;27 的 Not checked 区(SVG/TeX 输入上限)本轮抽验通过
  (bytes/elements/points/depth/dimension 五项上限齐全)。

Verdict: 仓库整体健康——门禁与全量测试全绿、Phase-16 架构分层与红线执行到位、排序核心测试扎实;
但列表视图带两个 Must:行缓存每帧失效(每帧全量排序重建,列表流畅卖点被抵消)与缓存键缺 recent 状态
(「最近访问」排序在最高频使用流下不更新)。先修 1/2(各一行级改动 + 补回归测试),再收 3~8
(导航写盘/快照滚动/空目录残留/键盘子菜单/前纸成本),9~12 随代码卫生批次收,13~18 随意。
本报告同时完成 roadmap §3.1「代码卫生」条目的重新扫描:发现 10/11/13 即其当前清单,
建议按批次建 Q 任务(纯删除 -350 行先行)。

Lean: -350 行纯删除(死状态)+ 净 -200 行重复提取 + 测试 harness -120 行可能, -0 依赖可能。

Not checked: `third_party/cpui/` 内部未重读(0.4.3 快照 0 补丁,Q-170 已实机验收;本轮只读了
scroll/id/样式语义佐证交互结论);`preview/{math/tex 命令表,highlight 词法表,mermaid 几何/路由}`
未逐行(多轮审计未报且输入上限已抽验);`shell/menu.rs` 的菜单动作实现未深读(本轮未改动);
`aimio-update`/`aimio-translate` 沿用审计 23/27 结论未重审;examples/* 与 xtask 未审(仅确认
selfcheck `+list` 后缀);`.ftl` 文案未审;所有发现未做运行复现,转场跳变/一帧空白等为代码推导结论;
未实机操作 UI、未实测 SMB 网络盘。

## 更新记录

- 2026-12-22:初稿(Phase-16 `50e12b0` 全部新增/改动深审 + 代码卫生 backlog 全仓重扫;18 条发现,
  Must 2 / Should 10 / Nice 6;发现清单供建 Q 行认领)。
- 2026-12-22:Q-185 实施注记(同日全部认领并修复;不改本页发现正文,仅登记执行结果与勘误):
  - 修复 16/18 条:发现 1~9、10(死状态纯删,净 -476 行)、11(重复提取,净 -238 行)、
    12(随各条新增 4 个回归测试:打开→返回顺序更新、空目录归零、键盘子菜单激活、
    子菜单指针协议)、14~18;发现 13 执行 app.rs 600 外移(`app_init.rs`,448 行)与
    `sequence.rs` 拆分(535→182 行 + `sequence_parts.rs` 327 行)。
  - **发现 13 勘误**:`query/caret.rs resolve_block` 实测 14 行、`richtext/input.rs apply_move`
    实测 55 行(8 行滑窗把同文件相邻函数并入所致,非真长函数);真实 450+ 仅 3 个:
    sequence(535,已拆)、`scene/build.rs build`(~500)、`typeset/blocks_table.rs layout_table`
    (~460)——后两个登记代码卫生后续批次(与剩余 ~25 个 200+ 行函数同批,一个函数一提)。
  - **发现 5 部分登记**:列表快照带滚动窗口(`SnapshotState.scroll_off`)已修;宫格快照
    `render_grid` 是流式布局、无负偏移原语,滚动跳变登记代码卫生后续批次同修。
  - 全部门禁复验全绿:fmt / clippy `-D warnings` / 全量测试 86 target 975 通过 0 失败 /
    check-size 通过 / check-secrets 通过;新增测试见上文。
