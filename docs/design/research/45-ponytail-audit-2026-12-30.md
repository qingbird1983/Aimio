# 45-全仓健康审计(ponytail-audit,2026-12-30,Q-240~Q-245 之后)

- 状态:定稿
- 日期:2026-12-30
- 关联:[research 43 上一轮](43-ponytail-audit-2026-12-30.md) · [research 44 语法盘点](44-syntax-coverage-inventory.md) · [roadmap 看板](../roadmap/00-roadmap.md) · [standards/03 安全](../standards/03-security.md)
- 何时读:认领本报告发现的修复 Q 行时;下一轮全仓审计时(先核对本篇 Should/Nice 的收口状态);改动方言解析 / 翻译投影 / 选区复制 / 缩略管线 / CLI 输出前
- 方法:按 `ponytail-audit` 技能执行的只读全仓静态审查,**不改任何代码**。范围 = 全部 12 crate + xtask + bin + scripts + installer + CI(约 14.3 万行源码 / 94 个测试文件),重点看 Q-240~Q-245 新代码(方言解析、翻译投影、图片查看器/右键菜单、缩略图统一管线、分栏同步)。执行方式:5 路分区并行精读 + 主流程逐条追查(打开/保存/全选复制/翻译投影与导出/图片查看器与右键菜单/缩略管线/配置加载/单实例 IPC/更新下载);每条候选发现均经二遍独立取证(亲读代码行 + 全树 grep 调用方),疑点以临时探针测试实证(探针均已删除,仓库无残留)。
- 证据:本轮复跑全量 `cargo test --workspace --no-fail-fast` = **1467 passed / 0 failed / 1 ignored**(退出码 0,含 `dependency_guard` 与 `structure_guard`);fmt/clippy/check-size/check-secrets 沿用 2026-12-30 门禁记录(HEAD 仅文档提交,代码与 `c3ee50f` 同一状态)。临时探针实证并已撤销:长文档窗口化全选/滚动选区、`<br>`/callout 翻译投影、表格导出、免费源 markup 分段、方言转义/二次方耗时、长文件名原子写、根相对图片路径；两条候选被探针否定(单实例管道延迟写、junction 扫描)已列入负结论。

What this repo does(本仓做什么):单用户 Windows 桌面 Markdown 翻译阅读编辑器——打开外文 `.md`,逐段对照翻译(免费源 / OpenAI 兼容 LLM),译文不覆盖原文;CPU 渲染(cpui 0.4),无 Electron/WebView。**本轮假设负载**:单人单进程、几个~几十个工作区、每库几百~几千篇文档、文档可达 ~1MB、60fps 交互、翻译源网络秒级延迟。文档内容(含图片 URL)按「不可信输入」对待;本机文件系统与命名管道按「仅本机用户可达」对待。

## 上轮处置核实

43 号 44 条(3 Must / 17 Should / 24 Nice)已由 Q-239 全部收口(roadmap Q-239 行:2026-12-30 所有者验收通过);调研 44 的语法覆盖盘点已由 Q-240/Q-241 落地。本轮不重复收录旧发现。

## 发现(编号连续;Must 6 / Should 12 / Nice 2;另有已核实次级发现见附录)

### Must fix

**1. `write_escaped` 漏转义 `^`:字面 caret 文本经导入→保存变成上标并丢字符(Q-241 回归)**(`crates/aimio-markdown/src/document/inline.rs:419-436`)
- **What:** Q-241 把 `^x^` 变为上标定界符,但 `write_escaped` 的转义表加了 `~` 没加 `^`。
- **Problem:** 实证:`import("a\^b\^c")` 得纯文本 `a^b^c`,编辑后 `export_markdown` 输出 `a^b^c`(无转义),再次导入解析为 `abc` + 上标 `b`——两个 `^` 被吞、文本被误标上标;`~` 已正确转义为 `\~` 可往返。任何含字面 `^…^` 的正文(数学笔记、文本叙述)或转义输入都受影响。
- **Fix:** `write_escaped` 的 `escape` 匹配加 `'^'`;补字面 caret 导入→导出→再导入往返测试。
- **If we skip:** 编辑保存即静默改动原文文本并丢字符,属数据损坏级。

**2. `split_dialect` 对未配对定界符 O(n²):4KB 单行文本解析 5.4s,8KB 以上可卡死数分钟(Q-241 回归)**(`crates/aimio-markdown/src/parse/dialect.rs:57-109,113-160`)
- **What:** 每个未配对的 `Delim` 都 `find_dialect_close` 扫描其后全部 atom;而后续同标记候选的 content 必然含先前定界符字符,被 `dialect_pair_ok` 的 `!content.contains(marker)` 拒绝,因此除**第一个**同标记候选外永远不可能配对,但扫描不停止。
- **Problem:** 实证逐档耗时:单行 `"~ ".repeat(500)`(1KB)91ms、`1000`(2KB)710ms、`2000`(4KB)5.43s、`4000`(8KB)在测试窗口 39s 内未完成;更大输入(16KB 级)首次探针 >300s 未返回。文档内容不可信场景下,一份 8KB~64KB 的构造文本即可让解析/导入/缩略/CLI 长时间卡住(前台解锁编辑页、后台翻译解析都受害)。
- **Fix:** `find_dialect_close` 仍可找首个满足 `marker` 且非转义的候选,但一旦该候选配对失败立即返回 `None`(后续候选不可能通过);或预建 next-same-delim 数组做 O(1) 查找。补长行未配对定界符性能/结果测试。
- **If we skip:** 小体积畸形/含大量符号的 Markdown 可让应用长时间无响应。

**3. 预览/译文页窗口化排版下「全文全选」与选区复制/高亮只认当前已排块(Q-245 新功能与 Q-211 窗口化冲突)**(`crates/aimio-markdown/src/query/mod.rs:319-349,510-522`;`typeset/cache_window.rs:81-117,322-339`;调用 `crates/aimio-app/src/workspace/reading_base/overlay.rs:556,562`、`reading_base/context_menu.rs:125,268,394`)
- **What:** 阅读预览始终走 `layout_windowed_with_ui`(viewport 必为 `Some`),视口 ±800px 外的块被换成 `estimated=true`、`text` 为空的占位;`document_range_hit` 跳过占位只取首/末已排块,`selection_text`/`text_selection_rects` 也只读已排块的 `block.text`/`lines`。
- **Problem:** 实证(80 段文档、视口 0..700px):`estimated=36/80`;`document_range_hit` + `selection_text` 仅选中 2453 字节,缺末尾「段落 79」——长文档 Ctrl+A / 右键「全选」+复制静默只复制当前窗口一屏。另一实证:选中首段后滚到文档底部(2000..2700),块被 `reclaim_far_blocks` 回收为占位 → 同一选区 `selection_text` 变空串、`text_selection_rects` 0 个矩形(选区高亮消失,Ctrl+C 静默无输出)。
- **Fix:** 全选范围改从 `RichDoc` 模型取(首/末块 id),`selection_text`/`text_selection_rects` 对占位块回退到模型派生纯文本(把块纯文本存入骨架/估算表,或把 `&RichDoc` 传入选区查询);补长文档 Ctrl+A 与滚动后选区保留回归测试(现有 Q-245 测试文档仅 5 块全在视口内)。
- **If we skip:** 长文档「全选/复制」功能名不副实,用户以为复制全文实际只一屏且无提示。

**4. 翻译结构投影与 `<br>` / callout 单元错位:译文塞进错误块、后续译文丢失** (`crates/aimio-translate/src/projection.rs:135-149,240-258`;`unit.rs:75-110`;`crates/aimio-markdown/src/document/import.rs:50-70,102-112`)
- **What:** `split_units` 按 AST 产单元(`<br>` 是 Html → `Verbatim`;callout 头行与正文都在 Paragraph 单元里),而 `project_translation` 在 RichDoc 上对 Paragraph/Heading **按类型前向找下一个单元**并推进游标,不按源范围对齐;`import_document` 又把独占 `<br>` 变成 Paragraph、把 callout 头剥离后重解析正文。
- **Problem:** 实证 `"First.\n\n<br>\n\nSecond.\n"`:units = `[P(First), Verbatim(<br>), P(Second)]`,RichDoc 3 个段落;投影后 block1(`<br>` 块)文本变成 `T2(Second.)` 的译文,真正的 block2 仍为原文 `Second.`。实证 `"> [!NOTE]\n>\n> Body.\n\nNext.\n"`:units = `[P("[!NOTE]"), P("Body."), P("Next.")]`,投影后 callout 正文显示 `T1`(`[!NOTE]` 的译文)、`Next.` 段落显示 `T2`(Body 的译文),`Next.` 自己的译文 `T3` 丢失;`"> [!NOTE]\n> Body."` 单段时正文还会出现 `[!NOTE]`/`> ` 字面。
- **Fix:** Paragraph/Heading 匹配加源范围校验(跳过 `source` 落在 Verbatim 单元范围或 callout 头行的块),或按单元 `range` 与 RichDoc 块 `source` 对齐;`split_units` 对 Blockquote 先按 `callout_head` 同口径剥离头行(其作为 Verbatim 或跳过);补 `<br>` 与 callout projection 回归测试。
- **If we skip:** 含 callout 或独占 `<br>` 的文档译文视图整段错位(译文串段/丢段),译文视图与导出不一致。

**5. CLI 只读命令 `--output` 可指向 `--input` 原文:`translate --action plan|render` 等直接覆盖源文件** (`crates/aimio-cli/src/commands/translate.rs:84-87`;`crates/aimio-cli/src/main.rs:40`;`crates/aimio-cli/src/commands/mod.rs:97-114`)
- **What:** `ensure_output_not_source` 只在 `edit`、`export`、`settings`、`translate --action export` 四处调用;`--output` 由 `args.rs:88,121` 作为全局选项对所有命令生效,`main.rs:40` 统一 `write_result(output, body)` 原子写盘。
- **Problem:** 具体命令 `aimio-core translate --input doc.md --action plan --output doc.md`(或 `--action render`):读取原文后成功返回,随即用 JSON envelope(或纯文本输出)覆盖 `doc.md`,退出码 0,原文丢失。`parse/document/outline/links/footnotes/layout/scene/validate/query` 等接受 `--input/--output` 的只读命令同理;与 `capabilities`/设计稿「output must not equal the source document」「原文仅由保存写回」直接冲突。
- **Fix:** 在 `dispatch`/`main` 层统一校验:凡带 `input` 文件且 `output` 非 `-` 的命令,除 `edit --in-place` 外一律 `ensure_output_not_source`;补 `translate plan/render` 与 `parse` 的拒绝测试。
- **If we skip:** Agent/脚本一次参数写错即不可逆覆盖原 Markdown,且命令报成功。

**6. 源码编辑器把 CRLF 的 `\r` 留在行内:行尾点击/End/Backspace/Delete 损坏换行** (`crates/aimio-editor/src/model.rs:101-110`;`crates/aimio-editor/src/layout.rs:89,218-231`;`crates/aimio-workspace/src/document.rs:113-114`;`crates/aimio-app/src/workspace/document.rs:392`)
- **What:** `LineIndex::line_range` 用 `next.saturating_sub(1)` 只排除 `\n`,`\r` 留在行内;`read_text` 直接 `read_to_string` 不归一化;新编辑器/源码页以原始文本建索引,`End`/点击行尾落在 `\r` 与 `\n` 之间。
- **Problem:** 打开 CRLF 文件 `"abc\r\ndef"`:首行范围 `0..4`(`abc\r`);点击行尾或按 End 后输入 `X` → `"abc\rX\ndef"`(换行拆坏);Backspace 删 `\r` 留 LF-only;Delete 删 `\n` 留裸 `\r`。Windows 文档普遍 CRLF,源码/分栏左栏(默认可用)随便行尾编辑即可能损坏文件换行格式。
- **Fix:** `line_range` 在行尾是 `\r\n` 时回退掉 `\r`(或 `LineIndex` 直接存去换行的行尾);删除换行时把 `\r\n` 当整体;补 CRLF 下 End/输入/Backspace/Delete 回归测试。
- **If we skip:** 大量 Windows Markdown 在源码页编辑后换行被写坏(混合 CRLF/LF 或行被拼接)。

### Should fix

**7. `<sub>/<sup>` HTML 回退不被文档导入器识别:跨粗体/`<del>` 的下标往返损坏、后续保存写 HTML 对象** (`crates/aimio-markdown/src/document/import.rs:346-381`;`document/inline.rs:44-51,326-347`)
- **What:** 序列化在方言包裹失败时回退 `<sub>…</sub>`/`<sup>…</sup>`;但 `formatting_tag` 只认 `strong/b/em/i/del/s/strike/mark`,`append_inline_nodes` 无 sub/sup 分支。
- **Problem:** 实证 `~a **b** c~`:导出 `<sub>a </sub><strong><sub>b</sub></strong><sub> c</sub>`;再导入 `<sub>` 变 `RawHtml` 对象(文本含 `￼` 占位),再导出为 `<sub>a </sub><sub>**b**</sub><sub> c</sub>`——粗体丢失、字面 `**b**` 出现。`<del>~x~</del>`(或编辑下标文本含 `~`/反斜杠)同路径损坏为 `<sub>~~x~~</sub>`。
- **Fix:** `formatting_tag` 识别 `sub`/`sup`,import 分支置 `next.sub`/`next.sup`;补跨粗体/删除线的下标往返测试。
- **If we skip:** Q-241 新方言在常见组合(下标内含粗体/删除线)下编辑保存即损坏文档。

**8. OpenAI SSE `finish_reason` 任何非 null 都当正常收尾:`length`/`content_filter`/`""` 的截断译文写缓存并永久命中** (`crates/aimio-translate/src/openai.rs:378-392,428-431`)
- **What:** `finished = choices.any(|c| c.finish_reason.as_ref().is_some_and(|v| !v.is_null()))`,不看值;见 finished 即 `saw_end=true; break`,只要译文非空就 `Ok`。
- **Problem:** 模型 max_tokens 截断(`"length"`)或内容过滤(`"content_filter"`)时最后一帧带已有前半段译文 → `read_sse_stream` 返回 `Ok(前半段)` → `commit_unit` 写入 `TranslationCache`,之后永远缓存命中;部分网关中间帧发 `""` 会让流在第一帧就收尾,只接受首段。
- **Fix:** 按值判定:`"stop"` 正常结束;`null`/缺省/空串不算结束;`"length"`/`"content_filter"` 返回 `ProviderError::Protocol`(不写缓存);补测试。
- **If we skip:** 半截译文被当成功固化,用户重译无效(需清缓存)。

**9. 配置输入稳健性:缺 `version` 的现代配置按 v1 迁移并立即覆写,静默丢 providers/API key/快捷键等** (`crates/aimio-config/src/lib.rs:441-454,488-493`;`model.rs:180-193`;同族 `lib.rs:430-437`、`proxy.rs:9-15,92-129`)
- **What:** `version` 缺失一律当 1;`ConfigV1` 有 `#[serde(default)]` 但无 `deny_unknown_fields`,新结构字段全部忽略;随后 `version < FORMAT_VERSION` 分支 `config.save(path)` 覆写原文件。现有测试 `config.rs:369-379` 只锁了 `{"theme":"dark"}` 这种纯 v1 形态。
- **Problem:** 手改 `config.json` 误删 `"version": 8,` 一行但保留 `providers`(含 api_key)/`features`/`shortcuts`/`display`/`recent_workspaces` → 启动加载成功(无 `.json.bad` 备份),将原文件改写为只剩 v1 字段的 v8 配置,其余全部丢失且不可恢复。同族已核实:`read_to_string` 不剥 UTF-8 BOM → PowerShell 5.1/记事本写了 BOM 的配置被 `serde_json` 拒(`expected value at line 1 column 1`)→ boot 改名 `.json.bad` 并回退默认;`ProxyMode` 未走 `lenient_enum!(...)` → 手改 `"mode":"Manual"` 整份配置失败;代理地址 `valid_host_port/valid_host` 放行无括号多冒号(`::1:7890`、`127.0.0.1:7890:9999`)→ 保存 `http://::1:7890` 这类非法 URL,运行期全断网。
- **Fix:** 仅当 JSON 不含新结构键时才允许缺 `version`→v1,否则返回 `ConfigError` 走 `.json.bad`;解析前 `strip_prefix('\u{feff}')`;`ProxyMode` 改 `lenient_enum!`;非括号 host 含 `:` 直接判非法;逐项补测试。
- **If we skip:** 手改配置一次小失误即丢全部偏好/密钥,或一个非法代理值让全部联网静默失败。

**10. 原子写临时文件名内嵌完整原名:合法长文件名(实测 240 字符)保存失败 `InvalidFilename`** (`crates/aimio-config/src/atomic.rs:10-23`)
- **What:** `temp_path_for` 生成 `"." + 原文件名 + "." + pid + "." + seq + ".aimio-tmp"`,额外约 20+ 字符。
- **Problem:** 实证:240 字符文件名 `.md`(Windows 单组件 <255 合法、路径 <260)可被读取打开;`write_document` 在 `File::create(tmp)` 返回 `Os { code: 123, kind: InvalidFilename }`,目标未创建——这类文档能打开编辑但永远无法保存。`save` 失败只报通用错误,无其它保存路径。
- **Fix:** 临时名不再内嵌完整原名(用 `.aimio-tmp-{pid}-{seq}` 或短哈希),同目录唯一即可;补长文件名保存测试。
- **If we skip:** 合法长文件名文档变成「只读」无法保存。

**11. 宫格缩略任务预算仍用旧模型估算(12MiB / 526KiB ≈ 23 张):大屏可见窗口第 3 行起永久骨架** (`crates/aimio-gallery/src/thumb.rs:10-12,57-104`;`crates/aimio-app/src/gallery/layout.rs:113-120`;`gallery/thumb/prefetch.rs:85-150`)
- **What:** `thumb_tasks_in_rows` 仍按 `estimate_doc_bytes(PREFIX_BYTES)=64KiB*8+2KiB=526,336` 与 `MAX_BYTES=12MiB` 截断,最多返回 23 个路径;预取只加载 tasks 内路径;`render_doc` 对无缓存条目只画骨架、不自行解析。新 `ThumbStore` 预算是 32MiB/256 条(`thumb/state.rs:28-29`)。
- **Problem:** 2560×1440 最大化宫格(约 8~10 列 × 5 可见行 + 预取行 ≈ 48~60 卡)只加载前 23 张,其余可见卡永久骨架;切换/排序/刷新同样受限。与 Q-244「统一低清位图管线」预算口径脱节。
- **Fix:** 任务预算按新位图实际尺寸(256×288×4≈288KiB)或直接沿用 `ThumbStore` 的预算常量,保证覆盖可见窗口+预取行;补大屏窗口任务数测试。
- **If we skip:** 大窗口宫格大部分卡片永远空白。

**12. 缩略图远程徽标重试链路断点:离屏 Context 的 no-op waker + 离线 Pending 每帧重栅格耗尽预算** (`crates/aimio-app/src/gallery/thumb/raster.rs:122-143`;`base_render.rs:57-73`;`md_base/remote.rs:331`;`thumb/state.rs:208-218`;`state_doc.rs:44-60`)
- **What:** `rasterize_doc` 用 `Context::new(theme)` 建离屏上下文(默认 `waker: Waker::new(|| {})`,`third_party/cpui/crates/cpui/src/context.rs:965`),其中 `remote::poll` 发起的下载线程拿到该 no-op waker;`Ready{retry:Some}` 永远算 `needs_raster` 且只受每帧 `RASTER_BUDGET=2` 限制;离线/弱网退避等待期 `RemoteState::Pending` 也置 `remote_pending=true`。另 `set_remote_image` 返回 true 时只 `request_repaint` 不置 `remote_pending`,两帧窗口内刚就绪的图会以 `retry=None` 烘焙占位。
- **Problem:** `reduce_motion` 开启或远程解码超过 180ms 淡入窗口时,线程完成调 no-op waker,主窗不醒,`retry` 无人驱动 → 卡片远程徽标永久占位。离线/弱网下首屏含徽标的前两张卡每帧吃满栅格预算、每帧重跑完整布局+两次离屏渲染,同视口其它 `DocPending` 卡永久拿不到预算停在骨架(UI 线程持续空转)。
- **Fix:** `rasterize_doc` 接主窗 `ui.waker()` 并 `ctx.set_waker`(或离屏捕获层设 `defer:true` 禁 spawn);`RemoteRetry` 加时间节流/退避等待期内不栅格化;`retry` 不优先占用未栅格化卡的 `RASTER_BUDGET`;`set_remote_image` 为 true 时置 `remote_pending=true`。
- **If we skip:** 弱网/离线宫格掉帧或卡片长期不显示;`reduce_motion` 用户徽标永不出现。

**13. `remote_watch` 不清理滚出视口的 Pending URL:继续占满 inflight 8 名额,新可见远程图被阻塞** (`crates/aimio-app/src/workspace/reading_base/mod.rs:350-367`;`richtext/render.rs:339-362`;`crates/aimio-app/src/md_base/remote.rs:150-177,239-305`)
- **What:** `observe(&mut watch, wanted)` 只追加/更新,只有 Ready/Failed 才 `forget`;`poll` 每帧把该 URL 的 `observed_tick` 刷新为当前 tick;`end_frame` 保留 `observed_tick >= tick` 的任务,`inflight_full` 上限 8。
- **Problem:** 文档首屏 10 个远程图、弱网:前 8 个占满 inflight(退避队列 0.5s/1.5s/4s);滚到后续含远程图段落,旧 8 个已不在 `wanted` 但仍在 `watch`、每帧被 poll 保持名额,新可见 URL 因 `inflight_full` 无法 `spawn_decode`,要等旧任务重试耗尽(~6s+)才腾位。
- **Fix:** 每帧把 `watch` 裁剪为当前 `wanted`(或只对 `wanted` 中的 URL 调 `poll`),离开视口的 URL 不再刷新 `observed_tick`,自然释放 inflight;补滚动切换测试。
- **If we skip:** 弱网下滚动到新远程图片长时间空白。

**14. 预览右键菜单快照保存的 `AssetId` 是场景资产下标:菜单打开期间场景重排会操作到错误图片** (`crates/aimio-app/src/workspace/reading_base/context_menu.rs:31-40,400-417,424-472`;`crates/aimio-markdown/src/scene/build_items.rs:29-33`)
- **What:** `ImageContext` 跨帧保存 `asset: AssetId`;`AssetId` 是每次 `Scene::build` 按 `assets.len()` 递增的下标。`ZoomImage`/`CopyImage`/`SaveImageAs` 执行时用旧下标从**当前帧** `scene` 取内容/元信息。
- **Problem:** 文档中图片 A(延迟本地/远程图)在图片 B 之前;右键 B 打开菜单(快照 B 当前下标);菜单打开期间 A 后台解码完成,下一帧重排把 A 的资产插入 `assets`,B 下标后移;此时点「复制图片/放大查看/另存为」用旧下标取到 A 的内容/元信息 → 复制或另存错图、放大错图。
- **Fix:** 菜单快照直接保存 `Option<ImageContent>`(Rc/Arc 克隆廉价)与完整元信息,执行时不再用旧 `AssetId` 索引当前 scene;或按 `url+source+rect` 在当前 scene 重定位;补并发加载测试。
- **If we skip:** 延迟/远程图片文档的右键图片动作偶发作用于邻近图片。

**15. 大图(>~64MP)直接解码失败且先全尺寸解码:12000×8000 JPEG 无法显示,50MP 也先占 ~200MB 再缩小** (`crates/aimio-app/src/md_base/adapters.rs:94-118`;`third_party/cpui/crates/cpui/src/ui/image.rs:133-135,170-175`(JPEG/WebP 256MB 像素上限,PNG 同口径);`crates/aimio-markdown/src/media/image/decode.rs:211-256,427-443`;`thumb.rs:13-28`)
- **What:** `CpuiCodec::decode` 直接 `Bitmap::from_png/from_jpeg/from_webp` 全尺寸解码,cpui 对解码后像素 >256MB 直接报错;核心 `decode` 先全尺寸解码再 `raster_from_image` 缩小;缩略图/正文/查看器全走这条。
- **Problem:** 12000×8000(96MP,384MB RGBA)超过 cpui 256MB 上限 → 文档/宫格/查看器一律解码失败占位(实际只需 256px 缩略或 ~820px 正文);50MP JPEG 也会先分配约 200MB 再缩小,4 个并发缩略解码线程可瞬时 ~800MB。
- **Fix:** 给 `RasterCodec`/解码管线加目标尺寸缩放解码(JPEG DCT scale-to-fit、PNG 降采样/按行),不要先全尺寸解码;统一 `LOCAL_IMAGE_MAX_BYTES` 与缩略 `MAX_SOURCE_BYTES` 口径;补大图用例。
- **If we skip:** 现代手机高像素照片(48MP~200MP)在文档/宫格里显示失败或内存尖峰。

**16. 免费源 markup 两处内容损坏:长段切点丢空白 + 链接目标被送译** (`crates/aimio-translate/src/free/markup.rs:64,307-310,338-345`;`free/markup/inline.rs:22-48,72-84`;`markup.rs:215-236`)
- **What:** `split_long` 把切点设在空白之后且把 pieces 直接作为 Translate 段,`restore` 对每段 `.trim()`;`link_end` 取第一个 `]`,`shortcut_reference_end` 把无匹配的 `]` 之后留给 pending 文本。
- **Problem:** 实证:200 个 `"word "` 的长段(1005 字节)identity 翻译 `restore` 后长度 1004,切点丢一个空格 → 译文出现 `wordword` 粘连;`Click [![Build](badge.svg)](other.md) now.` 的送译分段为 `["Click","![Build","](other.md) now."]`,`See [foo [bar]](other.md) here.` 送译 `"](other.md) here."`——相对链接目标被当自然语言送译,机器翻译改写大小写/词形即写坏链接。
- **Fix:** `split_long` 把切点处空白抽成 Keep(或只 trim 整段首尾、不 trim 片段接缝);链接扫描维护 `[`/`]` 嵌套深度并跳过行内代码/转义,`shortcut_reference_end` 对 `Some(b']')` 后续拒配;补 identity 长段/嵌套括号/徽章链接测试。
- **If we skip:** 长英文段落每 ~900 字节丢空格;嵌套括号/徽章相对链接 URL 被翻译改写写坏。

**17. `save_image_as` 在 UI 帧内同步读/PNG 编码/写盘,且用 `std::fs::write` 非原子写** (`crates/aimio-app/src/preview/image_actions.rs:78-105`;`shell/prompts.rs:195`;`shell/title_bar.rs:148`)
- **What:** `collect_results` 在 `title_bar` 渲染帧内调用 `save_image_as`;它对本地源同步 `fs::read`+`fs::write`,对远程/data 图在 UI 线程 `encode_rgba_png` 后 `fs::write`;两处都绕过原子写。
- **Problem:** 大图另存(本地大文件 memcpy 或 2560 边 PNG 编码)在渲染帧同步执行 → 卡帧;写盘中断/磁盘满在目标路径留下半截文件(违反「一切写盘原子化」红线,对照 `aimio_workspace::write_document`/`aimio_config::write_atomic`)。
- **Fix:** 参照 `copy_image_async` 放后台线程 + mpsc + waker,写盘改 `aimio_config::write_atomic`,失败走 toast;补失败注入测试。
- **If we skip:** 大图另存卡顿,写盘失败损坏目标文件。

**18. 派生导出层与渲染/投影口径不一致:表格形状不校验 + 注释前缀丢可见内容 + callout 标题丢失** (`crates/aimio-translate/src/view.rs:61-79` vs `projection.rs:189-214`;`crates/aimio-markdown/src/document/export_text.rs:103,365,51-55,269-283`)
- **What:** `project_translation` 对表格译文做 `import_table_cells`+`table_shape_matches` 校验,失败保留原表;`render_view`/`export_translation` 直接 `out.push_str(translation)` 不校验。`plain_block`/`html_block` 对 `raw.trim_start().starts_with("<!--")` 的 HtmlBlock 整块跳过;Blockquote/callout 分支不输出 head/title。
- **Problem:** 实证:3 行 2 列表格的缓存译文只有 1 列(`| X |\n|---|\n| Y |`),projection 保留原表,但 `export_translation` 写出这个坏表到 `.zh.md`(预览与导出不一致)。实证:`<!-- c --><div>visible</div>` 渲染 `visible`,plain/HTML 导出均 `""`(整行可见内容丢失)。`> [!NOTE] 标题\n> 正文` 导出丢 `标题`。
- **Fix:** 抽出表格形状校验供 `render_view` 复用,形状不符回退 `unit.source()`;注释块仅在解析为纯注释(去掉注释后仅空白)时跳过;导出带 `parse_head` 返回的标题;补三类导出回归测试。
- **If we skip:** 导出译文/HTML 与预览不一致,可见文字静默丢失。

### Nice to have

**19. `cpui_bitmap` 每帧重建 `cpui::Bitmap`(新 key),cpui 缩放缓存永不命中:查看器/正文缩放图片每帧整张重平均** (`crates/aimio-app/src/md_base/adapters.rs:113-118`;`preview/lightbox/render.rs:466,473`;`workspace/viewer/image.rs:208,214`;`md_base/paint.rs:91,112`;`third_party/cpui/crates/cpui/src/ui/image.rs:57-66` 与 `context/images.rs:26-46`)
- **What:** `Bitmap::from_rgba` 每次分配新 `key`(NEXT 自增);cpui 缩小副本按 `(bitmap.key(), size)` 缓存;app 绘制路径每帧调用 `cpui_bitmap(raster)` 构造新 Bitmap。
- **Problem:** 查看器打开 2560px 图片缩到适应窗口或平移时,每帧 key 变化 → cpui 找不到副本、整张重新缩放平均(并分配/释放),帧耗高且无谓内存抖动;正文多图滚动同理。
- **Fix:** 在 `md_base` 按像素 `Arc` 指针/弱引用 + 小 LRU 缓存 `cpui::Bitmap`,随文档/缓存生命周期清理;GIF 按帧缓存;补缓存命中测试。
- **If we skip:** 大图浏览/平移帧耗显著偏高。

**20. GIF `stored_width()` 返回逻辑画布宽而非缩略后的帧宽: `covers()` 恒真,变宽后复用 400px 帧、升级不触发** (`crates/aimio-markdown/src/media/image/mod.rs:146-161`;`decode.rs:334-365`;`cache.rs:158-172,305-315`)
- **What:** `decode_gif` 把帧缩到目标 `tw×th` 但存原始 `width/height`;`ImageContent::stored_width()`/`size()` 对 Gif 都返回 `animation.width`(逻辑画布),`covers(max_px)` 因此恒真。
- **Problem:** 2000×1000 GIF 按 400px 解码后帧像素 400px,但 `stored_width()==2000`;1200px 宽度请求经上一代 carry / 远程注入复用了 400px 帧;`set_remote_image` 也因 `2000 < 2000` 为 false 跳过块缓存失效,不触发高清升级。
- **Fix:** `stored_width()` 对 Gif 返回首帧实际像素宽(`frames[0].pixels.pixel_size().0`);补 GIF 变宽升级/复用测试。
- **If we skip:** 大 GIF 放大显示发虚且不会自动重解码。

## 附录:已核实但未编号的次级发现(24 条,供后续认领)

> 受 20 条编号上限约束,以下均已亲读代码/实证,按领域一句话列明(位置 → 问题与最小修法)。

| 领域 | 位置 | 发现 |
|---|---|---|
| 译文性能 | `app/src/translate/translate_base.rs:41-53`、`md_base/local.rs:59-78`、`app_init.rs:132` | 译文视图的 `ReadingBase` 未开延迟图片解码,本地/data 图在 UI 帧同步读盘解码(分栏拖动逐帧重解)→ 译文视图也开 deferred 并让 `local::poll` 收割两宿主 |
| 视图 | `app/src/richtext/bridge.rs:111-131,242-246`;`workspace/panes.rs:102-136,233-252` | Split/Source↔Preview 切换未 `keep_anchor`/未预置 anchor,新滚动容器从 0 覆盖 `viewport.anchor` → 切布局回文首;切换前恒 `keep_anchor` |
| 性能 | `aimio-workspace/src/recent.rs:37-69`;`app/src/workspace/home.rs:104-124` | 主页每帧同步 `is_file/is_dir` 最近条目(最多 50+20),离线网络盘/断映射盘整页卡死 → 缓存 TTL 或后台校验回填 |
| 数据安全 | `aimio-workspace/src/files.rs:145-158` | 大小写敏感目录中纯大小写重命名绕过 `target.exists()` 冲突检查并覆盖另一文件 → `same_ignore_case` 时先确认同文件(文件 ID/canonicalize)再两步 rename |
| 配置/网络 | `aimio-translate/src/openai.rs:129-144` | `is_local_endpoint` 只认小写 scheme 且未剥 userinfo:`http://localhost:80@evil.com/v1` 判本地(免 key/绕代理)、`HTTP://localhost:11434` 判远端(本地 Ollama 需求 key) → scheme 忽略大小写并先 `rsplit_once('@')` |
| CLI | `cli/src/commands/batch.rs:127`、`main.rs:40` | batch 内层 `args.output` 被 `_args` 丢弃,返回 `ok:true` 却不写文件 → 显式拒绝或按内层 output 写盘 |
| CLI 契约 | `cli/src/commands/schema/mod.rs:60`、`schema/input.rs:21,83-92`、`commands/mod.rs:129,167` | 自描述漂移:`batch --summary` 未入 schema/COMMAND_DOCS;`help --command` 被 schema 宣称但 `HELP_OPTS` 拒绝(实际用位置参数) → 同步 |
| 动作/CLI | `aimio-actions/src/lib.rs:125`;`cli/src/commands/mod.rs:155-164` | `find` 标 `Core("scene")` 但 CLI 无 `scene --query`,Agent 按注册表调用报 unknown option → 改 GuiOnly 或补 `scene --query` |
| CLI | `cli/src/commands/render.rs:37-47,80-90`;`aimio-markdown/src/render/reading.rs:24` | `--paragraph-spacing 0` 被 `parse_positive_f32`(`<=0` 拒)挡下,但常量/schema 允许 0 → 该参数改 `>=0` 解析 |
| 宫格 | `aimio-gallery/src/sort.rs:81-91`;`index.rs:341` | 宫格按含 `.md` 的原名排序、列表按去扩展显示名排序 → `note-1.md`/`note.md` 两视图顺序不同;统一排序键 |
| 编辑器 | `aimio-editor/src/model.rs:508-519` | 多行 `outdent` 的 `shift` 用已偏移的 `out` 与后续原始 `edit.start` 比较 → 多行选区坐标错(map 原 pos + 累计删除量) |
| CLI 安全 | `cli/src/commands/settings.rs:86-93` | `settings show` 无 scheme 代理 userinfo 不脱敏(`user:pass@host:port` 明文输出)→ 无 `://` 也按 `@` 分离打码 |
| 图片菜单 | `aimio-workspace/src/image_menu.rs:46-60` | 根相对 URL `/pics/a.png` 的「复制相对路径」返回 `\pics\a.png`(非文档相对);绝对路径保留 `..`/`.` → 归一化/改 `relative_under` (实测) |
| 文件名 | `aimio-workspace/src/files.rs:247-251` | `is_reserved_device_name` 只看最后点前 stem,`NUL.tar.gz`/`con.tar.gz` 绕过 → 同时查首点前分段 |
| 方言 | `aimio-markdown/src/document/import.rs:403-418,455-464`;`parse/dialect.rs:83-94` | `~$x$~` 导入为无 sub 标记的公式对象,保存丢 `~`(实测导出 `$x$`)→ 配对跳过 mark-less 对象或保留字面定界符 |
| 图片 | `aimio-markdown/src/semantic/image.rs:152-176` vs `media/image/cache.rs:272-295,327-341`,`decode.rs:392-394`,`typeset/image.rs:8-23` | 协议相对 `//` 与混合大小写 scheme(`HTTPS://`/`DATA:`)分类为 Remote/DataUrl,但 `load_image`/`resolve_image` 用小写前缀判本地分支并缓存 `None` → 图片永不渲染;统一 scheme 分类 |
| 更新 | `aimio-update/src/remote_image.rs:77-80,347-353,375-418` | `url_host` 精确小写匹配 scheme(大写 HTTPS 图被拒);SSRF 过滤漏 IPv4-compatible/translated IPv6(`::127.0.0.1`)与 `240.0.0.0/4` → 修两处判定 |
| 翻译 | `aimio-translate/src/openai.rs:419-427`;`free/mod.rs:122-134` | SSE `error.message` 与 JSON `error_reason` 未截断,2MB 错误文本进 failures/顶栏 → 套 200 字截断 helper |
| 翻译 | `aimio-translate/src/free/microsoft.rs:117-136` | `decode_html` 对无分号 `&` 串每遇 `&` 重扫到末尾 → O(n²)(2MB 异常响应可占满 CPU);限制实体窗口(≤32 字符) |
| 更新 | `aimio-update/src/remote_image.rs:189-194,458-512` | 每次缓存未命中都全量 `read_dir`+metadata+sort `remote-images/`(N≈3000 时每图 ~3000 stat)→ 节流/周期化 |
| 解析 | `aimio-markdown/src/parse/mod.rs:60-66,134-141` | 前缀扫描把文首 `---` 当 frontmatter 且不验证闭合/允许 `...`,文首主题分隔线未闭合时 `safe_prefix_len=0`(首屏全量解析)、缩略读至 64KiB 上限 → 按 markdown-rs 口径预扫闭合 |
| 预览 | `aimio-markdown/src/typeset/layout.rs:467-487`;`typeset/images.rs:415-498` | 失败/未加载图片占位也登记媒体槽 → 悬停画 accent 环却无任何按钮(空交互)→ 占位不注册或空按钮不画环 |
| 图片动作 | `aimio-app/src/preview/image_actions.rs:37-43,90-93`;`typeset/images.rs:52-79` | 「复制图片」/远程「另存为」用场景资产里预览显示分辨率位图(1x 约 820px、2x 1640px)而非原图/2560 高清 → 复制出的图发虚;按需高清解码 |
| 清理(Lean) | `aimio-markdown/src/media/image/encode.rs:32`;`aimio-gallery/src/index.rs:191`,`thumb.rs:31` | `encode_content_png` 生产零调用;`workspace_entry_from_listing`/`plan_tasks` 仅自测引用 → 删除约 60 行(留待 Q-246 批注/复用前再评估) |

## 缺测试汇总(高风险分支,修复对应发现时一并补)

长文档(>视口+overscan)全选与滚动后选区保留(#3,现有 Q-245 测试仅 5 块);`<br>`/callout 翻译投影(#4);字面 `^` 转义往返(#1);方言长行未闭合定界符耗时(#2);`<sub>/<sup>` 回退往返(#7);`finish_reason` `length`/`content_filter`/`""`(#8);配置缺 version 现代字段/BOM/非法 ProxyMode/代理 IPv6 地址(#9);长文件名原子写(#10);大屏宫格任务数与远程重试链路(#11/#12);滚动后远程观察表释放(#13);右键菜单并发加载 AssetId(#14);大图缩放解码(#15);免费源长段 identity 往返/嵌套括号链接(#16);图片另存失败注入(#17);表格形状导出/注释前缀/callout 标题(#18);`cpui_bitmap` key 缓存(#19);GIF 变宽复用(#20);CRLF 编辑器行尾编辑(#6);CLI output=input 拒绝(#5)。

## 查过、无问题(负结论,防下轮重复劳动)

- **单实例命名管道延迟写(候选被否定)**:临时探针实测客户端连上后延迟 150ms 再 `WriteFile`,服务端 `wait_io` 第二次等待阻塞到数据到达并收到完整 15 字节;`manual-reset` 事件复用未造成误判 EOF。
- **Windows junction 扫描(候选被否定)**:临时探针 `mklink /J` 自指循环联接,`symlink_metadata().file_type().is_symlink()` 为 true(Rust 1.101),`scan()` 正确跳过(entries=1、truncated=false);并非仅 `is_symlink_dir` 才识别。
- **原子写主链**:`write_atomic` 同目录临时名→写→fsync→改名、失败删临时、PermissionDenied 退避、启动清扫仍在位(除 #10 临时名长度与 #17 图片另存例外);保存守卫链(mtime 基线、草稿占位拒绝、失败保 dirty、目标消失拒绝)完整且有测试。
- **删除/移动误删面**:删除仍只走系统回收站,`move_targets` 排除自身/子孙,文件名校验拦保留字符。
- **翻译会话/缓存**:代次与通道断开自愈、取消令牌、SSE 行/字节上限与 `[DONE]` 处理、缓存 scope/旧布局清理、API key 仅进 Authorization 头(核对 ureq 重定向默认不带 auth)未发现新问题。
- **更新与远程图管控**:强制 https、sha256 校验、content-length 限长、rename 原子、重定向逐跳校验、`validate_public_url` 内网/链路本地/CGNAT/6to4/Teredo/NAT64 拦截主干、20MB/200MB 缓存名额在位(细节缺口见附录)。
- **解析/渲染护栏**:TeX 深链/长链、Mermaid 行驱动状态机、HTML 深度 64 与 script 丢弃、SVG 4MiB/8M px、GIF 帧上限、mdast 深度 256 + 迭代 drop、编辑事务 `check_invariants`+fuzz 仍成立;依赖边界守卫(核心/APP 结构守卫)全绿。
- **Q-245 右键选区菜单「复制/复制为纯文本」同源纯文本**:按方案 Q2 登记决策,不作为发现。

## 结论

- **Verdict:** 基础工程纪律仍健康(1467 测试全绿、守卫齐备、原子写/保存/删除/SSE/护栏主干可靠),但 **6 条 Must 必须先修**:#1/#2 是 Q-241 方言引入的数据损坏与解析卡死,#3/#4 是 Q-245 全选与翻译投影的确定性错误结果,#5 是 CLI 覆盖原文红线,#6 是 Windows CRLF 源码编辑损坏。建议先立一个 Q 行收 Must(1~6),再按域分批收 Should(Q-240~245 后续:翻译/导出、缩略图/图片、CLI/编辑器、配置/文件)。
- **Lean:** -约 60 行、-0 依赖可删(附录清理项:`encode_content_png` + 宫格两个未调用公开 API);无冗余依赖。
- **Not checked:** `third_party/cpui` 快照内部(仅按需查了 Context/Images/Bitmap 与解码上限);`aimio-markdown` 的 `render/highlight` 词法全部、`diagram` 布局细节、`semantic/footnote.rs`;`aimio-app` 的 `richtext` 全部输入细节、`ui/` 视觉原语、设置页多数页面、旺格转场;实机 UI 目测未跑(仅离屏单测 + 临时探针);`cargo fmt/clippy/check-size/check-secrets` 本轮未重跑(代码未改动,沿用同日门禁);依赖漏洞公告扫描未做。

## 更新记录

- 2026-12-30:初稿(全仓健康审计,6 Must / 12 Should / 2 Nice + 24 条附录;5 路分区并行 + 二遍独立取证 + 临时探针实证;两条候选经实证否定)。
