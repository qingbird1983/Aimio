# 41-页面操作流程变更审计(ponytail-audit,2026-12-29,Q-231~Q-234 四轮专项)

- 状态:定稿
- 日期:2026-12-29
- 关联:[research/40 上一轮](40-ponytail-audit-2026-12-29.md) · [Q-231 方案](../plans/q-231-library-chevron-and-workspace-detail-sidebar.md) · [Q-232 方案](../plans/q-232-topbar-nav-buttons-and-history.md) · [Q-233 方案](../plans/q-233-workspace-color-badges-and-switcher.md) · [Q-234 方案](../plans/q-234-workspace-detail-header-pill-toolbar.md) · [roadmap 看板](../roadmap/00-roadmap.md)
- 何时读:认领本报告发现的修复 Q 行时;复核工作区切换/刷新/页面历史的内存与流程口径时;下一轮全仓审计时
- 方法:按 `ponytail-audit` 技能执行的只读静态审查,**不改任何代码**。范围 = 页面操作流程变更四轮:`66900a1`(Q-231 侧栏树)→ `3fdfbed` / `633b0ae` → `7d9d749` / `9ceeff3`(Q-232 导航按钮组+页面历史)→ `edeac3b`(Q-233 彩标+切换面板)→ `2c31ff9` / `aefb8ee`(Q-234 胶囊+工具区+单根刷新),文档提交不计。执行方式:核心链路逐文件精读(scan.rs / dir_cache.rs / sidebar/mod.rs / tree.rs / paint.rs / tree_actions.rs / history.rs / nav_buttons.rs / workspace_color.rs / menu_system.rs / motion / buttons.rs / gallery data+memory+thumb prefetch 接口)+ 全部相关 git diff 逐行核对 + 死代码全仓 grep。
- 证据:门禁沿用同日 Q-234 轮自验记录(CONTEXT「自验 2026-12-29」:fmt / clippy `-D warnings` / 118 targets 1400 passed / check-size / check-secrets 全绿,当前 HEAD 与其同一代码状态,其后仅文档提交 `2d9b338`/`c6095a5`/`26b92c9`);本轮全部结论有 文件:行 支撑。

What this repo does(本仓做什么):单用户 Windows 桌面 Markdown 翻译阅读编辑器;本轮审计面是页面操作流程——侧栏资料库两级导航(列表→工作区详情)、左上固定导航按钮组与页面历史、工作区彩标与切换面板、详情首行胶囊工具区(刷新/折叠/菜单)与单工作区刷新。**本轮假设负载**:单人单进程、几个~几十个工作区、每库几百~几千篇 `.md`、60fps 交互;所有判定均按此负载。

## 专项核验(所有者点名三项)

### 一、流程逻辑:状态机逐条核验,未发现缺陷

- **进入详情页/切换工作区**(`tree_actions.rs:9-13` + `section.rs:32-36` + `gallery/mod.rs:80-135`):`enter_workspace_detail` 只改三个指针字段(`workspace_detail`/`sidebar_selected`/`active_workspace`),真正读盘只有①`gallery::open` 重建面包屑栈并只加载栈顶目录两层(`data.rs:395-398` 仅取 `gallery_stack.last()`),②渲染帧 `ensure_expanded_loaded`(`dir_cache.rs:455-478`)**只加载当前详情工作区根 + 其下已展开路径**,资料库列表页完全不读盘(`tree.rs:82-87` 门控)。点击详情首行本体不会再触发重复进入(`tree.rs:289` `WorkspaceDetailRoot => {}`)。
- **单根刷新**(`scan.rs:27-52,55-123`):`refresh_workspace` 只扫传入根;落地按根合并进 `app.scanned`、只清该根下 `dir_cache`/`sidebar_loaded`/节点快照,其他工作区结果与缓存不动(有单测 `refresh_workspace_only_rescans_and_merges_target_root`);落地前按当前 `app.workspaces` 过滤,杜绝已移除工作区经在途扫描复活;在途时 `scan_pending` 落地后全量补扫;通道断开(线程异常)自愈释放,不会永久卡「在途」;连续点击不叠加线程(rx 在途只登记 pending)。
- **移除工作区级联清理**(`sidebar/mod.rs:60-123`):配置/颜色/扫描树/在途扫描(代次+丢通道)/宫格栈/排序与访问记录/最近文档与最近工作区/译文缓存桶/节点快照/`dir_cache`/`sidebar_loaded`/`sidebar_wants`/`expanded` 全链路 retain 清理(40 号审计此前已锁前缀逐组件判定,本轮复核仍在)。`dir_load` 在途结果按「工作区已移除」作废(`dir_cache.rs:257-260`)。
- **页面历史**(`history.rs`):每帧末尾 `sync_nav_history` 观察;条目是纯路径快照(`NavPage` 只含 `PathBuf`,不持有文档/排版/缩略数据);未保存确认挂起由 `pending` 兜底(确认落地兑现游标、取消放弃);恢复按路径重走现有入口(`gallery::open`/`open_document`),数据按需重载;设置页不入历史且按钮隐藏(`nav_buttons.rs:42-44`);索引键 `(scan_epoch, workspaces.len())` 保证扫描落地后索引重建(`quick_open.rs:137`)。
- **切换面板与菜单状态机**(`menu_system.rs:240-270`):单开状态集中在 `MenuSystem`,`dropdown`/`context` 以 `(trigger id, dropdown)` 区分同一触发器的下拉与右键;面板 anchor 每帧跟随胶囊(`ours` 分支更新);面板项 value=工作区索引,选择时按当前列表取值,与每帧重建的 body 一致;`has_others=false` 不展开;工具区热区(`tree.rs:238-244`)正确屏蔽行激活与面板。
- **扫描在途动效**(`motion/mod.rs:111-118` + `scan.rs:236-293` 单测):`spin` 仅 `active` 且非 `reduce_motion` 时 `request_repaint` 循环,结束/关闭动效停在静止形状;`poll_scan` 在帧首无条件收割(`app.rs:501`),首行滚出视口只是暂停旋转,不影响落地。

### 二、数据内存调用与管理:进入当前页面未发现加载无关数据

- **启动空扫描**:`scanned: Vec::new()`(`app_init.rs:197`),日常浏览不触发全量;全量仅手动重扫菜单与快速打开首开两个入口(`menu_actions.rs:16` / `quick_open.rs:69-73`)。
- **有界缓存**:目录视图 `dir_cache` 高水位 32 / 低水位 24 LRU,回收同步清理 `dir_cache_used`(`dir_cache.rs:128-175`),工作区根/展开目录/导航栈/文档目录受保护;宫格卡片/行缓存是**单槽**,按 `(dir, scan_epoch, locale, sort)` 键失效(`data.rs:57-79`);缩略图切目录/离开宫格 `clear_all` + `retain_docs` + 取消在途线程(`thumb/prefetch.rs:92-95,133,142`);离开文档页释放编辑会话/源码行布局/排版/图片/译文工作集(唯一活文档 `RichDoc` 保留)(`gallery/memory.rs:29-45`),离开宫格 2.5s 归还系统工作集。
- **切走工作区后旧工作区数据留存是设计内缓存**(切回免重读),且有明确失效路径(单根刷新/移除工作区/文件操作 `forget_dir_cache_under` 全链路清理),受 `dir_cache` 水位约束,不构成「无关数据占用内存」。
- **颜色表**:`Config.workspace_colors` 按工作区数量级,启动一次性补色且仅在缺色时写盘(`boot.rs:361-362` + `workspace_color.rs:53-67` 有 `changed` 判定,有单测防每启动重写);路径移动/删除同步迁移/清理色键(`file_ops.rs:242-254,294-295`),与工作区键走同一 `map_path`,写法漂移时保持一致。

### 三、死代码/无用代码/垃圾代码:未发现

- `cargo clippy --workspace --all-targets -D warnings` 全绿(同日门禁)→ `pub(crate)` 级死代码不存在;
- Q-233/234 新增公开 API 逐个 grep 确认有使用者:`workspace_color_hex` / `assign_workspace_color` / `ensure_workspace_colors` / `forget_workspace_color` / `workspace_initial` / `generate_workspace_color` / `workspace_color_key` / `dropdown_anchored` / `refresh_button` / `motion::spin` / `MenuBadge::Dot` / `RowBadge` / `DETAIL_TOOLBAR_WIDTH`;
- 被替换路径无残留:Q-232 删除的 `RowKind::SectionHome` 全仓无引用;`rescan` 迁入 `scan.rs` 后 `mod.rs` 无重复实现;Q-234 拆分后 `sidebar/mod.rs` 456 行内无孤儿函数;`truncate_text` 仍有 quick_open/home 两处使用者(非孤儿);i18n 新增 6 个 key(zh/en 成对)全部被引用;`aimio-config` `Config::default` 外移 `default.rs` 后 `lib.rs` 无重复 impl。

## 发现(编号连续;Should 2 / Nice 2)

### Must fix

无。

### Should fix

**1. `full_scan_done` 在扫描发起时即置位,唯一的按需全扫一旦被作废,快速打开索引本轮会话不再自愈**(`crates/aimio-app/src/workspace/sidebar/scan.rs:17` vs `crates/aimio-app/src/shell/quick_open.rs:69-73`)
- **What:** `rescan` 一进函数就把 `app.full_scan_done = true`,而扫描是异步的;`quick_open::open_state` 是唯一消费方(`if !app.full_scan_done { rescan }`),快速打开是日常浏览之外唯一会触发全工作区文档索引的入口。
- **Problem:** 具体序列:首次打开快速打开 → 触发全量扫描(结果尚未落地)→ 此时移除任一工作区(`remove_workspace` 丢 `scan_rx` + 代次递增,`sidebar/mod.rs:69-72`,该次全扫结果永久丢弃)→ 关闭再打开快速打开:`full_scan_done` 已是 `true`,不再补扫。此后索引只覆盖日常按需浏览过的目录,深层未浏览文档搜不到,直到手动菜单「重新扫描」或重启应用。
- **Fix:** 把 `app.full_scan_done = true` 从 `rescan` 发起处移到 `poll_scan` 落地成功分支(代次匹配合并后)。一行改动;重复 open_state 触发的并发 rescan 已有 `scan_pending` 防叠加,行为不变。
- **If we skip:** 低概率组合操作后,快速打开对深层文档静默失效且无自愈路径,用户感知为「搜索不全」。

**2. 页面历史 `entries` 无上限增长**(`crates/aimio-app/src/workspace/history.rs:26-52`)
- **What:** `History.entries: Vec<NavPage>` 每次导航变化 push,只有「回退后再导航」的 `truncate(index+1)` 截尾,头部从不裁剪。条目是纯路径快照(设计正确,不持有文档/排版数据),每条约几百字节。
- **Problem:** 应用常驻、长会话重度导航(数月累计数万次页面切换)时列表只增不减,累积至数 MB 级常驻。单用户负载下不致命,但它是本轮「页面切换后留存」检查中唯一真实成立的只增列表。
- **Fix:** push 后超上限(如 256 条)从头部成批丢弃,`index` 与 `pending` 同步平移;约 3 行。
- **If we skip:** 数月不间断使用的极端会话内存缓慢增长;正常使用不可感。

### Nice to have

**3. 选中行查找每帧对全部行构造完整 `PaintRow`**(`crates/aimio-app/src/workspace/sidebar/tree.rs:173-178` + `paint.rs:147-268`)
- **What:** `rows.iter().position(|row| … paint_row(row, &paint_ctx).selected)` 为取选中行号对**每一行**跑完整 `paint_row`(含 `label` String clone、`guides` Vec clone);随后可见行渲染再各构造一次。
- **Problem:** 几百展开行时每帧数百次小分配(估算 <0.5ms/帧),远低于渲染本身成本,属热循环里的重复工作。
- **Fix:** 选中判定只依赖 `row.kind` 中的 path 与 `ctx.selected_path`/`library_context`,可先用 path 比对筛出候选行、仅对候选行调 `paint_row` 验证。
- **If we skip:** 无可感影响,只是分配噪声。

**4. 工作区颜色表每帧重建**(`crates/aimio-app/src/workspace/sidebar/tree.rs:128-135`)
- **What:** `render` 每帧 clone `app.workspaces` 并对每个工作区跑 `workspace_color_hex`(`workspace_colors` BTreeMap 线性扫 + `same_path` 逐组件比较)。
- **Problem:** 工作区数十个以内时微秒级,当前负载下无感;若工作区数量级增长才会成为每帧常数开销。
- **Fix:** 以 `(scan_epoch, workspaces.len())` 为键把颜色表缓存进 `ui.local`(与 quick_open 索引键同口径)。
- **If we skip:** 当前负载下没有任何可感代价,纯面向未来的瘦身。

## 结论

- **Verdict:** 本轮四轮变更的流程逻辑与内存管理机制总体健康——「进入当前页面只加载当前工作区数据」的目标在扫描、目录缓存、宫格卡片、缩略图、页面历史五条链路上均成立;死代码为零。应修的两条都是边界自愈性问题(发现 1 一行修复),不阻塞已验收成果。
- **Lean:** -0 行, -0 依赖(无可删代码;发现 2 的修复反而是 +3 行护栏)。
- **Not checked:** `third_party/cpui` 快照内部(本轮只经公开 API 使用);`aimio-workspace::sidebar` 行模型的纯逻辑实现细节(只核了 app 侧调用方与 `truncated` 口径 `sidebar.rs:131-145`);本轮未重跑测试/门禁(静态审查,证据沿用同日 Q-234 轮自验记录,当前 HEAD 仅多三个纯文档提交);译文/更新/设置探测等本轮未触碰模块。

## 更新记录

- 2026-12-29:初稿(Q-231~Q-234 四轮专项审计,2 Should / 2 Nice)。
