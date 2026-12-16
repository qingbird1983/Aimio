# 16-全仓健康审计（ponytail-audit，2026-12-16，Phase-7 收尾后）

- 状态：定稿
- 日期：2026-12-16
- 关联：[research/15 上一轮审计](15-ponytail-audit-2026-12-16.md) · [research/13](13-ponytail-audit-2026-12-15.md) · 看板 backlog（发现清单供建 Q 行认领）
- 方法：按 `ponytail-audit` 技能执行的一次性只读审查；**不改任何代码**。范围：当前 `main`（db78678，Phase-7 宫格缩略图收尾）全仓；
  首要任务是**验证 1556061「resolve all 20 findings from repo audit 15」的落地质量**（逐项读 diff + 读修复后源码），
  其次深审 Phase-7 新代码（`gallery/thumb/{mod,scale,state,render}.rs`、`transition.rs`、`snapshot.rs`）、
  补查 15 号 Not checked 区（lexer/math/mermaid 内部、svg css/marker/gradient、html/build）与网络链路残留。
- 证据：`cargo test --workspace --locked` 全量约 470+ 测试——首跑 `--test layout` 间歇失败 1 个 target（见发现 15），
  单独三连跑 37/37×3 与二次全量均通过；`cargo fmt --check`、`clippy --workspace --all-targets -D warnings`、
  `scripts/check-size`、`scripts/check-secrets` 全部通过（本机 Git Bash 可用，15 号未能跑的门禁本轮补齐）。
  未发真实网络请求；未做实机 UI 验收。

What this repo does（本仓做什么）: Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读器，Rust 编写，跑在 CPU 渲染的
immediate-mode `cpui` 之上。打开 Markdown 文件，提供源码/分栏/预览三布局与自研渲染管线（高亮/TeX/Mermaid/SVG/GIF/
HTML 子集/表格），逐段调用免费网页源或 OpenAI 兼容模型翻译，按文档+引擎 scope 存 SHA-256 块级缓存，可导出 `.zh.md`。
**本轮假设负载**（同 15 号）：单人单进程（命名互斥单实例）、个人库几百~几千个 `.md`、文档 ≤100k 字符、
1-8 个翻译 worker 线程、本地文件 + 用户配置的 HTTP 端点；宫格视图浏览含远程图片的文档库是 Phase-7 的常规用法。

## 上轮 20 项修复验证结论

**19/20 项修复真实落地且质量良好**（逐项核 diff 与修复后源码，测试同步到位）：任务勾选（min-marker +
`units_ready` 双闸）、快捷键录制（`to_text` + 按生效键位判冲突）、对话框结果根层每帧收割、滑杆防抖（300/350ms）、
HTML 实体解码 char-boundary + 深度上限、SSE 多级字节上限 + `[DONE]`/`finish_reason` 强制校验、SSRF 逐跳复检
（`validate_public_url`）+ prune 只删 10 分钟以上残片、代理 fail-closed 兜底、翻译 scope 变更取消批次
（`EngineFingerprint` + rx 丢弃阻断 in-flight）、移动文档同步 `image_base`（含缓存迁移）、Save As 覆盖守卫、
共享 `is_markdown`/`markdown_stem`、下载 `.part` + 强制摘要 + 版本精确匹配、上轮 Lean 项（`session_generation`、
`AIMIO_DBG_JUMP`、死分支）已删净。**唯一未彻底修复项：发现 16（layout.rs 时序 flake）**——已改成 deadline 轮询，
但本轮全量并行首跑仍失败 1 次（发现 15 保留）。上轮发现 18 后半（Save As 旧路径译文缓存成孤儿）未处理，可接受
（缓存按路径哈希定位，不再被读，仅磁盘残留）。

## Must fix

**1. 缩略图远程图片会话没有任何释放路径，内存单调增长**（`crates/aimio-app/src/gallery/thumb/state.rs:48`、`crates/aimio-app/src/preview/md_image/remote.rs:27-53`）
- **What:** `ThumbStore.remote: RemoteImages` 的 `entries: HashMap<String, Entry>` 无容量上限，`Ready` 持解码后 RGBA 位图。
- **Problem:** 正文侧靠切文档时 `clear()` 释放；Phase-7 复制进 ThumbStore 的这份实例全仓 grep 无任何 clear/淘汰调用——
  浏览 200 张含远程图的卡片（磁盘缓存命中即显示），每图 1000×1000 约 4MB 解码位图只进不出，直到重启。docs 的 LRU-256
  只管解析结果，与 remote.entries 完全脱钩。
- **Fix:** 给 `RemoteImages` 加字节预算（同本地图缓存 64MB 双封顶写法）；最低成本是 `ThumbStore::load` 的 LRU 驱逐
  发生时顺带 `self.remote.clear()`（缩略图重取走磁盘缓存，零网络成本）。
- **If skipped:** 常规使用下内存确定增长，长时间浏览后换页变慢直至 OOM；与 13·22 号修复目标直接矛盾。

**2. 转场接棒规格在真实鼠标操作下常态丢失，方向/锚点播错**（`crates/aimio-app/src/gallery/transition.rs:179`、`:278-283`）
- **What:** poll 在帧首 `take()` 导航意图，转场 running/armed 时走 `Some(_) => {}` 静默丢弃；`start()` 接棒读 intent。
- **Problem:** cpui 的 `pressed()` 是 held 语义（已核源码 widget.rs:189）：释放帧 `clicked=true` 而 `pressed=false`。
  于是按住期间每帧「poll 吃掉 → 渲染期 press 设回」，释放帧 poll 吃掉后无人设回 → 接棒读到 `None`，回退旧规格。
  注释声称的时序只在 down+up 同帧（程序化点击）成立。转场播放中点击面包屑返回：以 **Enter 方向**播放 Exit 转场、
  锚点指向已消失的卡——13·27 号修过的现象复发。现有测试手动注入 intent 直调 `start`，绕过了 poll，掩盖此问题。
- **Fix:** poll 不丢弃——running/armed 存在时把 intent 移入专用 `pending_handoff` 槽位，`start()` 优先消费；
  并补一条走真实 poll 路径的接棒测试。
- **If skipped:** 导航本身正确，但转场视觉错乱在真实鼠标操作下常态复现。

**3. 「导出到…」可选中当前文档本身，静默覆盖原文且不留脏标记**（`crates/aimio-app/src/translate/translate_export.rs:104-118`、`crates/aimio-app/src/shell/prompts.rs:178-182`）
- **What:** `export_now` 直接 `write_document(target)`；对话框结果直通落地，无「target == document_path」防护
  （默认 `.zh.md` 路径的覆盖确认管不到用户改名的路径）。
- **Problem:** 导出对话框里把文件名改成当前文档 `doc.md` 并确认 → 原文被译文整体覆盖；`editor`/`saved_text` 均不变，
  关窗走「不脏直接放行」，无任何提示。违反「导出只产出派生文件」红线的意图，覆盖不可恢复。
- **Fix:** `export_now` 开头一行拒绝：`if Some(&target) == self.document_path.as_ref()` 则提示并返回。
- **If skipped:** 手滑改名的用户丢失原文，且事后无痕迹可查。

## Should fix

**4. mermaid 长无断点标签折行是 O(n²) 文本测量，单帧假死数十秒**（`crates/aimio-app/src/preview/mermaid/layout.rs:148-165`）
- **What:** 折行溢出处理里，内层 `while` 每切掉一个字符就 `system.measure` 重新测量整个剩余尾巴。
- **Problem:** `flowchart TD` + 64KB 无空格标签（`MAX_MERMAID_BYTES` 允许，标签长度本身无上限）→ 首次布局
  （缓存 miss，键含宽度）单帧内做 ~4×10⁹ 字节量级的 shaping，UI 假死几十秒；窗口改宽缓存失效再来一次。
- **Fix:** 内层 while 用已算好的 per-char 宽度累减，只在每行定稿时 measure 一次；补长无断点标签测试。
- **If skipped:** 畸形/自动生成文档打开即卡死，且随窗口缩放反复。

**5. 含公式的长段落每帧 O(n²) 扫描，无段落级缓存**（`crates/aimio-app/src/preview/math/inline_source.rs:231-246`）
- **What:** `source_chars` 对每个显示字符在原始切片做 `raw[cursor..].find(ch)` 线性前扫；调用链在 `render_paragraph`
  每帧执行，tokens+layout 全量重算无缓存。
- **Problem:** 单个近 100k 字符且含一个 `$…$` 的段落（无空行即整段走此路径）每帧约 0.5-1 秒的扫描量，滚动/悬停全卡。
- **Fix:** 按（块会话键, node.range）缓存结果（同 `HtmlCache` 模式）；短期可给段落长度设上限（>20k 回退纯文本渲染）。
- **If skipped:** 畸形长段落使编辑器不可用；常规段落无感。

**6. worker panic 造成按序提交永久缺口，整批已成功译文被丢弃**（`crates/aimio-app/src/translate/translate_run.rs:116-148`、`:289`）
- **What:** worker 循环无 `catch_unwind`；`OrderedCommitter` 按序号前缀解锁，收尾 `finish_translation` 清空 `commit_queue`。
- **Problem:** 某 worker 在 `provider.translate` 内 panic → 该序号的 `UnitDone` 永不发出 → 后续所有已成功译文滞留
  slots 不写缓存，批次结束被整体丢弃，进度虚低。低概率高代价（项目对 markdown-rs panic 尚有 catch_unwind 先例）。
- **Fix:** worker 用 `catch_unwind` 包住 provider 调用，panic 转 `Err(ProviderError::Http("worker panicked"))` 照常上报。
- **If skipped:** 一次第三方 panic 静默报废整批并发翻译结果。

**7. 面包屑每帧 2+N 次 `canonicalize` 系统调用**（`crates/aimio-app/src/shell/title_bar.rs:345` → `workspace/document_trail.rs:14-16` → `workspace/mod.rs:266-274`）
- **What:** 文档视图每帧渲染顶栏都走 `document_trail`：文档 canonicalize 一次，`workspace_root_for` 内部再
  canonicalize 文档一次 + 每个 workspace root 各一次。
- **Problem:** 60fps 下每秒 120+60N 次 `canonicalize`；文档/工作区在网络盘或休眠外接盘上时单次可达数十 ms，
  UI 周期性冻结；本地盘也白烧每帧几十 µs。
- **Fix:** `document_trail` 结果按 `(document_path, workspaces)` 缓存；或 `workspace_root_for` 改纯字符串前缀匹配。
- **If skipped:** 网络盘用户打开文档即卡；其余场景持续空耗。

**8. 缩略图首屏裁剪对「单块无上限」失守：大代码块/大表格全量声明**（`crates/aimio-app/src/gallery/thumb/render.rs:40`、`preview/code.rs:283-296`、`preview/table.rs:398`）
- **What:** 缩略渲染 `if y >= limit && !first { break }`——首块无条件渲染且无高度预算；代码块行数不受 limit 控制；
  表格虚拟化依赖 viewport 而缩略的 `TableSession` 恒为 None。
- **Problem:** 目录里几份「开头是 64KiB 代码块」的文档（日志导出/SQL dump）→ 每张可见卡每帧声明 ~1600 行文本节点，
  一屏 20 卡即数万节点/帧，悬停滚动明显掉帧；>120 行表格同理全量布局。
- **Fix:** render.rs 加块内预算（对 Code/Table/Html 传行数上限如 40 行截断），或给缩略 TableSession 设虚拟 viewport。
- **If skipped:** 特定内容形态让宫格逐帧卡顿，与卡片数量无关、难以定位。

**9. 行内 HTML 每帧全量重解析，绕过现成的 HtmlCache**（`crates/aimio-app/src/preview/html/mod.rs:370-371`、`preview/md_inline.rs:252`）
- **What:** 块级 HTML 走 `HtmlCache`（1556061 新增），行内 `NodeKind::Html` 的 `inline_runs` 直接 `blocks_of` 每帧重 parse。
- **Problem:** GitHub 风格 README 的 `X<sub>1</sub>`、`<kbd>Ctrl</kbd>`、行内徽章图——每片段每帧完整重解析，
  数百个行内片段即每帧数百次 parse。
- **Fix:** 把 `code.session.html` 缓存传入 `render_children_runs` 路径，`inline_runs` 查缓存后遍历 pieces。
- **If skipped:** 大 README 帧率下降，纯浪费。

**10. SSRF 校验链带 `cfg!(test)` 放行后门，拒绝路径零测试**（`crates/aimio-update/src/remote_image.rs:244-246`）
- **What:** 测试编译时 `validate_public_url` 直接 `Ok(())`；现有 mock 服务器测试（含重定向测试）根本不经过校验逻辑。
- **Problem:** `validate_public_url("http://127.0.0.1/x")` 必须拒绝、重定向跳内网必须拒绝——这两条核心行为没有任何
  测试；将来重构破坏校验（如误删逐跳复检）不会有测试失败。
- **Fix:** `request_image` 加校验函数参数（生产传真、测试传放行），校验本身用真实 URL 字符串写断言测试。
- **If skipped:** 上轮刚修好的 SSRF 防护对回归零防线。

**11. 本地图片缓存按声明位置分槽，转场捕获/列数变化时全量重解码**（`crates/aimio-app/src/preview/md_image/mod.rs:263,271`、`gallery/snapshot.rs:67`）
- **What:** `ui.local_mut("aimio-md-image-cache")` 的 id 含 parent 路径，每卡独立槽；转场离屏捕获用全新 Context
  （locals 空），窗口拖过列数断点槽位 (row,col) 全部重排。
- **Problem:** 每次转场捕获每张含图卡两帧 × 每 pass 全量磁盘读+解码；列数变化同帧全量重解码。转场本已几十 ms，
  叠加后首帧尖刺成倍放大——与「消除转场开销」的 2c933db 目标相悖。
- **Fix:** 缓存键改内容键 `("aimio-md-image-cache", base, url)`（去 `clear_for` 换按键失效），或缩略把 ImageCache
  挂进 ThumbStore 随 docs LRU 走。
- **If skipped:** 转场与窗口调整间歇性帧尖刺。

**12. 手动代理地址的 host 段不做字符校验，非法地址被判「有效」后全断网**（`crates/aimio-config/src/proxy.rs:84-112`、`aimio-app/src/settings/settings_proxy.rs:247-250`）
- **What:** `valid_host_port` 只查非空与端口数字；UI 实时校验显示绿字「有效」。
- **Problem:** 输入 `http://a\b` → 校验通过、保存 → `ureq::Proxy::new` 失败 → 兜底 `127.0.0.1:1` →
  翻译/更新/图片全部失败，界面无「地址非法」指示。上轮「不静默直连」达成，「非法可诊断」没达成。
- **Fix:** host 字符集白名单 `[A-Za-z0-9.\-\[\]:]`，或校验终值改用 `ureq::Proxy::new` 结果。
- **If skipped:** 配置笔误表现为全断网，用户难定位。

**13. 远程图片下载线程无并发上限**（`crates/aimio-app/src/preview/md_image/remote.rs:88-99`）
- **What:** 一屏滚过 100 张未缓存远程图 → 瞬间 spawn 100 个下载线程（各 20s 全局超时），不可取消。
- **Problem:** 瞬时压满代理并发、易触发远端限流；切文档后线程继续跑到超时。会话内 Failed 不重试，需重开文档。
- **Fix:** `RemoteImages` 加 in-flight 计数（上限如 4），超限进 pending 队列待下次触发。
- **If skipped:** 图片密集文档下载抖动、失败率升高。

**14. 每帧每卡 `stat` 文件 + 转场快照同步全量收集/克隆**（`crates/aimio-app/src/gallery/thumb/state.rs:114-116`、`gallery/data.rs:61-76`、`gallery/snapshot.rs:80`）
- **What:** `ThumbStore::load` 每帧对每张可见卡 `fs::metadata`（20 卡 60fps ≈ 1200 stat/s）；转场捕获同步收集
  全部卡的 `collect_folder_docs`（递归 walk ≤512 文件×32 目录），且 `SnapshotState` 每 pass 整份克隆。
- **Problem:** 持续内核调用开销；千项目录首次转场捕获在帧首承担全量 walk + 数 MB 克隆——而视口外卡片根本不渲染。
- **Fix:** mtime 校验节流到每秒一次（同 `CARD_REFRESH_SECS` 口径）；快照只克隆首屏行；folder_docs 由后台重建线程
  回填（`walk_folder_docs` 的结果目前被丢弃）。
- **If skipped:** 大目录转场帧尖刺；全场景持续 stat 空耗。

**15. layout.rs 转场位图断言仍依赖真实时间，全量并行仍偶发失败**（`crates/aimio-app/tests/layout.rs:1409-1421`）
- **What:** `release_at` 后紧接两帧抓像素断言 `diff < 800`；动画起始取 `Instant::now()`。1556061 已把等待类循环改成
  deadline 轮询并加 `TRANSITION_LOCK` 串行，方向正确。
- **Problem:** 本轮全量并行首跑 `--test layout` 仍失败 1 个 target（三连跑与二次全量均过）；CI 极慢时两帧间隔
  >40ms 会让动画 progress 明显推进，diff 超阈。另 `click_at((310., 81.))` 等硬编码坐标在布局改动时会**确定性**失败。
- **Fix:** Harness 注入虚拟时钟或放宽该断言阈值；坐标断言改为按元素查找。
- **If skipped:** 门禁偶发红，掩盖真实回归。

**16. highlight lexer 的单行 O(n²) 残留路径**（`crates/aimio-app/src/preview/highlight/lexer/markdown.rs:222-335`、`strings.rs:69-79`）
- **What:** `angle`/`link` 每个 `<`/`[` 做一次全行收尾扫描；模板串试扫每个 `${` 无闭合时全行重扫；
  `emphasis_dead` 是单槽负缓存，交替 `(mark,len)` 失败互相驱逐。
- **Problem:** ```` ```markdown ```` 内一行塞满 `<`/`[`/`${`（受 `MAX_LINE_CHARS=10_000` 闸）→ ~10⁸ 次字符比较，
  release 单帧 50-200ms；现有 pathological 测试只覆盖单一 `(mark,len)`。
- **Fix:** `emphasis_dead` 改 4 槽小数组；扫不到收尾时记行级负缓存；补交替驱逐用例。
- **If skipped:** 编辑特定行时一次性帧尖峰，非累积。

## Nice to have

**17. SVG/mermaid 资源上限补漏（三处）**（`md_image/svg/parse.rs:227-238`、`md_image/svg/css.rs:134-146`、`mermaid/parse/class.rs:145-153`）
- **What:** polyline 的点数预算检查在 `parse_numbers` 全量分配**之后**（path 分支是做对了的范本）；`<style>` 规则
  匹配 O(元素×规则) 无索引无上限；classDiagram 单类成员数无上限（`MAX_NODES` 只数类）。
- **Problem:** 4MB SVG 单 polyline ~200 万数字先分配 16MB 再被拒；数万规则 × 5000 元素秒级卡顿；64KB 成员列表
  产出 3 万 Text 绘制项。
- **Fix:** polyline 分支 collect 前比对剩余预算；CSS 按 tag 分桶或规则数上限（如 500）；每类成员上限（如 200）。
- **If skipped:** 恶意 SVG/图的一次性卡顿与内存放大，有源体积上限兜底。

**18. SSE 协议错误消息携带未截断的原始 data 行**（`crates/aimio-translate/src/openai.rs:409`）
- **What:** 非法 JSON 的 `data:` 行原文拼进错误串（2MB 行限内合法通过），`provider_error` 不截断。
- **Problem:** 异常端点/中间人可让错误串进 `failures` 列表、顶栏文案与 tooltip，内存与渲染抖动。
- **Fix:** `data` 参与拼接前截断（`chars().take(200)` 加省略号）。
- **If skipped:** 错误路径资源放大；非崩溃级。

**19. 文件系统两处小刺**（`aimio-config/src/paths.rs:57-63`、`aimio-app/src/files/file_ops.rs:120-129`）
- **What:** 启动清扫只扫配置根一层，够不到 `cache/translation/` 等子目录的 `.aimio-tmp` 崩溃残留；重命名文档恒
  `format!("{name}.{ext}")`，输入完整名得 `notes.md.md`。
- **Problem:** 写缓存途中崩溃的残片永久累积（仅整洁）；重命名手输全名产生意外文件名（无数据损失）。
- **Fix:** 清扫对 `cache_dir` 补扫一层（仍只启动跑一次）；已以 `.{ext}` 结尾（大小写不敏感）时不再追加。
- **If skipped:** 残留累积与命名怪异，量级低。

**20. Lean：跨 crate 重复实现与人肉同步**（`aimio-translate/src/lib.rs:64-76` ≡ `aimio-update/src/proxy.rs:71-83`；`openai.rs:289-306` ≡ `free/mod.rs:71-88`；`translate/provider.rs:8` ≡ `update/download.rs:21-37`；`rebuild.rs:125-142` ≡ `gallery/data.rs:100-125`；另 `gallery/thumb/state.rs:49` lightbox 死字段、`workspace/outline.rs:168-180` 每帧 clone 标题串、`workspace/sidebar.rs:44-57` 注释「随 M3 接入」实际未接）
- **What:** `apply_proxy`、`read_json_limited`、`CancelToken`、`walk_folder_docs/collect_folder_docs` 各有逐字相同的
  两份实现（本轮两处 apply_proxy 恰好同步改了，仍是人肉同步）；`remove_workspace` 不清理该工作区译文缓存
  （对照 `perform_delete` 有 `drop_cache_files`）。
- **Problem:** 改一处漏一面的风险已经发生过的结构；后台版 walk 结果目前被丢弃。
- **Fix:** E2/E3 同 crate 直接合并；E1/E4 下沉到共同依赖；`walk_folder_docs` 结果回填或删除；移除工作区时按
  `markdown_targets(root)` 删缓存。
- **If skipped:** 双实现漂移。

## 低危备忘（不计入编号，记录在案）

DNS rebinding TOCTOU（校验与连接两次解析，`remote_image.rs:242-272`）；`is_public_ip` 未拦 192.0.0.0/24、
198.18.0.0/15、NAT64/6to4/Teredo 等保留段；下载文件名可含 tag 注入路径段（供应链前提，`download.rs:62-69` 一行
可防）；microsoft 批量按 escape 前长度分批（escape 膨胀可整批 400）；缩略 64KiB 截断可把 fence/frontmatter 切半
（视觉级有界）；`github::http_agent` 未设 `http_status_as_error(false)` 使 403/5xx 专门文案成死分支；
`node_has_image` 以 `dark=false` 查缓存造成同片段双条目；mermaid/math 缓存每帧 `String` 键构造与 `format!` aria
label 整段拷贝。

## 验证过没有问题的方面（摘要）

- **原子写纪律**：原文/配置/译文缓存/更新目录全部走 `write_atomic`（唯一临时名 + fsync + rename + 失败清理），有
  8 线程并发压力测试；坏配置保护（`.json.bad` + 本会话禁写）防默认配置盖 API key。
- **原文边界**：除 `save`/`save_as` 外无写原文路径（异常路径见发现 3）；翻译只写缓存；勾选框只改内存。
- **并发与线程模型**：全仓无 tokio；后台全为 `std::thread` + mpsc + waker + 每帧 `try_recv`；cancel/切文档/scope
  切换三条路径的 in-flight 结果均被「rx 丢弃 + send 失败忽略」阻断；`OrderedCommitter` 前缀解锁有测试；
  translate/probe/gallery 通道断源自愈均有测试。
- **缩略图架构**：Rc<RefCell> 借用链全链路无 already-borrowed panic 面（帧内同步声明期 + 离屏在帧首 poll）；
  docs 缓存键 `(path, mtime)` 正确（AST 与样式无关）；LRU-256 有界（最坏 ~50MB 常态 <10MB）；still 模式三层
  交互隔离；转场收尾/armed_identity 抗多 pass；边界（空目录/area<8px/半字符 salvage）有处理有测试。
- **解析器防护框架**：字节上限（16KB/64KB/4MB）先行、深度上限（100/64/16）双路径检查、迭代式图 DFS、失败整体
  回退；TeX/Mermaid/SVG/HTML 的 panic 面与缓存键完备性逐项核对通过（本轮残留仅测量复杂度与上限后置，见 4/16/17）。
- **网络协议**：TLS 走 ureq 默认校验；API key 只进请求头且错误路径不含；超时矩阵（三层）无裸连接；免费源 markup
  保护齐全（含引用链接，1556061 补）；更新链路摘要校验/取消清理完备。
- **翻译缓存正确性**：content_key 归一化 + SHA-256；scope 化 + fallback 只读回退；prune keep 集合正确。

Verdict: 仓库整体健康度良好——上轮 20 项中 19 项修复真实落地（质量高、测试同步），门禁全绿（fmt/clippy/
size/secrets 本轮补齐），架构红线（分层/异步/原文边界/原子写）经四路深审未发现违反。新发现集中在 Phase-7
缩略图新代码（内存无界、转场接棒状态机）与文本测量 O(n²) 热路径：先修 1-3（内存无界、转场接棒、原文覆盖），
随后 4-6（假死/丢批），再收 7-14 的每帧热路径簇。

Lean: -~100 行, -0 依赖可能。(合并 apply_proxy/read_json_limited/CancelToken/walk_folder_docs 双实现、
lightbox 死字段、aria label 预生成、outline 借用渲染。)

Not checked: `crates/aimio-app/examples/*`（motion_lab 等）逐行、`preview/highlight/lexer` 语言定义数据表、
`math/tex` 各命令渲染细节、`mermaid/sequence.rs` 逐行、`.ftl` 文案内容、docs 正文、cpui 上游源码
（仅核了 pressed/local_mut 语义等关键点）；未发真实网络请求、未做 OS 文件对话框与安装器交互、未做实机 UI 验收。

## 更新记录

- 2026-12-16：初稿（四路并行深审 + 逐条实证；发现清单供建 Q 行认领）。
