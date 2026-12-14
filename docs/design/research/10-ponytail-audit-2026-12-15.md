# 10-全仓健康审计（ponytail-audit，2026-12-15）

- 状态：定稿
- 日期：2026-12-15
- 关联：[research/08 上一轮审计](08-ponytail-audit-2026-12-14.md) · [standards/07 测试](../standards/07-testing.md) · 看板 backlog（发现清单供建 Q 行认领）
- 方法：按 `ponytail-audit` 技能执行的一次性只读审查；**不改任何代码**。上轮审计 08 的修复批次
  Q-090~Q-097、Q-099 已全部实机验收；本轮回答：**上轮修复之后（Q-100 重构、Q-101~Q-108 精修、
  Q-064 代理接线共约 +3000 行）与上轮未读的展示层里，还有哪些必须修、值得修、可精简的地方**。

## 方法与来源

- **通读**（分三片逐文件，非抽样）：
  - `aimio-md` 全部 + `aimio-translate` 全部（15 个 src + 2 个测试文件）；
    关键行为另在仓库外建临时探针工程实测（已删除，如 fallback 命中 + prune 组合、脚注单元切分）。
  - `aimio-config` / `aimio-update` / `aimio-i18n` / `xtask` / 入口薄壳与构建资源全部；
    i18n 407 个 key 逐个全仓 grep 消费者。
  - `aimio-app`：状态与数据流（app/boot/workspace）、文件读写（save/file_ops/export）、
    翻译接线（translate/*）、editor、gallery 数据与转场、shell、settings 后台链、preview 窗口化、
    `tests/layout.rs` 全部 1231 行；纯绘制/样式文件扫描过（无状态、无 IO），未逐行精读（见「未检查范围」）。
- **验证**：`cargo test --workspace --locked` 273 例全绿；`cargo fmt --check` 通过；
  `cargo clippy --workspace` 无告警；`check-size` / `check-secrets` 通过（briefs 超上限与 tmp/
  文件数两项既有提醒，CONTEXT 已登记）。本轮未发真实网络请求。
- **复核**：Must fix 级发现全部由主审逐条回读源码核实（含 `poll_*` 系列自愈分支的横向对照）。
- **假设负载**：与 08 相同——单用户 Windows 桌面；个人文档库几百~几千篇 `.md`；单篇最多约十万字；
  翻译 1~8 路并发；默认一个进程（Q-097 命名互斥已落地）；无服务器、无多用户。

## 系统概览

打开 UTF-8 Markdown → 后台线程解析（panic 兜底，单在途 + pending 补跑）→ 编辑 / 预览 / 保存
（唯一写原文路径，`write_atomic` 原子写）→ 翻译（块切分 + SHA-256 内容键 + 作用域缓存 + 免费源 /
OpenAI 兼容接口 + 并发按块序回填，2s 节流落盘）→ 导出 `.zh.md`。配置与译文缓存在 `%APPDATA%\Aimio-MD`，
全部原子写；单实例命名互斥（Q-097）；代理自动检测（系统/环境/本地端口三级）与手动代理已接入
翻译/模型/目录请求（Q-064，`effective_proxy`）。

## 发现（编号连续，供建 Q 行认领）

### Must fix

**1. 选区翻译结果跨文档落地，静默污染新文档正文**（`crates/aimio-app/src/workspace/document.rs:114`、`crates/aimio-app/src/editor/editor_commands.rs:143-171`）
- **是什么**：`switch_to` / `clear_document` 清了 `translate_rx`，但没清 `selection_rx`
  （全仓 grep 确认无第二处清理）。
- **问题**：文档 A 选中长文「翻译选区」（网络请求可达数十秒）→ 期间切到文档 B → 结果返回后
  `poll_selection` 按 A 的选区尾偏移把译文插进 B 的编辑器；偏移大概率落在字符边界上，译文插进
  B 正文中间，保存后原文被篡改且无任何提示。
- **修法**：`switch_to` 与 `clear_document` 各加一行 `self.selection_rx = None;`（与
  `translate_rx` 同款）；顺手给事件带上代次校验（见发现 20）。
- **不修**：「保存写回原文」路径上的静默数据污染。

**2. 配置 version 字段类型写坏时按 v1 静默迁移并立即覆盖，丢全部服务商与 API key**（`crates/aimio-config/src/lib.rs:477-500`）
- **是什么**：`load` 用 `value.get("version").and_then(as_u64).unwrap_or(1)` 兜底；注释意图是
  「缺 version 的老文件按 v1」，但实现把「version 存在但不是数字」也吞成 v1。
- **问题**：手改 `config.json` 把 `"version": 6` 写成 `"version": "6"`——JSON 合法、`as_u64`
  返回 None → 走 v1 迁移；`ConfigV1` 没有 `providers` / `proxy` / `updates` 字段，serde 忽略
  未知字段 → 迁移产物丢掉全部模型商实例、API key、代理与更新设置；随后 `load` 末尾立即 `save`
  覆盖原文件。`.json.bad` 备份只保护 load **失败**路径，这条路径 load「成功」，无任何备份，key 不可恢复。
- **修法**：显式区分：`version` 缺失 → 按 v1；存在但非数字/越界 → 返回 `ConfigError::Version`
  （走已有 .bad 备份路径）。补一条测试：`{"version":"6"}` 必须报错而非迁移。
- **不修**：用户手改配置写坏类型时静默丢全部服务商与 key。

**3. 查找匹配允许重叠命中，「全部替换」错乱改文**（`crates/aimio-app/src/editor/find_replace.rs:220-245`）
- **是什么**：`matches()` 逐 `char_indices` 扫描，命中后不跳过已命中末尾。
- **问题**：文档含 `aaaa`、查找 `aa` → 得 `[0..2, 1..3, 2..4]` 三个重叠命中，UI 显示 3/3；
  「全部替换」按命中列表逐个改，第二次起字节范围对不上已变更的内容，结果错乱（正确语义 `bb`，
  实际得 `b`）。所有编辑器的标准语义是非重叠匹配。
- **修法**：扫描命中后 `start = hit_end`（跳到命中末尾继续）；补一条重叠用例测试。
- **不修**：日常高频操作，触发案例平凡（中文叠词即可命中）。

**4. 重命名/移动当前文档后 `cache_file` 不跟走，译文缓存分裂并产生幻影文件**（`crates/aimio-app/src/files/file_ops.rs:231-282`、`crates/aimio-app/src/translate/translate_run.rs:313-328`）
- **是什么**：`rewrite_path_prefix` 更新了 document_path / workspaces / recent / expanded，
  唯独没更新 `cache_file`（赋值点仅 save.rs:100 与 document.rs:135/222）；且 rename 前不先
  flush 内存缓存。
- **问题**：打开 A 译若干段（2s 节流内未落盘）→ 重命名 A→B：磁盘 `hash(A).json` 被 rename 成
  `hash(B).json`，但 `cache_file` 仍指旧路径 → 下次兜底落盘在旧路径重写整份缓存 → 幻影复活
  （此后在旧路径新建同名文档会串来译文），而 `hash(B).json` 停在 rename 时刻 → 打开 B 丢译文。
- **修法**：`rewrite_path_prefix` 里同步映射 `cache_file`；`commit_rename` / `commit_move`
  先 `save_cache()` 再 `migrate_caches`。
- **不修**：按路径哈希隔离的缓存设计假设被打破，故障以「译文莫名消失/串文档」呈现。

**5. 翻译批次主控线程 panic 后 UI 永久卡在「翻译中」，停止按钮无效**（`crates/aimio-app/src/translate/translate_run.rs:160-171`）
- **是什么**：`poll_translation` 用 `while let Ok(event) = rx.try_recv()` 收割，没有
  Disconnected 分支。横向对照：`poll_parse`（translate/mod.rs:141）、`poll_scan`
  （sidebar.rs:90）、`poll_selection`（editor_commands.rs:150）都有自愈，唯独这里没有。
- **问题**：任一 worker 的 `provider.translate` panic → 主控线程随 join 传播 panic → `tx` drop
  → rx 只会返回 Disconnected，`Finished` 永不到达 → `running` 永真：编辑器只读、进度常驻；
  「停止」只置取消令牌、不发结束事件，同样无法解除，只能重启进程。
- **修法**：收割循环改 `match`，`Disconnected` 时直接调 `self.finish_translation(...)` 收尾
  （与另外三个收割器同款）。
- **不修**：低概率但无任何自救路径，用户只能重启。

### Should fix

**6. 本地代理端口探测把普通 HTTP 服务误判为代理**（`crates/aimio-update/src/proxy.rs:212-228`）
- **问题**：判定条件只有 `read >= 7 && buf.starts_with(b"HTTP/1.")`——任何对 `CONNECT` 回
  HTTP/1.x（含 400 Bad Request）的普通本地服务（dev server、路由器管理页、其他工具内嵌服务）
  撞上候选端口即被判为可用代理；检测结果被当作成功不触发连通复核，此后翻译/更新请求全部经它
  转发失败，界面还显示「已识别」。
- **修法**：解析状态码，只接受代理对 `CONNECT 0.0.0.0:0` 的典型响应（200/403/405/502），
  拒绝 400/501；或采信前对该地址跑一次 `test_proxy`。测试桩加「回 400 的普通服务器」负例。
- **不修**：开自动代理的用户碰上端口撞车时静默全线断网，且被误导排查方向。

**7. 缓存裁剪不保护「经 fallback 作用域命中」的在用条目**（`crates/aimio-translate/src/cache.rs:144-169`）
- **是什么**：`get` 会回退查 `fallback_scopes`，但 `prune` 的 keep 集合只映射**当前** scope
  （cache.rs:148）。cache.rs:13 注释承诺「当前文档正在用的键不受限」，此场景违背承诺。
- **问题**（探针实证）：旧版用户缓存 scope 是 `legacy/prompt-v1`，新版 scope 变为
  `provider/legacy/prompt-v1` 且 fallback 指旧 scope；打开大文档全部靠 fallback 命中（零新写入）
  → 保存/导出触发 `prune` → 在用的 fallback 条目 0 存活（写进主 scope 的对照键 5/5 存活）。
  升级用户每保存一次大文档就静默丢一批旧译文，反复重译费 token。
- **修法**：`prune` 对每个 keep key 同时保护当前 scope 与全部 fallback scope 变体；补
  「条目全在 fallback scope + prune」回归测试（现有 prune 测试只用同 scope，正是漏网原因）。
- **不修**：升级用户大文档缓存反复被裁，与注释承诺矛盾。

**8. 译文缓存加载失败被静默吞掉，随后保存覆盖原文件**（`crates/aimio-translate/src/view.rs:266-279`）
- **是什么**：`load_cache` 用 `if let Ok(...)` 依次试新/旧位置，都失败时返回空缓存，错误无通道
  传出；对照 catalog.rs:226-237 同样吞错但**不回写**，这条会回写。
- **问题**：缓存 JSON 损坏（写一半崩溃的残file、同步工具截断）→ 用户无感知回到「全未翻译」，
  下次保存把损坏文件覆盖，永远不可诊断；远期 FORMAT_VERSION 升级后旧应用会把 v2 缓存静默覆盖成 v1。
- **修法**：`load_cache` 把错误传给调用方并进现有 `self.message` 提示；版本不符时不覆盖原文件。
- **不修**：缓存损坏不可诊断，跨版本升级静默降级。

**9. 免费源「字符」与「字节」两层长度限制互相矛盾，中文长段被句中硬切**（`crates/aimio-translate/src/free/markup.rs:11`、`crates/aimio-translate/src/free/google.rs:12`）
- **是什么**：`markup` 按 1800 **字符**预切；Google 源再按 1600 **字节**切，找不到空白处在
  字节边界硬切；Microsoft 源全程字符口径——同一规则两处口径不一致。
- **问题**：600 汉字的段落（≈1800 字节，未到字符上限，预切不触发）→ Google 源拦腰切成两半
  独立送词典接口再拼接，切点既在字中间也在句中，拼接处语义断裂。约 533 个汉字即触发，
  是免费源的正常输入而非边缘。
- **修法**：最小修 = `split_long` 改按字节计或把上限降到 ~500 字符；更彻底 = Google 删掉私有
  切分、复用 `split_long` 的标点切分（两份近似实现合一）。
- **不修**：中文长段持续产出劣质拼接译文，用户感知为「Google 源翻得差」，难定位。

**10. SSE 错误事件与 4xx/5xx 响应体被丢弃，真实故障报成「协议错误」**（`crates/aimio-translate/src/openai.rs:291-306`、`openai.rs:236-241`）
- **问题**：DeepSeek 及多数兼容网关在流中途鉴权失败/余额不足时发
  `data: {"error":{"message":"..."}}`（无 `choices`）→ 用户看到「响应格式不符合协议:
  missing field `choices`」而非「余额不足」；402 被拒时响应体里的具体原因也被丢弃。
  诊断信息在两条路径上都丢了。
- **修法**：`StreamChunk` 加可选 `error` 字段，优先提取 `error.message` 生成带原因的错误；
  `StatusCode` 分支读一次 body 拼 `error.message`。补 `{"error":...}` 事件测试（现有 SSE
  测试唯独没覆盖这条真实高发路径）。
- **不修**：真实服务故障只能拿到误导性的「协议错误」，报 issue 缺关键信息。

**11. 高风险链路测试缺口**（`crates/aimio-app/tests/layout.rs` 对照）
- **是什么**：布局测试 30 条覆盖宫格几何/转场/翻译闭环/菜单对话框，但没有一条触及：
  保存写回内容正确性、未保存三选的保存/不保存分支、切文档后旧翻译/选区事件失效（发现 1/5
  正是这片空白）、rename/move 当前文档的派生状态（发现 4）、`save_cache` 节流与兜底路径联动。
- **修法**：a) harness 测试「编辑→保存→重开→内容一致」与三选分支；b) 纯函数测试：给
  `poll_translation`/`poll_selection` 喂 Disconnected/旧代次事件断言收尾与丢弃；
  c) translate 侧补发现 7/8/10 各一条回归。
- **不修**：上述数据完整性修复全靠人工回归，无门禁。

**12. i18n 文案表 28% 是死文案，且与在用实现平行**（`crates/aimio-i18n/src/lib.rs:33-481`）
- **是什么**：407 个 key 全仓逐个 grep，115 个零消费（已排除 glob 导入可能）。
  其中 24 个属 M6 更新通道预留（已登记，保留）；其余 91 个无登记：
  `ProviderDeepSeek` 等 4 个与 `preset_name()` 硬编码构成同一文案两处实现（活的实现绕开了
  i18n）；语言/主题下拉有硬编码平行情；快捷键编辑交互 8 个 key 暗示「文案先行、功能未接」。
- **修法**：分三批：删与 `preset_name`/硬编码重复的 key 并让活实现改走 i18n；文案先行 key
  登记 backlog 或随功能接线；更新通道 24 个保留。给宏加 CI 消费检查防再膨胀。
- **不修**：文案表只增不减，平行实现迟早改一处漏一处。

**13. 目录面板打开时每帧对每个有译文的标题重新 parse Markdown**（`crates/aimio-app/src/workspace/outline.rs:161-173`、`outline.rs:233-258`）
- **问题**：命中译文后每帧执行 `Document::parse` + O(n²) units 扫描；已译 500 个标题的文档
  开目录 → 每帧 500 次解析，滚译文中时明显变卡。
- **修法**：标题纯文本挂 App 平行数组，译文提交/切文档时失效重建。
- **不修**：「译文视图 + 目录打开」组合的中大规模文档持续掉帧。

**14. 面包屑按住返回时 `same_path` 双 canonicalize 风暴**（`crates/aimio-app/src/gallery/data.rs:230-247`、`crates/aimio-app/src/gallery/mod.rs:490`）
- **问题**：`subtree_for` 递归对每个条目做两次 `canonicalize`；按住面包屑返回键时每帧跑全树
  扫描，几千条目的大工作区周期性百毫秒级卡顿。几百文件的预期负载下可容忍，整盘误加时明显。
- **修法**：比较改 `workspace::plain` 去前缀 + Windows 大小写折叠的字符串比较，
  canonicalize 只留一次性缓存映射。
- **不修**：特定操作下的周期性卡顿。

**15. 代理手动地址输入每字符触发 fsync 落盘 + 引擎重建**（`crates/aimio-app/src/settings/settings_proxy.rs:279-283`、`crates/aimio-app/src/settings/config_store.rs:11-24`）
- **问题**：`text_input.changed()` → 每个字符一次原子写盘 + 一次 provider 重建；粘贴 30 字符
  = 30 次写盘。与 settings/mod.rs 头注「离散控件不需要防抖」口径不符——text_input 不是离散
  事件（侧栏拖宽都有 350ms 防抖）。
- **修法**：changed 只记时间戳，300ms 后落盘；红字校验提示保持实时（读即时值，无需写盘）。
- **不修**：SSD 上无感，属浪费与口径不一致。

### Nice to have

**16. 两处后台链小修**：探测线程 panic 时编辑对话框 busy 永挂（settings_probe.rs:190-196
的 Disconnected 分支补清 `settings_edit.busy`）；清缓存后 fallback 作用域丢失
（translate_export.rs:84-92 改走 `apply_cache_scope()`）。

**17. 死代码与未接线 API 收缩**：`aimio-md` 的 `node_at`/`block_at` 全仓无生产调用
（README 与 doctest 却在宣传，收缩为 `pub(crate)` 或接上）；`aimio-translate` 的
`prepare`/`Prepared`/`Segment` re-export 无外部使用者（改 `pub(crate)`）；`image_agent`
零消费者（已登记，M6 时连同 re-export 一起决去留）；`Math`/`InlineMath` 变体 gfm() 不产生，
加「预留」注释。

**18. 正确性小项合集**：`config_dir()` Windows 分支不过滤空 `APPDATA`（空值时配置落到当前
工作目录，与 XDG 分支不一致）；缓存路径键不做 Windows 大小写归一（同文档不同入口打开缓存分裂）；
recent 用精确字符串去重（大小写/斜杠差异产生重复条目）；`rail_opacity` 读盘不收敛（手改越界值
原样落盘滞留）；`fill()` 顺序替换可让实参注入后续占位符（当前调用面未暴露，埋雷）；下载
Content-Length 超限时静默降级为 `asset.size` 而非报错（进度失真，体积安全仍由 pump 兜住）。

**19. 性能小项合集**：状态栏开启时每帧全量字数统计（10 万字 ≈ 每帧 10 万次判断，可挂
apply_source 时更新）；`gallery_previews`/`folder_docs` 跨目录切换只增不回收（建议按当前目录
retain）；settings_provider 每帧 clone 全部 provider 配置；SSE 累积译文无总量上限（对照
catalog 的 8MB 限量读，同一仓库两种标准，超 1MB 报协议错误即可）。

**20. 维护小项合集**：`http_error` 同一 match 三处近似拷贝（free/mod.rs、openai.rs ×2，挪到
lib.rs 与 `apply_proxy` 作伴）；`root_label` 两处一模一样（gallery/mod.rs:463 与
sidebar_tree.rs:178，合一）；快捷键录制不查冲突（静默覆盖，录制完成时提示一句）；
`write_atomic` 崩溃残留 `*.aimio-tmp` 无清扫（初始化时清一次）；`poll_selection` 缺代次校验
（与发现 1 同修，事件带 generation）。

## 结论

底子健康：crate 分层、原子写（含保存原文红线达标）、后台线程纪律、取消语义、缓存作用域隔离、
门禁（test 273 / fmt / clippy / size / secrets）全绿。但本轮 5 条 Must 集中在两条主线上：
**后台异步结果落地校验**（发现 1/5——`poll_*` 五个收割器只有三个有完整自愈，同一规则五处实现
漂移）与**路径派生状态同步**（发现 2/4——写盘与迁移路径上的状态映射遗漏）；发现 3 则是查找
语义与编辑器惯例不符。三条都是「正常使用可触发、后果落在用户数据」的缺陷，建议成批修复并按
发现 11 补测试。另外再次强调（已登记 Q-098 顺延中）：`aimio-update` 的 RELEASES_API_URL
仍指向原项目仓库（github.rs:15），M6 接线时若忘改，会把用户的 Aimio-MD 静默替换成原版 Aimio
——应把「改 URL + fixture」列为接线任务的第一验收项。

- `Verdict:` 健康，但优先修 1~5（后台落地校验与路径状态映射成批补齐），随后 6~11。
- `Lean: -400 行以上, -0 依赖可能。`（i18n 死 key 约 350 行、未接线 API 与重复 helper 约 50 行；无多余依赖可删）

## 未检查范围

- `aimio-app` 纯绘制/样式层快速过、未逐行精读：gallery/card/*（folder/paper/thumb）、
  ui/components、ui/provider_logo、ui/provider_select、ui/tokens、preview/md_view 后半
  （render_block 各分支）、md_inline 后半、document_theme、body_width、
  settings_editor_advanced、settings_editor_models 后半、settings_provider 后半、examples/shot。
- `cpui` / `plinth` 外部 path 依赖不在本仓范围。
- 真实网络端到端（免费源 / LLM / GitHub Releases）未发请求；安装包与发布产物未验证；
  docs 正文与 roadmap 内容未审计（本轮范围为代码）。

## 更新记录

- 2026-12-15：初稿（基于当前 `main`；`cargo test --workspace --locked` 273 例全绿，
  fmt / clippy / check-size / check-secrets 通过）。
