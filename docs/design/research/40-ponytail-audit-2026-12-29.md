# 40-全仓健康审计(ponytail-audit,2026-12-29,Q-222 修复轮 / Q-223·Q-224 / v0.1.1 / Phase-27 / Q-226 / Phase-28 之后)

- 状态:定稿
- 日期:2026-12-29
- 关联:[research/39 上一轮](39-ponytail-audit-2026-12-27.md) · [roadmap 看板](../roadmap/00-roadmap.md) §1/§3/§4/§5 · Q-223 / Q-224 / Q-226 / Phase-27 / Phase-28 · [ADR-0025](../adr/ADR-0025-multi-format-viewing-content-categories.md)
- 何时读:建下一批修复 Q 行认领发现时;核对图片缩略内存预算、typeset 缩放基准口径、update 直连超时、EXIF 方向、只读查看器护栏时
- 方法:按 `ponytail-audit` 技能执行的只读静态审查,**不改任何代码**。基线 `1336e4f`→HEAD `177d9f2`(24 提交,+12,978/-4,872;全仓约 15.8 万行)。本轮重点:① 基线以来七个批次的全量 diff(Q-222 Should 2-10/Nice 11-20 修复 / Q-223 测试并行 / Q-224 长函数拆分 / v0.1.1 发布 / update 直连+代理回退与启动播报 / Phase-27 阅读偏好与字体切换 / Q-226 代码块·Mermaid 卡片统一+f368b45 / Phase-28 多格式查看与只读查看器);② 39 号 20 条发现闭环复核;③ 39 号 Not-checked 区再补漏(typeset 极端输入、query/caret 边界、scene 空文档、media 状态机)。执行方式:4 路并行深审子代理(Phase-28 只读查看器 / Q-222 闭环复核+Q-223·Q-224 / Phase-27+update+预览重开+Q-226 / markdown 触碰区+守卫)→ **全部发现逐条亲自交叉核实后定级**(12 条编号发现全部复核属实,无撤销)。
- 证据:结论均有 文件:行 与双侧 grep/git show 支撑;两路子代理独立收敛到同一发现(缩放基准,见发现 2)互为印证。**本轮跑了门禁**(只读未改码,当前 HEAD 实测):`cargo fmt --all -- --check` exit 0;`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0;全量 `cargo test --workspace --locked --offline -- --test-threads=1` **1357 passed / 0 failed / 1 ignored**(117 targets,与 Phase-28 验收基线一致);`check-size` 通过(briefs 82>30、tmp 515>20、活文档 156>150 三项既有提醒);`check-secrets` 通过(395 文件)。

What this repo does(本仓做什么):同 39 号——单用户 Windows 桌面 Markdown 翻译阅读编辑器,parse→semantic→typeset→scene 唯一渲染基座四页共用,逐段翻译分级缓存导出 `.zh.md`;本轮新增:Phase-27 文档阅读偏好(字号/行距/段距)与字体切换、Q-226 代码块与 Mermaid 统一卡片、Phase-28 多格式内容查看(文本/代码只读查看器 + 图片查看器,格式按类建模,新格式默认不勾)、update 直连优先+代理回退与启动播报、v0.1.1 正式发布、CI 测试改并行。**本轮假设负载**同前:单人单进程、个人库几百~几千篇 `.md` 加上本轮新开放的图片/文本目录(几十~上千文件)、60fps 交互;普通家庭网络(含高延迟直连)下的更新检查。

## 发现(编号连续;Must 1 / Should 5 / Nice 6)

### Must fix

**1. 图片卡缩略缓存无容量上限、并发解码无预算,大图片目录滚动内存无界增长**(`crates/aimio-app/src/gallery/thumb/image.rs:23-39,58-110`;清空时机 `crates/aimio-app/src/gallery/thumb/prefetch.rs:92-95`)
- **What:** `ImageThumbs.entries: HashMap<PathBuf, ImageThumb>` 是 Phase-28 新增的图片缩略缓存,滚过的图片卡解码位图(`Rc<ImageContent>`)常驻其中;`spawn_decode` 每张卡直接起线程,无在途上限。宿主与 md 矢量缩略同一 `ThumbStore`(state.rs:91),但 md 侧有 `enforce_bounds` 双预算(`aimio-gallery/src/thumb.rs:10-12` MAX_DOCS=128 / MAX_BYTES=12MB),图片侧只有「切目录/离开宫格 `clear_all`」一条整体释放路径。
- **Problem:** 设计稿明文承诺「内存预算沿用缩略缓存上限」(`specs/phase-28/00-multi-format-viewing.md:59`)未兑现;同目录内滚动 entries 只增不减。触发场景:勾选图片类后在上千张图的目录滚动——普通卡约 3MB/张,竖长图受 `MAX_DECODED_PIXELS=8M px` 封顶(`decode.rs:109`)即 32MB/张,滚几百张即 GB 级常驻直到切目录;首次停稳时可见+预取各卡同时起解码线程,峰值内存同样无界。
- **Fix:** `ImageThumbs` 补与 `docs` 同款 `enforce_bounds`(条数/估算字节,按就绪时间逐出最旧,content 就绪处调用;注意图片单张预算应大于 md 的 12MB,建议按 8M px 32MB/张量级定),`spawn_decode` 套用既有 `MAX_DOCS` 任务窗口或在途计数。复用现有模式,不新增机制。
- **If we skip:** 长会话浏览图片资料库内存持续增长;与设计稿承诺不符,2560 解码档位下很快可感知。

### Should fix

**2. Phase-27 缩放基准只改了规格表:typeset 层 20+ 处局部 `z = body.size / 16.0` 仍按旧基准 16,默认档装饰常量整体隐性缩小 6.25%**(`crates/aimio-markdown/src/render/typography.rs:295` vs `crates/aimio-markdown/src/typeset/blocks.rs:16,228,318`、`cache_estimate.rs:15,38,92`、`images.rs:61,177`、`footnote_layout.rs:24`、`diagram_card.rs:28,196`、`media_card.rs:29`、`layout.rs:368`、`layout_flow.rs:81,228`、`table_layout.rs:82,164`、`code_card.rs:191`、`inline_query.rs:28,172`)
- **What:** Phase-27 把规格表缩放改为 `z = 字号 / 15`(`READING_FONT_SIZE_DEFAULT=15`,标准档 z=1);但 typeset 内部所有装饰常量(表格块距 22z、callout 内距 16z·24z、图片块留白 16z·18z、脚注标记宽 36z、Mermaid 卡内距 18z、媒体源码卡按钮几何、表格描边、下划线粗细 `/14.0`、语言胶囊最小宽 `/14.0`)的局部 z 仍写死 `/16.0`。
- **Problem:** 设计稿两处明文承诺「标准档 z=1:…既有非正文常量保持现状大小」(`plans/phase-27-document-appearance-prefs.md:26,54`)。默认 16 时这些 z=1 是现状;默认改 15 后 z_local=0.9375 而规格表 z=1——同一「标准档」两套口径:表格块距 22→20.625、Mermaid 卡内距 18→16.875 等,默认观感整体 -6.25%;字号调 28 时规格表按 1.867 缩而装饰只按 1.75,档位间持续漂移。验收 A4 只核了块间距与标题边距,未覆盖这批散落常量。
- **Fix:** typeset 局部 z 统一改 `typo.body.size / READING_FONT_SIZE_DEFAULT`(或 `Typography` 暴露 `z` 一处消费);`/14.0` 类按新代码默认 13 重定标;补标准档断言(block_spacing(Table)==22、callout pad==16)锁口径;同步修正依赖旧口径的测试断言。
- **If we skip:** 默认档视觉与设计稿/改动前有 6% 隐性缩小且档位间不成比例;后续动字号基准每次再多一处分叉。

**3. 无代理用户的更新直连检查超时预算从 15s/30s 缩到 4s/8s**(`crates/aimio-update/src/github.rs:73-80,265-266`;切换点 `crates/aimio-app/src/settings/settings_update.rs:328`)
- **What:** `fetch_latest_resilient` 的超时只看 `candidate.is_some()`:直连尝试一律用 `DIRECT_*`(4s/8s),代理才用 `DEFAULT_*`(15s/30s);`start_check` 已从 `fetch_latest` 全量切到 resilient。
- **Problem:** 短超时的设计动机是「直连快试、失败回退代理」;但 `proxy=None` 的用户没有回退目标,唯一一次尝试却拿 4s/8s。触发场景:高延迟直连网络访问 `api.github.com` 响应 8~30s——修复前能成功,现在手动检查直接报失败、启动自动检查静默失败。
- **Fix:** `try_fetch` 闭包按 `proxy.is_some()` 分支:有回退目标才用 DIRECT 短超时,无代理用 DEFAULT 15/30。一行改动。
- **If we skip:** 慢速直连用户的更新检查成功率较修复前下降,感知为「更新功能坏了」。

**4. JPEG EXIF 方向不应用,手机竖拍照片在查看器与缩略图中横倒**(`third_party/cpui/crates/cpui/src/ui/image.rs:100`;绘制处 `crates/aimio-app/src/workspace/viewer/image.rs:198-205`)
- **What:** 查看器与缩略图经 `CpuiCodec`→`Bitmap::from_jpeg`(zune_jpeg)解码,cpui 文档明说 "The metadata orientation is not applied";`aimio-markdown::media::image` 全目录无 orientation/exif 补偿,查看器按解码尺寸直接适配显示;Phase-28 report 已知问题清单未记录。
- **Problem:** EXIF orientation=6/8 的手机竖拍照片(最常见用户图片来源)像素数据是横的,查看器按横图适应并把照片横着画,缩略图同样横倒——本轮把图片类开放为可查看后首次成为主路径的用户可见缺陷。
- **Fix:** 在 `aimio-markdown::media::image` 的 JPEG 分支后读 EXIF orientation,按 3/6/8/2 旋转 RGBA 与宽高(几十行);上游候选按仓库惯例登记。
- **If we skip:** 手机照片资料库用户第一次打开查看器就看到躺倒的照片。

**5. `edit --in-place` 对 roundtrip 不保真文档零改动仍会静默改写(39 号发现 4 残留)**(`crates/aimio-cli/src/commands/edit/mod.rs:107`)
- **What:** 39 号 Should 4 的修复采用 `if in_place && written != source` 才写盘;`state.changed`(op 是否真实生效,`:115` 已输出)未参与判定。
- **Problem:** 不保真内容必然 `written != source`,「`--ops '[]' --in-place f.md` 静默改写含不保真内容的文档(mtime 也变)」原场景未消除;修复实际消除的是保真内容的无谓重写,`--output` 闸与换行两个子项已彻底修复。
- **Fix:** 判定改 `in_place && state.changed && written != source`,或零 op 时直接跳过写盘。
- **If we skip:** 「原文仅由保存写回」红线在 CLI 面仍有一个已知静默旁路形态(非本轮新引入)。

**6. 设计稿 D1 承诺的「扩展名表 ↔ `file_kind`」漂移锁测试未实现**(`docs/design/specs/phase-28/00-multi-format-viewing.md:38`;全仓 `extensions()` 无跨表测试引用)
- **What:** 设计稿明确要求 workspace 加测试锁:格式表所有扩展名经 `file_kind` 落对应大类,防两表漂移。`file_kind.rs` 只有自身表测试;当前 78 个开放扩展名经人工比对全部落在 `file_kind` 表内,无实际漂移——缺的只是护栏。
- **Problem:** 下轮加扩展名(PDF 或常规扩展)而 `file_kind` 不认识时,侧栏图标/列表分类静默漂移,无测试拦截。
- **Fix:** 补十几行锁测试:遍历 `ContentFormat::AVAILABLE` 的 `extensions()`,断言 `file_kind("file.{ext}")` 落对应大类。
- **If we skip:** 设计稿验收口径未兑现项;扩展格式时两表漂移无红灯。

### Nice to have

**7. CLI 未暴露 `--paragraph-spacing`,无头渲染与 app 预览在段距 ≠ 8 时几何不一致**(`crates/aimio-cli/src/commands/schema/input.rs:159-166`;`crates/aimio-cli/src/commands/render.rs:103`)——同一提交同步了 font-size/line-height 默认值但漏了同维度参数;`RenderStyle::new` 走两参 `from_reading` 段距恒 8。补参数与 schema 字段即可,影响面仅 CLI 无头产物。

**8. batch `run_line` 的成功 bool 无消费者**(`crates/aimio-cli/src/commands/batch.rs:155-160`)——Nice 15 修复让 `run_line` 返回 `(String, bool)`,调用方 `_ok` 丢弃;注释已自述「供需要汇总的调用方使用」属预留。接 `--summary` 或注明保留,二选一。

**9. rows_action warnings 与 next-path `--base` 两处修复零测试**(`crates/aimio-cli/src/commands/workspace.rs:300-312,491-496`)——均为 39 号未编号项的修复,`tests/` grep 断言文案零命中;domains.rs 各补一条断言(约 +10 行),防守卫误删静默失效。

**10. bridge 消费端拖拽闸无自动化测试**(`crates/aimio-app/src/single_instance.rs:116`)——39 号 Should 6 两道闸中 quick-open 挂起有用例,拖拽挂起分支没有;比照现有用例注入拖拽态断言整队挂起。

**11. md 正文相对链接指向 `.txt`/`.png` 等已开放格式仍走系统默认程序**(`crates/aimio-workspace/src/links.rs:83-85`)——`is_markdown_link` 只认 `.md`;Phase-28 后这些文件应用内可见可打开,同一文件两种打开途径行为不一致(设计稿未覆盖此路径)。文档目标判定改 `document_kind(path).is_some()` 或显式记 backlog。

**12. `ImageThumbs.render` 每帧对每张可见卡同步 `fs::metadata`**(`crates/aimio-app/src/gallery/thumb/image.rs:58-59`)——每帧约 20-30 次 stat;md 缩略的 mtime 校验走后台批量 stat。卡顿风险低,并入 `prefetch.rs` 既有 stat 机制或秒级节流即可。

## 已核实为有意决策、不作为发现的项(留档防修复轮误改)

- **Phase-28 口径**(roadmap 决策日志 2026-12-28 / ADR-0025 / CONTEXT):新格式默认不勾(全新与旧配置只默认 `.md`)、未开放格式不扫描不显示、图片查看器整窗原始输入判定、2560 单档无二次重解码、`layout/page_locked` 切回 md 重置默认布局(既有口径)、PDF 拆下一轮另评。
- **文本查看器丢撤销历史**:Q-211 已记录的页面工作集口径;只读查看器无编辑,不受影响。
- **lib 版 `wait_idle` 不等 `thumbnails_pending` 而集成版等**:有意分层(lib 测试按需自旋如 `wait_cached`),非缺陷。
- **CLI `--output` 自动建父目录**:Q-222 修复 2 换 `write_atomic` 后的行为放宽,脚本语义增强非缺陷。
- **batch `data` 置 null**:契约变更已记 CONTEXT(Nice 14 修复的一部分)。
- **platform `send_to_running` 无 bridge 前缀过滤、`sweep_stale_parts` 只清当前资产名**:维持 39 号「有意不修」判定,留档仍在(`boot.rs:51` 前置、download.rs 注释与测试锁定)。
- **v7→v8 配置迁移旧默认(split/16/1.625→preview/15/1.4)自定义值保留**:有双向测试。

## 39 号发现闭环复核(20 条:19 闭环、1 部分闭环;未编号约 10 处逐一去向)

| # | 主题 | 判定 | 残留/去向 |
|---|---|---|---|
| 1 | 安装守卫丢子窗编辑 | **闭环** | `any_unsaved` 遍历根 `sessions` 一层即全覆盖(子窗共享根队列,无二层子窗),三分支测试锁定 |
| 2 | CLI 自造 atomic_write | **闭环** | 转发 `aimio_config::write_atomic`(fsync/`.aimio-tmp`/父目录三项俱全) |
| 3 | settings show 泄露代理凭据 | **闭环** | redact 补 proxy userinfo,双向集成测试 |
| 4 | edit 零改动重写/旁路/换行 | **部分闭环** | `--output` 闸与换行已修;不保真内容零改动重写残留 → **本轮发现 5** |
| 5 | bridge 转发失败误报成功 | **闭环** | 失败即 exit 2,不落 focus/notify 链 |
| 6 | bridge 绕过弹层/拖拽两道闸 | **闭环** | 两道闸接通;拖拽闸测试缺失 → **本轮发现 10** |
| 7 | bridge 消费端零端到端测试 | **闭环** | `validate_bridge_args` 纯函数 + 5 用例 |
| 8 | 三胞胎 key 口径不一 | **闭环** | 三处统一剥前缀长度;对 `\\?\`/UNC/大小写/8.3 四形态逐一推演等价,在线/离线翻转测试锁定 |
| 9 | 8.3 修复核心零测试 | **闭环** | 别名拼写测试 + `7a67e3d` CI 真短名补充 |
| 10 | tag 不可解析误导文案 | **闭环** | 改 `NoInstallerAsset` + 测试 |
| 11 | skip_version 死字段 + 7 死 key | **闭环** | 删净,旧配置兼容测试锁定 |
| 12 | 下载无取消入口 | **闭环** | 按钮接线 + Cancelled 态守卫防迟到打断 |
| 13 | 收割帧内 fs::metadata | **闭环** | 移至后台线程 |
| 14 | batch summary 死数据 | **闭环** | data 置 null(契约变更记 CONTEXT) |
| 15 | contains 判定字符串匹配 | **闭环** | `run_line` 返回 bool(残留未消费 → 本轮发现 8) |
| 16 | 每 op 3 次 semantic_hash | **闭环** | last_hash 缓存 + `doc_hash` 公开化,3 次→1 次 |
| 17 | op 无法清 callout | **闭环** | kind optional + toggle_task 入口,双用例 |
| 18 | 帧首两次光标量测 | **闭环** | 帧首结果复用进闭包 |
| 19 | 键位守卫不识别同义写法 | **闭环** | `normalized_shortcut_shape` 归一 mod→ctrl |
| 20 | HtmlCache 零接线 | **闭环** | 删净,守卫改锁 `blocks_of` 本体 |

未编号约 10 处去向:rows_action warnings / next-path `--base` / table_edit 死防御 / shortcuts_defs 注释 / export_text 补测试 / `--bridge` 与路径互斥注明 help / same_spelling 注释留档——已修(rows_action 与 next-path 缺测试 → 本轮发现 9);platform 前缀过滤与 `.part` 通用清扫——有意不修(有留档,见决策区)。

## 本轮覆盖良好、核实无问题的重点(留档)

- **Phase-28 只读门控纵深**:保存路径三入口全拦截(快捷键查看器白名单先行 return、更多菜单只含「打开文件」、未保存对话框因 dirty 恒 false 不可达);编辑命令层 `available` 以 `!readonly` 拦 Paste/Cut/Undo/Redo/翻译等,IME/键盘同走命令层;查找条强制无替换;未开放格式 `open_document`/`switch_to`/命令行/单实例转发四处统一拒绝;切文档清理完整(线程通道/翻译/远程图/缓存/查找),后台结果按代次+路径双校验丢弃;`save_target` 类型层只认 `Document::Loaded` 为兜底。407 行 viewer 测试覆盖键入/粘贴/复制/高亮/图片几何/错误态。
- **图片解码内存封顶链**:源 256MB 双检 → ScaleTo 2560 只缩不放 → 8M px 封顶 → GIF 64MB/512 帧;CMYK JPEG/16bit PNG/畸形图进错误页不崩溃;viewer 几何纯函数全带边界单测。
- **Phase-27 偏好进管线走唯一基座**:`App::typography/reading_style` 统一 `from_reading_with_spacing`,预览/译文/编辑共用唯一 cache,缩略图同走;`reading_style_key` 三元组变化清交互态,`paragraph_gap_bits` 进 BlockCacheKey/EstimateKey/DisplayKey 三键;字体切换经 `fonts.revision()` 整体 `reset_layout_caches` 有单测;配置 serde default + v7→v8 迁移有测试;段距 clamp 处理 NaN。
- **Q-226 卡片统一**:横滚 ScrollRegion 贴卡底且不压文本(有测试);折叠/动画帧不生成滚动区;Mermaid 内联源码区在滚动区外,横滚平移不波及;媒体槽悬停环对 Mermaid 跳过避免双环;空 diagram 走错误回退不 panic。
- **缓存键与守卫**:卡片模式维度(`code_unwrapped/collapsed/folded`)经 `BlockUiState`(Eq+Hash)整体进块缓存键,窗口/骨架键同步失效;`dependency_guard` 为目录级递归扫描,本轮新模块自动覆盖,无名单缺口。
- **39 号 Not-checked 再补漏**:typeset 极端输入(空行/深嵌套宽度兜底无除零)、query/caret 边界(越界即终止无死循环)、scene 空文档/单字符/全折叠、media 状态机(UI 线程 RefCell 无竞态、负缓存、`trim_below` 三代 LRU、GIF 防除零)全绿。
- **Q-223 测试并行隔离**:SNAPSHOT thread_local、`background_pending` 覆盖判定、`wait_idle` 的 is_finished 蕴含+settle 兜底帧、剪贴板进程锁只包系统调用;自验 10 轮全量并行留档,CI 已改并行。
- **Q-224 长函数拆分**:抽查 6 处纯搬移逐行等价(含 `layout_table` caret 克隆时序、`richtext/render` 22 行引用形式调整),无行为变化。
- **update 判定顺序与线程生命周期**:直连→代理纯函数四分支单测;后台线程有界(最坏 ~57s)、延迟 2.5s 不卡启动、send 失败无害;版本比较 semver 全套单测;启动播报发现新版本总是 toast、失败保持静默。
- **同文档预览重开**:根因修复(离开页保留唯一活文档)正确,内存有界(活文档单份),重开/新建共用入口,dirty 经 `sync_rich_to_app` 投影不丢文本;回归测试锁定。

## Verdict / Lean / Not checked

Verdict: 健康度较高——本轮唯一 Must 是 Phase-28 新交付面的图片缩略内存预算(发现 1,与设计稿承诺不符,修法是复用 md 缩略既有 enforce_bounds 模式);Should 集中在两轮新交付的口径细节:Phase-27 缩放基准(2,两路子代理独立印证)、update 直连超时(3)、EXIF 方向(4)、39 号残留(5)、护栏缺失(6)。修复轮建议顺序:1 → 2 → 4 → 3 → 5/6 → 其余。Q-222 修复质量扎实(19/20 闭环,1 条残留转化为本轮发现 5);Q-223/Q-224 等价性与隔离机制核实无恙。

Lean: `net: -5 lines, -0 deps possible.`(发现 8 的预留 bool 可删约 -5 行;其余均为 +测试/+护栏,无死代码、无冗余依赖。)

Not checked: `third_party/cpui` 上游快照内部(仅核 EXIF 声明/quit/settle/measure 四个语义点)、`aimio-markdown` parse/semantic/render 深层算法(36 号全量审过,本轮未触碰)、media 的 `remote.rs`/`svg.rs`/`decode.rs` 主体(本轮未触碰,33/35 号已审)、typeset 少数未逐行文件(`cache_estimate` 其余、`images.rs`/`layout_flow.rs`/`footnote_layout.rs` 几何细节、`table_width.rs`、`wrap.rs` 38 号已审)、Q-224 未逐字核的 8 个拆分文件(依赖同一机械搬移模式 + 门禁全绿)、`dir_view` 序列化细节(节点版本 5 覆盖)、`installer/*.iss` 实装细节、`xtask/`、实机 GUI/性能实测(EXIF 横倒与默认档 -6.25% 属视觉项,修复轮应按 standards/07 §6 跑 `shot` 对照)。

## 更新记录

- 2026-12-29:初稿(基线 `1336e4f..177d9f2`;4 路并行子代理深审 + 12 条编号发现全部亲自交叉核实属实;Must 1 + Should 5 + Nice 6;汇总约 -5 行 / -0 deps;本轮新增覆盖:Phase-27 阅读偏好与字体切换全链路、Q-226 卡片统一、Phase-28 只读查看器全量 64 文件、update 直连+代理回退与启动播报、Q-223 并行隔离、Q-224 拆分等价性、39 号 20 条闭环复核、typeset/query/scene/media 补漏)。
