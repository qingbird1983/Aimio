# 39-全仓健康审计(ponytail-audit,2026-12-27,Q-219/Q-220/Q-221/Q-205/Q-206 之后)

- 状态:定稿
- 日期:2026-12-27
- 关联:[research/38 上一轮](38-ponytail-audit-2026-12-27.md) · [roadmap 看板](../roadmap/00-roadmap.md) §1/§3 · Q-205-A/B / Q-206 / Q-219 / Q-220 / Q-221 · [ADR-0024](../adr/ADR-0024-rename-aimio-and-release-channel.md)
- 何时读:建下一批修复 Q 行认领发现时;核对 CLI 写盘原子性、settings 脱敏、update 安装链路、bridge 消费纪律时
- 方法:按 `ponytail-audit` 技能执行的只读静态审查,**不改任何代码**。基线 `48df7f8`→HEAD `1336e4f`(26 提交,+7,718/-1,615;全仓 553 个 `.rs`、约 15.7 万行)。本轮重点:① 基线以来五个批次的全量 diff(Q-219 修复 / Q-220 打磨 / 正名 Aimio+关于页更新接线 / Q-221 途中修复 / Q-205-A 动作注册表 + Q-205-B·Q-206 CLI 域命令与 GUI-bridge);② 38 号 Not-checked 区补漏(undo/redo、document 编辑事务、typeset/scene、semantic HTML);③ 38 号 10 条发现的闭环复核。执行方式:6 路并行深审子代理(CLI/actions+bridge/菜单快捷键/path+config+update/settings_update/功能页+补漏)→ **全部发现逐条亲自交叉核实后定级**(期间撤销 1 条子代理误判、修正审计者自身 1 条误判,见「证据」)。
- 证据:结论均有 文件:行 与双侧 grep/git show 支撑。**本轮跑了门禁**(只读未改码,当前 HEAD 实测):全量 `cargo test --workspace --offline -- --test-threads=1` **1295 passed / 0 failed / 1 ignored**(114 targets,`tmp/q39-test.log`);`cargo fmt --all -- --check` exit 0;`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0;`check-size` 通过(briefs 82>30、tmp 309>20 两项既有提醒);`check-secrets` 通过。交叉核实纠正记录:cpui `Ui::quit()` 走 `runner.rs:227` `requests.quit → event_loop.exit()` **硬退**、不逐窗询问 `close_requested`(那条路径仅 macOS `Event::Quit` 用)——据此把「安装丢子窗口数据」定为 Must 1,并撤销审计者此前误判的「Installing 态卡死」(硬退不会卡)。

What this repo does(本仓做什么):同 38 号——单用户 Windows 桌面 Markdown 翻译阅读编辑器,parse→semantic→typeset→scene 唯一渲染基座四页共用,逐段翻译分级缓存导出 `.zh.md`;本轮新增:36 动作注册表(`aimio-actions`)、CLI 域命令(`edit`/`export`/`batch`/`workspace`/`translate`/`settings`)、单实例 GUI-bridge、应用内更新全链路接线(检查→下载→安装)、v0.1.0 测试版发布。**本轮假设负载**同前:单人单进程、个人库几百~几千篇 `.md`、60fps 交互;新增假设:脚本经 CLI 批量处理文档、普通家庭网络下的发布升级。

## 发现(编号连续;Must 1 / Should 9 / Nice 10)

### Must fix

**1. 应用内更新「安装」会静默丢掉文档子窗口的未保存编辑**(`crates/aimio-app/src/settings/settings_update.rs:395-408`;cpui `third_party/cpui/crates/cpui/src/app/runner.rs:227-230`)
- **What:** `start_install` 只查当前会话 `app.dirty`,成功路径 `run_installer` + `ui.quit()`。cpui 的 quit 是硬退(`requests.quit → event_loop.exit()`),**不经过** `close_requested` 的脏文档拦截(该拦截只挂在窗口 X / macOS 退出事件)。
- **Problem:** 主窗口干净 + 任一文档子窗口(`doc_windows.rs:70` 每窗独立 `Box<App>`)有未保存编辑 → 安装启动即全进程退出,子窗口改动丢失;子会话译文缓存同样无人落盘。原文仅由「保存」写回的边界使退出不会自动保存。
- **Fix:** 守卫改全窗口:`if app.dirty || app.doc_windows.sessions.values().any(|s| s.dirty)` 拒绝并 toast;或安装前逐会话走一遍保存确认。
- **If we skip:** 每次发布升级都可能收到「更新后稿子没了」。

### Should fix

**2. CLI 自造 `atomic_write` 三缺,是 CLI 全部写盘(含写原文)的共同路径**(`crates/aimio-cli/src/envelope.rs:81-127` vs `crates/aimio-config/src/atomic.rs:31-48`;写原文调用点 `commands/edit/mod.rs:103`)
- **What:** 无 `sync_all()`(rename 后断电页缓存可空/半截)、临时名 `.{name}.tmp-{pid}-{n}` 不被启动清扫的 `*.aimio-tmp` 识别(进程死在 write/rename 之间即永久残留用户目录)、无父目录自动创建。config 版三项俱全。
- **Fix:** `envelope::atomic_write` 改一行转发 `aimio_config::write_atomic`(cli 已依赖 config),删自造实现(约 -40 行)。
- **If we skip:** 断电/崩溃窗口下原文损坏;两套原子写持续分叉。

**3. `settings show` 泄露代理 userinfo 凭据**(`crates/aimio-cli/src/commands/settings.rs:49-72`;`crates/aimio-config/src/proxy.rs:77-89`)
- **What:** `redact` 只处理 `providers[].api_key`;后端 `normalize_proxy_address` 明确支持并原样保留 `socks5://user:pass@host:port`。
- **Problem:** 配置带认证代理时,`show` 的 stdout / `--output` 派生文件输出明文 `user:pass`——与该命令「脱敏」核心卖点矛盾。
- **Fix:** `redact` 增对 `proxy.address` 的 `@` 检查,userinfo 段替换 `<redacted>`(保留 scheme+host)。
- **If we skip:** 凭据进终端/日志/派生文件。

**4. `edit --in-place` 零改动也重写原文;`--output <源文件>` 是无保护旁路**(`crates/aimio-cli/src/commands/edit/mod.rs:97-104`)
- **What:** 写盘只看 `in_place` 不看 `state.changed`,写的是 `export_markdown` 规范化产物(承认存在 roundtrip 不保真内容);export/translate/settings 都过 `ensure_output_not_source`,edit 不过;末尾换行补全仅在 in_place 分支(等价的 `--output` 路径丢末尾换行)。
- **Problem:** `--ops '[]' --in-place f.md` 对含不保真内容的文档静默改写(mtime 也变);`edit --input f.md --output f.md` 绕过 in_place 全部校验且产物不一致;正文 CRLF+裸 `\n` 结尾时换行写法被改。
- **Fix:** in_place 前 `if written != source` 才写;edit 的 `--output` 同样过 `ensure_output_not_source`;换行补全两条路径共用。
- **If we skip:** 「原文仅由保存写回」红线在 CLI 面出现静默旁路。

**5. bridge 转发失败误报成功,还意外把已有实例拉到前台**(`crates/aimio-app/src/boot.rs:43-60`)
- **What:** `AlreadyRunning` 分支是 if/else-if 链:`send_bridge_to_running` 失败后落到 `send_focus_to_running()`(发 focus 拉前台),再失败才 `notify_running()`,最后 `return Ok(())` exit 0。无效 id 的 exit 2 只覆盖本地校验。
- **Problem:** 实例挂起/管道被抢注时,`--bridge settings` 得到:窗口被拉前、动作没执行、弹「已在运行」、退出码 0——脚本无法区分成败(正式版无控制台,退出码是唯一信号)。
- **Fix:** bridge 分支失败即 `std::process::exit(2)`,不落 focus/notify 链。
- **If we skip:** 脚本化调用故障时全部误报成功。

**6. bridge 消费绕过 quick-open 弹层与块拖拽两道阻断**(`crates/aimio-app/src/single_instance.rs:110-118` vs `crates/aimio-app/src/shell/shortcuts.rs:126-137`)
- **What:** 本地键在弹层打开时只放行 Ctrl+P、拖拽中全阻断;`apply_pending_bridge` 一律照常执行。
- **Problem:** 弹层开着收到 `--bridge settings` 直接切页,两层 UI 状态叠加;拖拽中 `--bridge toggle-sidebar` 中途改侧栏宽度。
- **Fix:** 消费入口复用同样两道闸(弹层时只留 quick-open id;拖拽中本帧整队挂起)。
- **If we skip:** 远程触发比本地键盘权力大,弹层/拖拽态表现怪异。

**7. bridge 消费端零端到端测试,删掉消费调用现有测试全绿**(`crates/aimio-app/src/app.rs:540`;`crates/aimio-app/tests/` grep `pending_bridge` 零命中)
- **What:** 现有覆盖只有三层局部:白名单守卫、投递路由单测、CLI 命令落地守卫;「投递后动作真正改变 App 状态」无任何测试;boot 的 exit 2 校验内嵌 `run()` 不可测。
- **Fix:** 抽 `validate_bridge_args` 纯函数 + Harness 用例:push 六个 id 跑一帧断言 `sidebar_open`/`quick_open_open`/`layout` 变化与非法 id 丢弃。
- **If we skip:** Q-206 的机械守卫声称在消费端是空的。

**8. 工作区根匹配「三胞胎」排序 key 口径互不相同**(`crates/aimio-workspace/src/path.rs:201-209 / 214-230 / 246-253`)
- **What:** Q-219 抽出 `longest_root` 骨架,但三个变体 key:`workspace_root_for` 用 canonicalize **未剥 `\\?\` 前缀**长度;`workspace_root_for_original` 用剥前缀长度;`workspace_root_for_normalized` 用 lowercase 折叠后长度。
- **Problem:** 带前缀虚增 4 字符,与离线根回退原文比较时可翻转最深层根(平局取末位);嵌套根+离线根场景三个入口可判给不同工作区。38 号发现 10 只记录两份同构,本次固化成三处口径。
- **Fix:** 三处 key 统一为剥前缀(或归一)后长度,约 3 行。
- **If we skip:** 「文档归属哪个工作区」随调用入口漂移。

**9. `workspace_root_for_original`(8.3 短名修复核心)零测试**(`crates/aimio-workspace/src/path.rs:214-230`;唯一调用 `crates/aimio-app/src/gallery/mod.rs:87`)
- **What:** 0df3329 修复 CI `RUNNER~1` 打不开宫格的核心函数,全仓无任何测试触达;「canonicalize 失败 continue」「返回原始写法」两个关键行为回归即无声失效(宫格栈与无 IO 前缀匹配静默失配,CI 机器才复现)。
- **Fix:** path.rs 补单测:短名/不可达根混合,断言返回原始元素;或 gallery 集成测试走兜底分支。约 +15 行。
- **If we skip:** 唯一无护栏的新逻辑分支,ADR-0024 记录的 CI 故障可原样复发且无红灯。

**10. update 解析的「tag 不可解析」分支零测试,错误文案误导**(`crates/aimio-update/src/github.rs:105-110`)
- **What:** `parse_release` 成功但 `version::parse` 失败的条目记 `MissingField("tag_name")` 跳过;现有测试的 broken entry 只有 draft 与无资产。若列表只有怪异 tag(如 `release-1.0`),用户看到「missing field: tag_name」而 tag_name 明明存在。
- **Fix:** 补单测(怪异 tag 被跳过、纯怪异列表报错);文案换 `NoInstallerAsset` 更贴切,一行。
- **If we skip:** 放宽 tag 规则时该保守分支回归不可见;排障被误导。

### Nice to have

**11. `skip_version` 死字段 + 7 个死 i18n key:「跳过版本」只落了一半**(`crates/aimio-config/src/model.rs:468`;两语言 settings.ftl 的 dialog-*/install-now/skip-version/remind-later/skipped 7 key 全仓 0 引用)——数据结构与文案备好,对话框 UI 未做,`skip_version` 零写入点。删或补 UI 归所有者定方向。

**12. 下载无取消入口,`Cancelled` 回落分支是死代码**(`settings_update.rs:384` token 创建即丢;`:255-260` 永不可达)——后端取消能力完整,UI 无按钮;或接通(存 token+加取消按钮)或删分支,明确产品取舍。

**13. 下载完成收割帧内 `fs::metadata`**(`settings_update.rs:252`)——字面违反「UI 帧只收割」;TEMP 落慢盘时卡帧。后台线程 send 前取好 size 随 `Ok` 传即可。

**14. batch 的 `{requests,failed}` summary 是死数据,永不输出**(`crates/aimio-cli/src/commands/batch.rs:136-141`;main.rs:28-30 对 batch 直接输出 text 不套 envelope)——写了没人消费;追加 summary 行或删 data。

**15. batch 失败判定靠 `contains("\"ok\":false")` 字符串匹配**(`batch.rs:130`)——当前命令集无误判(已核实全部输出形状),但「成功 data 不得含 ok:false」是无人看守的隐藏约束;改 `run_line` 返回 `(String, bool)` 即除根。

**16. 每个 edit op 3 次全文档 `semantic_hash`**(`commands/edit/ops.rs:300` before、`:536` after、`finish_plan` 内部一次)——5MB×500 ops 的 batch 行秒级放大;State 缓存上次 after 即可 -1 次,后端 `doc_hash` 公开化可清零。

**17. CLI op 无法清除 callout;`toggle_task` 后端有、op 集无入口**(`ops.rs:460-479` kind 恒 `required_str`;后端 `document/source.rs:194` 支持 `None`、`document/edit/ops.rs:459` 已实现)——批量修文档要绕道 paste;kind 改 optional + 加一个 op 分支。

**18. 源码编辑器每帧两次光标行量测**(`crates/aimio-app/src/editor/view/mod.rs:157-163` 帧首与 `:195-199` 画布闭包同参数重算 `caret_target`;cpui measure 仅单条缓存必失效)——大代码行每帧多一次完整 shape;捕获帧首结果进闭包即可(richtext 版已是单算复用)。

**19. 键位冲突守卫不识别同义写法**(`crates/aimio-actions/src/lib.rs:445-472` `cpui_shortcut_key` 即 lowercase,注释自承「仅形状」)——`mod-s`/`ctrl-s` 判不出同键;当前 25 条默认已全量人工核对无冲突,纯向前风险;守卫内 `replace("mod-","ctrl-")` 一行即可,不必引 cpui。

**20. `HtmlCache` 从未接线,模块注释与实现不符**(`crates/aimio-markdown/src/semantic/html/mod.rs:35-64`;唯一消费 `html_bridge.rs:25` 直调无缓存 `blocks_of`;structure_guard 只守结构体存在)——注释宣称「三路径共用缓存」不实;删缓存改注释或真接线(LayoutCache 持有),接线时把「满则全清」改单条淘汰。

## 其余更小的项(未编号,合计约 10 处)

- CLI:`rows_action` 对 spec 中不存在的工作区路径静默输出空行(与 scan 的 NOT_FOUND 口径不一);`next-path` 不校验 `--base` 合法性(现成 `valid_component` 未调用,计划路径可越出目录);`table_edit` 的 `unwrap_or(usize::MAX)` 死防御(32 位才失真);`--bridge` 与路径混用时已有实例只转发动作丢路径(文档注明互斥即可)。
- platform:`send_to_running` 无 bridge 前缀过滤(当前注入链打不通——boot 有 `path.exists()` 前置且 Windows 路径禁控制字符,已双侧核实;未来调用点加固项)。
- 注释/文案:`shortcuts_defs.rs:22` Strikethrough 注释仍写 Ctrl+Shift+X(注册表真源 `mod-shift-d`);`same_spelling` 的 ASCII 折叠使 export 在大小写敏感 FS 上多拒(方向安全,产品仅发 Windows,注释注明即可)。
- 测试:`export_text.rs`(421 行新后端)仅 2 个单测(代码块转义/引用/任务列表分支无断言,CLI 集成测试兜底)。
- update:`sweep_stale_parts` 只清当前资产名的 `.part-*`(测试断言为有意行为;跨版本残留依赖 %TEMP% 兜底,通用前缀清扫两行)。

## 已核实为有意决策、不作为发现的项(留档防修复轮误改)

- **tooltip 收口**(Q-220):CHANGELOG 明文列出移除范围与守卫删除,所有者已验收;已知代价:宫格时间列完整时间暂无查看途径(Q-204-F 曾专为此设计)、截断路径/URL 无替代全文途径——如需回补仅时间列一处。
- **应用内更新一律含 prerelease、单渠道**、**旧 `%APPDATA%\Aimio-MD` 不迁移**(ADR-0024 明文)。
- **v7→v7 快捷键归一不落盘**:keymap/录制/save 三处归一兜底,行为正确,仅每次启动重复归一(无害)。
- **env `AIMIO_MD_*`→`AIMIO_*`、管道名 `Aimio-single-instance`、图标/消息框改名**:与 ADR-0024 一致,全仓无旧名残留(structure_guard 的 `AIMIO_MD_LEGACY_PREVIEW` 是故意保留的禁串)。

## 38 号发现闭环复核(10 条:8 闭环、1 部分、1 转化)

- 发现 1/2(编辑页 O(N²)、查找高亮全量量测):**已修**(`richtext/blocks.rs:92` 直接按 kind 过滤零 find_block;`richtext/find.rs:172-193` 帧首 block_bounds 预筛),各有新测试。
- 发现 3(modified_since 拒绝正例):**已修**(`workspace/document.rs` mtime 变更断言)。
- 发现 4(DocumentColors 镜像):**已修**(34→8 字段,allow 移除,保留字段全有读取点)。
- 发现 5(5 个死导出):**已修**(diff -22 行)。
- 发现 6/10(same_path/折叠/骨架合并):**已修**(`same_path_resolved` 收敛 translate、`folded_path` 合并、`longest_root` 抽出)——但骨架三处 key 口径未统一,转化为本轮发现 8。
- 发现 7(.part 清扫):**部分修复**(只清当前资产名,见未编号项)。
- 发现 8(bg_pool panic 留痕):**已修**(eprintln+单测)。
- 发现 9(folder_accessed 封顶):**已修**(半年窗口+200 条+三断言测试)。

## 本轮覆盖良好、核实无问题的重点(留档)

- **Q-219 全部 diff 等价性**:38 号修复逐项复核通过(见上);`longest_root` 抽取、`folded_path` 合并对实际输入域(`\\?\`/UNC/混合分隔符)逐行等价。
- **CLI 编辑 op ↔ 后端语义**:字节偏移+char boundary 校验、BlockId 直传、changed 判定覆盖 marks 变更,无 byte/char 混用;batch 坏行隔离 8 种行形态全覆盖;translate 命令零网络零凭据;schema 手写形状与实际输出逐命令比对一致。
- **actions 注册表同源声称**:36 动作 ↔ Action 枚举双向锁定、25 默认键全唯一且与旧 31 条逐字一致、36 label key 中英全存在、菜单/快捷键/提示单一来源、文档矩阵机械守卫实跑通过;旧下划线 id 三层归一、用户自定义键位不丢。
- **bridge 管道安全**:白名单精确六项且写盘动作确不在内(双向测试);`classify` 前缀互斥、128KB 截断、坏 UTF-8 丢弃、监听线程不退出等既有防御未被削弱;多窗口路由竞态(retain→poll 顺序)有测试。
- **update 新接线**:sha256 增量校验、资产名两层分隔符拒绝、URL 仅取 API browser_download_url 且 https 前缀测试锁定、VERYSILENT+detached spawn、三层 HTTP 超时;`load_read_only` 与 `Config::load` 同走 `load_inner` 唯一分支差异=写盘,有双向对照测试。
- **38 号 Not-checked 区补漏全绿**:undo/redo(快照式事务/合并条件/光标恢复/dirty 基线一致性/内存预算)、document 编辑事务(越界全走 Result、首末块/空文档/跨叶删各有路径)、wrap.rs 断行(UAX#14+禁则+字素回退)、BlockCacheKey 12 维失效键、scene 无除零负尺寸、HTML 解析(64 层上限/自动闭合/字节边界)。
- **dir_cache 收割竞态修复**(先清句柄再 drain)与新测试;**display_menu 根视图判定**修复正确。

## Verdict / Lean / Not checked

Verdict: 健康度高——本轮唯一 Must 是新接线的应用内更新安装路径(发现 1,数据丢失,修法一行级);Should 集中在三条新交付面的边界:CLI 写盘(2/4)、settings 脱敏(3)、bridge 消费纪律(5/6/7)。修复轮建议顺序:1 → 2 → 3 → 4/5 → 8/9 → 其余。Q-219 对 38 号的修复质量总体扎实(8/10 闭环,1 部分修复,1 条骨架合并后口径残留)。

Lean: `net: -80 lines, -0 deps possible.`(发现 2 -40、20 -30、11/14 删死代码与死 key -15、18 -3;多数其他发现是 +测试。)

Not checked: `third_party/cpui` 上游快照内部(仅核 quit/measure/tooltip 三个语义点)、`docs/` 内容、`installer/*.iss` 实装细节(仅审版本来源与 digest 链路)、`xtask/`、实机 GUI/性能实测、`aimio-markdown` parse/semantic/render 深层算法(36 号全量审过,本轮由子代理抽查 B4-B7);fmt/clippy/test 门禁为只读实测,未运行修复。

## 更新记录

- 2026-12-27:初稿(基线 `48df7f8..1336e4f`;6 路并行子代理深审 + 逐条亲自交叉核实;Must 1 + Should 9 + Nice 10 共 20 条编号项 + 未编号小项约 10 处;汇总约 -80 行 / -0 deps;本轮新增覆盖:CLI 六命令与 export_text 后端全量、actions 注册表、GUI-bridge 全链路、应用内更新接线、Q-219/220 diff 等价性、undo/redo 与编辑事务等 38 号 Not-checked 区)。
