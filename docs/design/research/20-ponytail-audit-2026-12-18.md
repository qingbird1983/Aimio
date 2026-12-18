# 20-全仓健康审计(ponytail-audit,2026-12-18,Q-158 与 Phase-9 之后)

- 状态:定稿
- 日期:2026-12-18
- 关联:[research/18 上一轮](18-ponytail-audit-2026-12-17.md) · [research/19 内存图片审计](19-memory-image-audit-2026-12-17.md) · [roadmap 看板](../roadmap/00-roadmap.md)(发现清单供建 Q 行认领)
- 何时读:接手下一轮修复 / 建 Q 行 / 复查 Q-152、Q-154~Q-158、Phase-9 新代码时
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。范围:当前 `main`(`4851b42`)全仓,
  重点审 Q-152(`a81095e`)之后的新增/大改(`editor/` 自研编辑器、`single_instance` 管道转发、
  `workspace/filter`、`gallery/thumb` 按目录按需加载、`gallery/card` 前纸、`settings_display` /
  `settings_probe` 目录懒加载、`md_image` 按显示尺寸解码与 lightbox 高清、安装器脚本),并对上一轮
  audit 18 的修复做抽验。
- 证据:本轮实地运行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked` 全部通过;Git Bash 跑 `scripts/check-size`(2 项本地目录提醒:briefs/tmp
  文件数)、`scripts/check-secrets` 通过。未发真实网络请求,未实测网络盘,未做实机 UI 验收。
  新增运行验证:深度嵌套解析探针(临时测试,已删除):2MB 线程栈上 `"> ".repeat(2000)` 通过、
  `"> ".repeat(20000)`(约 40KB 文件)**进程栈溢出 0xc00000fd**。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读器,Rust 编写,跑在 CPU 渲染的
immediate-mode `cpui` 之上。打开 Markdown,提供源码(自研编辑器)/分栏/预览三布局与自研预览渲染管线,
逐段调用免费源或 OpenAI 兼容模型翻译并做块级缓存,可导出 `.zh.md`。
**本轮假设负载**(同 audit 15/16/18):单人单进程、个人库几百~几千篇 `.md`、文档 ≤100k 字符(源码编辑器目标
≤200KB 流畅 / 1MB+ 降级)、1-8 个翻译 worker、本地文件为主但工作区可能含 SMB/UNC 网络路径;多编辑器协同
(VS Code 改同一文档)仍是真实工作流。

## 上轮(audit 18 / Q-152)修复抽验

抽验 10 点全部真实落地:`Document::parse` 深度折叠上限 256 + 1500 层测试(但见 Must fix 1:上限处 mdast
子树仍递归 drop,20k 层崩溃)、SSE 见 `finish_reason` 收尾、保存前 mtime 比对、选区翻译整文快照守卫、
删除当前脏文档提示、清缓存双分支删 legacy、配置宽容反序列化 + `.json.bad` 指引、SOCKS5 认认证字节、
目录更新独立通道、setext 图片 alt 进大纲、远端坏缓存删除。**两处"修了但没完全生效"**:审计 18·1 的
深度防护仍留 mdast drop 崩溃面(Must fix 1);审计 18·12 的宫格退避重建因 `built_at` 每帧续命从未触发
(Should fix 7)。

## Must fix

**1. 超深嵌套文档仍能栈溢出杀死整个进程,上轮深度上限没堵住 mdast 的递归 drop**(`crates/aimio-md/src/node.rs:158-176`、`crates/aimio-md/src/lib.rs:68-88`;触发点 `crates/aimio-app/src/gallery/thumb/prefetch.rs:206-233`)
- **是什么:** `from_mdast` 在 `depth > 256` 时返回一个 `Other` 叶子,但参数 `node: mdast::Node` 是值传入,
  函数提前 return 时仍要把这棵**未拆开的** mdast 子树递归 drop;prefetch 后台线程默认 2MB 栈。
- **问题:** 实测 2MB 线程栈:`"> ".repeat(1500)` 过、`"> ".repeat(20000)`(约 40KB 文件)直接
  `STATUS_STACK_OVERFLOW`(0xc00000fd)。栈溢出不是 panic,`Document::parse` 的 `catch_unwind` 拦不住。
  宫格预取会解析当前目录任意 `.md` 的 64KiB 前缀:打开一个含这种生成/复制文件的目录即无保存、无提示
  崩掉整个 GUI。现有回归测试只到 1500 层,压不到上限之后的深层 mdast drop。
- **修法:** 深度上限处不要直接丢弃 `node`——用显式工作栈迭代取出并丢弃剩余 mdast 子树(或把
  `from_mdast` 整体改成显式栈迭代);回归测试加到 20k 层并在 2MB 栈线程上跑。
- **不修会怎样:** 几万字节的怪 Markdown 一键杀进程,"解析有兜底"的承诺不成立。

**2. 源码编辑器编辑后不把光标滚入视口,在底行打字/长行折行会"写进看不见的地方"**(`crates/aimio-app/src/editor/view/input.rs:368-396`、`crates/aimio-app/src/editor/model.rs:240-244`、`editor/view/mod.rs:82-97,141-142`)
- **是什么:** 输入处理后 `handle_input` 置 `follow=true` 并调用 `scroll_caret_into_view`;后者先无条件
  `follow=false`,再取 `source_editor.layout`,而任何文本编辑(键入/Enter/Tab/删除/撤销/重做)都在
  `EditorState::bump` 里把 `layout` 置 `None`;排版要下一帧开头才重建。
- **问题:** 光标在可见底行按 Enter,或一行折行增长到视口底之外:本次 `scroll_caret_into_view` 见
  `layout=None` 直接 return 且已吞掉 `follow`;下一帧 `before == 当前 (rev,cursor)` 不再置位 `follow`,
  光标永远留在视口外,继续打字屏幕不跟。鼠标点击/方向键移动不重建 layout,所以那些场景正常,只有
  "编辑类"操作中招(正是最常用的打字)。
- **修法:** 把 `app.source_editor.follow = false;` 移到 `let Some(layout) = ... else { return; }` 之后,
  让 `follow` 在 layout 尚未重建时保留到下一帧执行滚动;补一条 Harness 测试(底行连续输入/折行越界后
  断言滚动偏移跟上光标)。
- **不修会怎样:** 在文档底部或长段落打字时光标与插入点跑出屏幕,用户盲打。

**3. 编辑器写命令绕过"只读冻结"与"可见/聚焦"门控,隐藏编辑器或翻译运行中仍会改文档**(`crates/aimio-app/src/editor/editor_commands.rs:70-94,136-165`、`editor/find_replace.rs:85-119,198-209`、`editor/view/input.rs:166-168,224`、`shell/shortcuts.rs:358-376`、`app.rs:571-573`)
- **是什么:** `editor_target()` 只看 `source_editor.focused`;而 `focused` 只在源码编辑器真正被渲染时
  由 `handle_input` 写入,切到纯预览布局、主页、资料库、设置页后**不会清零**。全局快捷键在每帧末尾
  照常分发;加粗/行内代码/链接与查找替换按钮都不检查 `readonly/running`。
- **问题:** 两个具体场景:(a) 打开文档、点进源码编辑器获得焦点 → 切到纯预览(或回主页/设置)→ 按
  Ctrl+B/Ctrl+L → 隐藏的源码编辑器拿旧选区/旧光标把 `**…**`、`[]()` 写进 `app.editor`,文档变脏且
  用户眼前根本没有编辑器;(b) 全文翻译运行中(`app.running=true`,源码区本应只读冻结):右键菜单
  加粗/代码/链接、Ctrl+B、查找条「替换/全部替换」仍会改文本。另:选区翻译在途时启动全文翻译,
  `poll_selection` 落地只比快照,仍会在只读期间插入译文。
- **修法:** 每帧渲染前先清 `source_editor.focused = false`(由 `handle_input` 在编辑器渲染时重新
  赋真值),`editor_target()` 增加 `!self.running && !self.source_editor.readonly`;`replace_current`/
  `replace_all` 同样在 `readonly` 时直接返回(或禁用按钮);`poll_selection` 落地前检查 `!self.running`。
- **不修会怎样:** 用户没打开/没在看的文档被快捷键静默插入标记;翻译"冻结"期间正文被改,后续保存
  写回,原文边界纪律失守。

## Should fix

**4. 远程图片缓存只按 URL 存,不随显示尺寸升级:切布局/拉宽窗口后仍是旧小图放大发糊**(`crates/aimio-app/src/preview/md_image/remote.rs:42-53,97-133,161-178,259-283`)
- **是什么:** 本地图片缓存键为 `(来源, max_px)`(`md_image/cache.rs:98`),窗口/面板变宽会按新宽度
  重解码;`RemoteImages` 的 `entries` 键只有 URL,`ReadyEntry`/`oversized` 也不记解码尺寸。
- **问题:** 打开带远程 PNG 的文档时在分栏布局(正文约 400px 宽,解码 `Width≈400*dpi`),再切到
  预览布局或拉宽窗口(需 820*dpi),`render` 命中 `entries.contains_key(url)` 直接复用旧位图,
  在更大显示框里放大 2 倍多,清晰度下降直到切文档/重启(切文档会 `clear()` 清会话)。本地图同一
  场景会正常重解码,两套缓存规则不一致。
- **修法:** `ReadyEntry`/`oversized` 记录 `decoded_px`;需要宽度大于已解码宽度时从磁盘缓存读回按
  新 `max_px` 重解码(键加 `max_px` 也可,但会丢旧尺寸复用)。
- **不修会怎样:** 布局切换/调宽后的远程图持续模糊,与本地图表现不一致。

**5. 宫格在 UI 线程每秒同步 stat 全部缓存文档,网络盘工作区会周期性卡死 UI**(`crates/aimio-app/src/gallery/thumb/prefetch.rs:132-135`、`gallery/thumb/state.rs:241-266`、`app.rs:532`)
- **是什么:** `prefetch::poll` 每帧运行(由 `poll_rebuild` 从 `App::ui` 调),其中 `prune_stale` 每
  `STAT_INTERVAL=1s` 对 `tasks` 中每个已缓存路径(最多 128 篇)逐个 `std::fs::metadata`。
- **问题:** 本地 SSD 无感;SMB/NAS 工作区停在宫格页时,每秒一次最多 128 次同步 stat,单次 RTT 若
  5~50ms 即每次阻塞 UI 0.6~6 秒——比 audit 18·12 专门移出 UI 线程的后台重建更糟(当时是后台线程
  做 IO,现在同步放在渲染帧首)。这正是 assumptions 里"工作区可能是网络路径"的预期负载。
- **修法:** 把 mtime 校验挪回后台线程(随预取一起发送 `(path, modified)`),UI 只收结果;或只校验
  当前可见/正在渲染的卡片并拉长间隔;最小改动是不要让 `prune_stale` 在 UI 线程做 `metadata`。
- **不修会怎样:** 网络盘用户开宫格页面每秒卡一下,拖动/滚动失去响应。

**6. 单实例管道监听到空消息/空连接就永久退出,一次失败转交后双击文件再也不转发**(`crates/aimio-app/src/single_instance.rs:246-301,346-368`、`boot.rs:32-44`)
- **是什么:** `listen_loop` 外层循环每接收完一条消息重建管道;读到 `data` 为空时
  `Ok(message) if message.is_empty() => break` 跳出整个监听循环,线程结束且不会重启。
- **问题:** 第二个实例 `CreateFileW` 连上管道后在 `WriteFile` 前崩溃/被杀,或任何本地客户端连上后
  不发数据直接关闭 → 服务端读到 0 字节 → 监听线程永久退出。此后双击 `.md`:第二实例
  `send_to_running` 重试 20×25ms 失败 → `notify_running` 只弹"已在运行,请使用已打开的窗口" →
  文件不会被打开,直到主程序重启。测试本身还拿发空消息当退出开关,说明该路径是设计外泄。
- **修法:** 空/非法 UTF-8 消息视为坏连接 `continue` 重建管道;退出机制改成测试专用停止标志(或测试
  不 join 监听线程,只用进程内唯一管道名),不再用空消息触发退出。
- **不修会怎样:** 偶发一次中断的转交就让本次会话所有外部打开失效,用户只看到误导性的"已在运行"。

**7. 宫格卡片"1s/退避后台重建"是死代码(`built_at` 每帧刷新);空目录还每帧同步重建**(`crates/aimio-app/src/gallery/rebuild.rs:31-82,93-124`、`gallery/data.rs:59-62`、`gallery/mod.rs:90,97-124,311`)
- **是什么:** `render` 每帧 `cards_for` 后都 `store_cards(app, cards, now)` 把 `built_at` 改写为
  当前时刻;`cards_for` 判 `now - built_at < refresh_backoff(...)`(≥1s)因此永远为真,"过期 →
  后台重建 → 连续无变化退避 1s→16s"路径只在 `scan_epoch`/目录/语言变化的瞬间可能触发一次,
  稳态永远不跑。另 `cards_for` 在 fresh 分支 `take()` 走缓存,而空卡片分支在 `store_cards` 前
  `return` → 空目录每帧缓存丢失→冷启动同步重建(`entries_for` + `t!` 格式化)一次。
- **问题:** audit 18·12 的退避修复实际不生效(代码误导后续维护);卡片数据现在已完全是扫描树的
  纯内存派生(`card_data` 不读盘),根本没有后台重建的必要;空目录每帧重复构造与格式化。
- **修法:** 删掉定时刷新/退避/后台线程那套(约 60 行),卡片缓存改为按 `(目录, scan_epoch, locale)`
  失效时同步重建内存数据;并把 `store_cards` 放在空列表提前 return 之前(或直接让卡片从可见树派生不缓存)。
- **不修会怎样:** 死代码继续消耗注意力;空目录/空格式态每帧白做一遍构建。

**8. 失焦时编辑器仍画光标,与 Phase-9 规格"聚焦才显示;失焦不显示"相反**(`crates/aimio-app/src/editor/view/mod.rs:105-115`、`editor/view/paint.rs:179-209`)
- **是什么:** `caret_visible = elapsed % 1000 < 500` 不看聚焦状态;`paint_caret` 也不查
  `state.focused`(只查有无 IME 对象)。
- **问题:** 点进编辑器使光标在闪烁前半周期可见,再点侧栏失焦:编辑器不再
  `request_repaint_after`,最后一帧可能把光标定格显示;失焦期间任何重绘也可能继续画光标/IME 预编辑。
- **修法:** `caret_visible: app.source_editor.focused && elapsed % 1000 < 500`,或 `paint_caret`
  开头 `if !state.focused { return; }`。
- **不修会怎样:** 失焦后残留光标竖条,视觉上像仍在输入。

**9. 新逻辑缺高风险回归测试,且一条断言指错字段永真**(`crates/aimio-app/src/settings/settings_probe.rs:439-462`、`crates/aimio-app/tests/source_editor.rs`、`crates/aimio-app/src/single_instance.rs:334-369`)
- **是什么/问题:** ① `a_dead_probe_thread_releases_the_catalog_loading` 末尾断言
  `app.probe_rx.is_none()`,但该测试从未设置 `probe_rx`(它测的是 `catalog_rx`),断言永真且没验证
  `catalog_rx` 被释放;② 只读冻结与焦点门控无测试(所以发现 3/2 未被测试拦住);③ 单实例只有
  快乐路径测试,没有"空连接/写失败后仍能继续转发";④ `cards_for` 缓存与失效无测试(发现 7)。
- **修法:** 修正断言为 `catalog_rx.is_none()`;修发现 2/3/6/7 时各补一条失败即红的用例(焦点在
  隐藏编辑器按 Ctrl+B 文档不变;running 时替换全禁;连接后不写数据关闭仍能收到下一路径;高位宽
  远程缓存升级;空目录帧间不重建)。
- **不修会怎样:** 上述数据保护与生命周期不变量只能靠人眼守,回归无警报。

## Nice to have

**10. Lean:输入方向键辅助里的死代码与旧注释**(`crates/aimio-app/src/editor/model.rs:572-594`)
- **是什么/问题:** `word_right` 循环内 `let _ = chars.clone();` 克隆立即丢弃,无任何作用;注释中
  "前后字符边界(组合字符边界归到前一簇,够用)"其实按 Unicode 标量逐字符,不处理组合簇(行为可接受,
  但注释不准确)。
- **修法:** 删掉那一行;注释改成"按 Unicode 标量边界"。
- **不修会怎样:** 极小的噪声;一并清理即可。

## 低危备忘(不计入编号;或已登记 backlog)

- 远程下载完成后的解码回填与 data URL 同步解码仍在 UI 线程(roadmap backlog 已登记,不重复计为发现);
  lightbox 对非本地/远程/GIF 不补高清也已登记。
- `ImageCache`/`RemoteImages` 按 `max_px` 分键会让拖动窗口/侧栏时每换一档宽度重起一次后台解码,
  本地图短暂显示加载占位;属 Q-154 设计取舍,若实机拖宽觉得闪,可把 `max_px` 量化到 64px 档或复用
  更大的已缓存尺寸。
- 本地 PNG/JPEG 解码仍先按原图全尺寸解出再由 `decode.rs::raster_from_bitmap` 缩小(cpui 限制 PNG
  64MB / JPEG·WebP 256MB 解码);单张峰值内存取决于格式上限而非 8M 像素常驻上限,本地大图/大 JPEG
  并发解码 2 槽时瞬时可达 ~512MB,后续可换格式级降采样。
- `single_instance` 管道名对同机其它进程可连(未设自定义安全描述符);仅做路径转交与存在性检查,
  未发现远程客户端(已设 `PIPE_REJECT_REMOTE_CLIENTS`),暂列低危。
- `cards_for`/`store_cards` 每帧 `t!` 格式化卡片名与计数(内存派生),发现 7 重构后可顺手消除。
- 安装器新增 `.md` 关联与卸载清理键已人工核对;未在干净系统实跑安装/卸载(见 Not checked)。

## 验证过没有问题的方面(摘要)

- **门禁与体量**:`cargo fmt --all -- --check`、`clippy --workspace --all-targets --locked -- -D warnings`、
  `cargo test --workspace --locked` 全绿;`scripts/check-size` 通过(仅 briefs/tmp 本地目录提醒);
  `scripts/check-secrets` 通过。
- **Q-152 抽验**:见文首;另确认 `SingleInstance` 互斥体/管道 happy path 测试通过、`Mutex` 句柄 Drop
  关闭、管道拒远程客户端。
- **Phase-9 编辑器核心纯逻辑**:`LineIndex` 末行/空行/多字节边界、撤销合并与重做、多行缩进/反缩进、
  排版折行与命中往返、着色增量缓存(头尾哈希对齐、代码围栏跨行状态、512KiB 降级)均有单测且本轮
  全绿;`highlight.rs` 状态复用逻辑人工复核正确;快捷键 Test 通过(焦点在编辑器时输入/保存/全替换一步撤销)。
- **Q-154 图片内存**:`ImageCache` 16 条/16MiB LRU、单张超限独占、按 `(key,max_px)` 分键、后台解码
  完成回填均有测试;`Raster` 原图布局尺寸与缩小存储分离;lightbox 高清线程与关闭释放、`clear_for`
  按目录清空均有测试;远程坏缓存删除、still 模式不联网、oversized 单槽、预算淘汰、并发下载上限保留。
- **Q-156 显示过滤**:`filter_outcome` 剪枝/例外/空格式、`DisplaySettings` 宽容读取与默认值、
  侧栏/宫格空态引导、设置页显示分区均有单测/Harness 集成测试;`settings_display` 改格式即 bump
  `scan_epoch` 使可见树/卡片/缩略任务失效。
- **Q-158 缩略按目录按需**:`dir_tasks` 顺序(根文档→文件夹前纸)、128 篇/12MiB 预算、切目录/离开
  宫格 `clear_all` 释放文档+辅助缓存、generation 取消在途、骨架不重排帧、180ms 淡入/`reduce_motion`、
  仅直接子项前纸、空/坏文档占位、模型目录懒加载进入读/离开释放未在模型页保持 0 驻留,均有实现与
  测试/探针记录;`snapshot` 复用 target 空闲 2s 释放逻辑正确(否则下帧续约 `request_repaint_after`)。
- **安装器**:`aimio-md.iss` 从 exe 版本资源取版本、`.md` ProgID/OpenWith/Capabilities 键路径与
  卸载清理标志齐备;交互/静默两个 `[Run]` 互斥(`postinstall skipifsilent` 与 `skipifnotsilent`)。

Verdict: 仓库整体仍健康(门禁全绿、Q-152 的 20 项大部分真实落地、Q-154~Q-158 的核心内存/按需设计
方向正确),但本轮抓到 3 个 Must fix:超深 Markdown 仍可栈溢出杀进程(上轮修复的残留崩溃面)、
源码编辑器打字/折行不跟随光标(高频可见缺陷)、编辑器写命令在隐藏编辑器与翻译只读期间仍可改文档。
先修 1-3;随后修 4-6(远程图模糊、网络盘每秒 UI stat、单实例转发永久失效),7-9 随批次收。
Lean: -~60 行, -0 依赖可能。(删掉宫格死掉的定时刷新/退避/后台重建线程,以及 `word_right` 一行死代码。)

Not checked: `aimio-translate` / `aimio-config` / `aimio-update` / `aimio-md` 的其余旧文件未逐行重读
(沿用 audit 18 结论,只抽验 Q-152 修复点);`preview` 渲染栈细节(`md_view`/`md_inline`/highlight 语言
表/math tex 排版/mermaid sequence/svg/gif 内部)、`ui/` 组件目录、`examples/mem_probe.rs` 逐行、
`.ftl` 文案内容、docs 正文未审;cpui 上游源码只查了 `Bitmap::from_png/from_jpeg/from_webp` 的解码
尺寸门;未发真实网络请求、未实测 SMB/网络盘、未实跑安装器、未做实机 UI 验收;发现 1 为运行验证,
发现 2/3/4/5/6/7/8 为代码审查推断(其中 5 的网络盘延迟未实测)。

## 更新记录

- 2026-12-18:初稿(全仓深审新代码 + 上轮修复抽验 + 深层嵌套解析运行探针;发现清单供建 Q 行认领)。
- 2026-12-18:Q-159 修复全部 10 项并补回归测试（见 roadmap Q-159 / CHANGELOG）；原结论冻结不改。
