# 25-全仓健康审计(ponytail-audit,2026-12-19,Phase-10 W0~W7 之后)

- 状态:定稿
- 日期:2026-12-19
- 关联:[research/23 上一轮](23-ponytail-audit-2026-12-18.md) · [Phase-10 报告](../specs/phase-10/report.md) · [roadmap 看板](../roadmap/00-roadmap.md)(发现清单供建 Q 行认领)
- 何时读:接手下一轮修复 / 建 Q 行 / 复查 Phase-10 W0~W7 新代码与 Q-163 修复时
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。范围:当前 `main`(`4b12486`)全仓;
  重点审 Phase-10 新增/大改(`crates/aimio-richtext` 与 `crates/aimio-app/src/richtext/` 约 15k 行)及其集成点
  (快捷键/面板/桥接/图片缓存/同步),并对 Q-163 修复做抽验。
- 证据:本轮实地运行 `cargo test -p aimio-richtext --locked -- --test-threads=1` 全绿(41 测:edit 14 /
  fuzz 4 / image_source 2 / roundtrip 10 / structure 6 / w4 5);`cargo fmt --all -- --check` 通过;Git Bash
  跑 `scripts/check-size` 通过(2 项本地目录提醒:`briefs` 66 > 30、`tmp/` 59 > 20)、`scripts/check-secrets`
  通过(225 文件)。另在仓库外临时 Cargo 探针工程链接 `aimio-richtext` 实测复现发现 2/3/5/6/7(输出见各条);
  发现 1/4/8/9/10/11/13 为代码审查推导(触发条件见各条);未跑 `aimio-app` Harness/clippy/真实窗口/网络盘。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读器,Rust 编写,跑在 CPU 渲染
immediate-mode `cpui` 之上。打开 Markdown,提供源码/分栏/预览与 Phase-10 解锁后的所见即所得富编辑页(富文档
模型 + Markdown 往返 + 快照撤销),逐段调用免费源或 OpenAI 兼容模型翻译并做块级缓存,可导出 `.zh.md`。
**本轮假设负载**(同前):单人单进程、个人库几百~几千篇 `.md`、文档 ≤200KB 流畅/1MB 降级、1-8 个翻译 worker、
本地文件为主但工作区可能含 SMB/网络盘;多编辑器协同(VS Code 改同一文档)仍是真实工作流。

## 上轮(Q-163 / 审计 23)修复抽验(摘要)

- 修复真实落地:`ImageCache` 新增 `pass` 字段与活动集淘汰(`preview/md_image/cache.rs:53-55,206-267`),
  同帧 >16 图不再淘汰瀑布(但见发现 8 的 >128 新边界);`RemoteImages::oversized` 改按 URL 的 HashMap +
  预算(`remote.rs:59-60,110-186`);Windows 路径分量大小写不敏感(`workspace/mod.rs:126-151`、`shell/menu.rs:243-251`);
  扫描深度上限 `SCAN_MAX_DEPTH=64` + 测试(`workspace/mod.rs:50-52`);inline_text 的 `Ctrl+A` 无既有选区
  分支与 owner/hash 校验(`preview/inline_text/state.rs:33-41,199-205`);Mermaid `MAX_NODES`
  (`preview/mermaid/parse/flow.rs:111,152`);菜单未用勾选列/远程图只写不读 `deferred` 已删。
- 未发现上一轮修复回退。

## Must fix

**1. 解锁编辑页切到主页/设置/宫格后仍被判定为聚焦编辑态，全局格式/链接快捷键静默改隐藏文档**
(`crates/aimio-app/src/app.rs:514-517`、`crates/aimio-app/src/richtext/input.rs:29-30,41,134`、
`crates/aimio-app/src/richtext/bridge.rs:16-19`、`crates/aimio-app/src/richtext/command.rs:63-76`、
`crates/aimio-app/src/shell/shortcuts.rs:401-439`、`crates/aimio-app/src/workspace/section.rs:47-88`、
`crates/aimio-app/src/workspace/panes.rs:39-40`)
- **是什么:** `App::ui` 每帧只清 `source_editor.focused`;`rich_editor.focused` 只在 `richtext::render` 内由
  `canvas.focused()` 更新,页面不渲染时保持旧值 `true`。`is_editing_page()` 只看 `layout==Preview &&
  !page_locked`,不检查 `main_view==Document` / `active_surface()==LibraryContent`;而侧栏切主页
  (`enter_home`)、打开设置(`open_settings`/`toggle_settings`)、概览与宫格(`MainView::Gallery`)都不改
  `layout`/`page_locked`,也不清富会话。
- **问题:** 解锁编辑页、在正文选中一段文字 → 点侧栏「主页」或打开设置 → 按 Ctrl+B/Ctrl+I/Ctrl+K 等:全局
  `handle_actions` 认为在编辑页,`toggle_format_shortcut` 看到残留 `focused=true`,`apply_format` 修改隐藏
  文档的旧选区并 `sync_rich_to_app` 把 `App.editor` 改脏;Ctrl+K 还会在后台打开链接面板。编辑页「禁用翻译」
  门控也把主页/设置误判为编辑页。
- **修法:** 参照 `source_editor.focused` 在 `App::ui` 帧首清 `self.rich_editor.focused=false`(渲染编辑页时
  `handle_input` 会重新赋真值);并让 `is_editing_page()` 同时要求 `main_view==Document &&
  active_surface()==LibraryContent`。补 Harness 测试:解锁→选词→切主页/设置→按 Ctrl+B 文档与 dirty 不变,
  回文档后快捷键仍生效。
- **不修会怎样:** 用户看不见的文档被快捷键改脏,随后保存把无意修改写盘;与审计 20·3 已修过的源码编辑器同类
  问题只是换了入口。

**2. 跨叶选区删除/输入/剪切/粘贴静默失败；首块或末块为列表/代码/表格等时 Ctrl+A 后按键无反应**
(`crates/aimio-richtext/src/mutation.rs:75-187`、`crates/aimio-app/src/richtext/input.rs:172-204,253-296`、
`crates/aimio-richtext/src/edit.rs:298-306,534-548`)
- **是什么:** `delete_selection_in_work` 只处理同叶、同表格跨格、以及「起止都在顶层
  `Paragraph|Heading` 且 `PlacePath::Text`」的跨块合并;其余跨叶(列表项之间、引用/callout 段落之间、
  任何嵌套跨叶、表格↔段落、代码块端点)返回 `Unsupported`。`insert_text`/`paste`/`delete_backward` 都复用
  这条删除路径,而 UI 的 `with_editor(...is_ok())` 把 Err 静默当 `false`。
- **问题:** 探针实测:① `- item one\n- item two\n` 选区从第 1 项跨到第 2 项 → `delete_selection` 与
  `insert_text` 都返回 `Err("cross-leaf selection spans unsupported structure")`,拖选后按 Backspace/Delete/
  直接打字/剪切/粘贴全部无反应;引用内两段同理。② `# T\n\n- a\n- b\n`(末块列表)或
  `- a\n- b\n\nTail\n`(首块列表)上 `select_all()` 后删除返回同一错误 → 这类文档 Ctrl+A 再输入/退格全无
  反应;只有首尾都是顶层段落/标题时正常。跨叶格式切换同样只支持单叶(`toggle_format`),多段选区 Ctrl+B 等
  静默 no-op。
- **修法:** 模型层实现按文档序的通用叶范围删除:起止定位到顶层块及内部 `PlacePath`,逐叶截断/清空中段,
  删除完整顶层块与空容器(复用 `prune_empty_paragraph`/`fix_empty_task_items` 思路并覆盖嵌套叶),返回规范
  caret;`insert_text`/`paste` 自然复用。补测试:列表项跨选替换、引用两段跨选、首/末块为列表或代码块的
  Ctrl+A 删除与输入、跨叶剪切。
- **不修会怎样:** 编辑器核心交互在列表/引用/callout 文档上大面积失效且无提示,用户会以为应用卡死。

**3. 嵌套块目标 ID 用错顶层 ID 且 API 只认顶层块：嵌套源码框无法输入、嵌套表格/代码操作失败、同容器两张表布局互相覆盖**
(`crates/aimio-app/src/richtext/display.rs:209-287`、`input.rs:332-380`、`menu.rs:155-171,376-391`、
`command.rs:149-205`、`navigate.rs:308-357`、`geometry.rs:237-245`、`table_layout.rs:27-87,190-272`、
`paint_table.rs:27-69`;`crates/aimio-richtext/src/source.rs:116-170`、`table.rs:26-139`、`edit.rs:100-137`)
- **是什么:** `DisplayBlock.id` 对嵌套块一律是顶层块 ID(`walk` 的 `top`),只有 `path` 带嵌套路径;但
  `input.rs::source_ctx`/`source_apply` 用 `block.id` 调 `edit_source_block`,菜单 `code_ctx`/`table_ctx` 与
  `navigate::table_enter` 用 `block.id` 调 `set_code_language`/`edit_table`。模型侧 `set_source_block`/
  `edit_table` 又假定 `BlockId` 是顶层块并用它构造 `DocPos{block,...}`,`validate_pos` 要求顶层 ID。布局侧
  `compute_metrics`/`layout_positions`/`paint_tables` 用 `BlockId` 作表格键。
- **问题:** 探针实测:① 引用/callout/列表内的嵌套块(`> ![pic](a.png)`、`> $$\n> x^2\n> $$`、
  `> ```rust...`):在图片/公式/HTML 源码框打字走 `edit_source_block(top_id,...)` 返回
  `Unsupported: block has no editable source`(传子块自己的 id 也因 `validate_pos` 要求顶层 ID 而失败;
  源码框选区判定还要求 `PlacePath::Text`,嵌套路径直接不认);`set_code_language(top_id)` 返回
  `block is not a code block`;嵌套表格 Enter 加行/右键行列与对齐提交失败。② 同一引用内两张表(探针构造 2 列+3 列)
  共享顶层 ID:`tables`/`metrics` 键冲突,后一张覆盖前一张的列宽/网格盒,第一张表网格不绘制。
- **修法:** 给 `DisplayBlock` 增加「目标块自身 id」(源码/表格/代码各自的 `BlockId`)或让
  `edit_table`/`set_source_block`/`set_code_language` 接受完整 `DocPos`(top block id + path),并把
  `selection_after` 构造成 `(top_id,path)`;`layout.rs`/`table_layout.rs`/`paint_table.rs` 表格键改用叶子
  `key` 或 `(top_id,path)`;源码框选区判定用 `block.path`。补嵌套样本 Harness 测试(callout 内图片/公式/
  代码/表格、引用内两张表)。
- **不修会怎样:** callout/引用/列表内的源码框和表格/代码控件看起来可编辑却静默失败;含两张嵌套表的文档
  排版错位,复杂块无法正常编辑。

## Should fix

**4. 复制/剪切文本含 U+FFFC 占位符，段落间只拼一个换行；粘贴回来自动失败或合并段落**
(`crates/aimio-app/src/richtext/geometry.rs:247-294`、`input.rs:488-513`)
- **是什么:** `selection_text_state` 直接切片模型 `block.text`(行内对象是单个 `U+FFFC` 占位符),并把所有
  选中展示项用 `\n` join;`copy_selection` 把它 `ui.copy_text` 写系统剪贴板。
- **问题:** 复制 `Press <kbd>Ctrl</kbd>` 或含图片/公式/脚注的行 → 剪贴板是
  `Press \u{FFFC}Ctrl\u{FFFC}`,外粘贴可见占位字符;应用内粘贴走 `paste` 检查
  `text.contains(OBJECT_CHAR)` 直接 `Err("text contains U+FFFC")` 静默失败。复制两段 `A`、`B` 得到
  `A\nB`,粘贴回来按单换行规则合成一个段落 `A  \nB`(硬换行)而不是两段。
- **修法:** 剪贴板文本按模型序列化:行内对象转可读 Markdown/占位文本(`![alt](url)`、`$tex$`、脚注
  `[^id]`、原始 HTML 留原文),叶块之间用空行分隔,并让复制与剪切共用;若粘贴暂不解析 Markdown,至少对象
  转可读文本、块间用 `\n\n`。补含行内对象/多段复制→粘贴的回归测试。
- **不修会怎样:** WYSIWYG 复制粘贴最基本的往返丢失信息或失败。

**5. 纯文本 GFM 字面自动链接未转义且未做往返校验：输入的 URL/邮箱/`www.` 在重新打开后变成链接**
(`crates/aimio-richtext/src/inline.rs:27-66,292-338`、`export.rs:30-33`、`crates/aimio-md/src/lib.rs:65-76`)
- **是什么:** `write_escaped` 转义了 Markdown 标点但不转 `:`/`@`/`www.`;`inline_markdown` 只在 runs 带
  bold/italic/delete/highlight/link 时才用 `inline_roundtrips` 重导入校验,纯文本直接放行;`aimio-md` 用
  `ParseOptions::gfm()`(开启 `gfm_autolink_literal`),导入会把 `https://x.test`/`www.example.com`/
  `me@example.com` 解析为 `Link` run。
- **问题:** 探针实测:在纯段落键入 `https://x.test ` 后导出的文本重导入,原本单个无 marks run 变成
  `[plain, link, plain]`,`semantic_hash` 不相等;`www.example.com`/`me@example.com` 导入即带 link。用户
  保存重开后普通文本变链接色/链接行为,后续编辑与模型语义漂移,违反「导出→重导入语义一致」。
- **修法:** 在 `write_escaped` 对 GFM 自动链接触发形态做最小转义(`http:`/`https:` 的 `:`、`www.` 的首个
  `.`、邮箱 `@` 前加反斜杠),或让 `inline_roundtrips` 对所有含 `://`/`www.`/`@` 的纯文本候选重导入验证并
  自动转义;补三种输入的 roundtrip 测试。
- **不修会怎样:** 用户写进正文的普通网址/邮箱下次打开后悄悄改变渲染语义。

**6. 向表格单元格粘贴带换行的文本生成 Break 对象，导出被压平成空格，模型与文件不一致**
(`crates/aimio-richtext/src/paste.rs:102-117`、`export.rs:287-306`、`inline.rs:8-20`)
- **是什么:** `paste_in_work` 只对 Heading 拒绝 `multi_line`,对 `TableCell` 允许单片段(含
  `InlineObject::Break`)插入;`table_cell` 序列化时把换行替换成空格。
- **问题:** 探针实测:在单元格 `1` 末尾粘贴 `x\ny` → `Ok`,模型单元格文本为 `1x\u{FFFC}y`(含 Break);
  导出 `| 1x   y |`(3 个空格),重导入单元格变 `1x   y`、`semantic_hash` 不相等;重开文档后换行丢失,
  且模型内 Break 让宽度/命中与文件不一致。
- **修法:** `paste_in_work` 对 `TableCell` 中出现 Break/换行直接拒绝或按单行空格规范化(写入模型的文本也
  不含 Break);补「表格单元格多行粘贴拒绝/降级 + 重导入语义一致」测试。
- **不修会怎样:** 粘贴多行片段到单元格后内容被挤压成多个空格,源文件与内存模型漂移。

**7. 源码框末尾换行在每次 Enter/编辑时复制出额外空行(Image/HTML/Raw 块)**
(`crates/aimio-richtext/src/sync.rs:139-150`、`source.rs:116-149`)
- **是什么:** `resync` 替换范围时只在 `joined` 不以 `\n` 结尾时裁剪旧块范围尾部已有的换行;若
  `serialize_block` 结果本身以 `\n` 结尾(Image/HTML/Raw 源字符串以换行结尾),旧块后的块间分隔 `\n\n`
  原样留在 suffix,换行被追加到分隔前。
- **问题:** 探针实测:对 `![a](b.png)\n\nTail\n` 在图片源码框末尾插入 `\n`(等同一次 Enter)→ 导出
  `![a](b.png)\n\n\nTail\n`(多一个空行);再 Enter 一次 → `![a](b.png)\n\n\n\nTail\n`。每次编辑都在
  下一块前累积空行,改动其他区域字节。
- **修法:** `resync` 统一处理尾部换行:序列化块结果去掉末尾 EOL 再参与分隔拼接(源字符串内部保留),或当
  `joined` 以 `\n` 结尾时把 span 向后扩一个 EOL 吞掉后缀第一个换行;补 Image/HTML 源块尾随换行反复编辑的
  测试,断言下一块前空行数不变。
- **不修会怎样:** 每次在图片/HTML 源码末尾回车都改变文件其他区域(空行变多),违反「其余字节不变」。

**8. 编辑页每帧为全篇所有图片块加载解码；>128 张图时活动上限同帧内级联淘汰，每帧重复拉起解码线程**
(`crates/aimio-app/src/richtext/image.rs:198-275`、`mod.rs:160-168`、
`crates/aimio-app/src/preview/md_image/cache.rs:15-20,173-199,231-267`)
- **是什么:** `prepare_images` 收集文档全部带图片块的 `(key,url)` 逐个 `load_visual`(miss 即
  `spawn_load` 起线程),不筛视口;`ImageCache::enforce_bounds` 每次 `store` 若 `len>16` 先逐出
  `pass != self.pass` 的旧条目,若 `len>128` 再按 tick 逐出当前 pass 条目。
- **问题:** 文档含 150 个不同本地图片块时,解锁编辑页后每帧从第 0 个顺序遍历:首帧建满 128 条后逐出前 2 条;
  下一帧前两条 miss 重新 `spawn_load`,其插入又提前逐出尚未访问的旧 pass 条目,级联让大量图片同帧内先被
  逐出再重新 miss → 每帧重复起大量线程(解码并发槽只有 2,其余排队积压),CPU/线程数暴涨且不收敛;即使
  ≤128 张图,解锁也会一次性解码全部离屏图片(预览是窗口化按需)。
- **修法:** `prepare_images` 只对视口附近图片(复用布局 `ys`/`estimated` 或滑动窗口)调用 `load_visual`,
  离屏清状态;`ImageCache` 淘汰改为帧末统一 trim(或 `begin_frame` 标记后仅逐出旧 pass 条目),同帧新插入/
  访问条目不参与逐出;`spawn_load` 对 Pending 去重。补 >128 图帧循环与离屏图不加载测试。
- **不修会怎样:** 图片多的长文档进编辑页长时间卡顿,超过 128 张后持续耗 CPU/线程/内存。

**9. 行内 span 测量/绘制按全量线性扫描，高亮代码块排版与每帧绘制退化为平方级**
(`crates/aimio-app/src/richtext/layout_inline.rs:404-439,492-543`、`layout_code.rs:44-135`、
`paint.rs:358-462`、`preview/inline_text/wrap.rs:164-245`)
- **是什么:** `text_spans` 对代码块按 token 生成 span(`code_spans` 每个高亮 token 一条,大代码块可达
  数千~数万条);`wrap_styled` 每个断行单元调 `width_of` → `measure_range` 遍历全部 spans;`paint_styled`
  每行又遍历全部 spans,`hit_line` 每字符 `find` 全量 spans。`layout_code` 每次编辑重建布局都重跑高亮与
  折行(无预览那样的 `HighlightCache`)。
- **问题:** 50~100KB 的高亮代码块(数千行、上万 span)在编辑页每敲一个字符触发布局重建:折行单元数 ×
  token 数(可达 1e8~1e9 次区间判断),`paint_styled` 每帧行数 × token 数,远超 16.7ms 预算;现有 200KB
  性能基准是普通段落文档,未覆盖单块大代码。
- **修法:** spans 已按 range 有序,`measure_range`/`hit_line`/`paint_styled`/`align_lines` 改用二分定位首
  个相交 span 并在 `span.range.start >= end` 时 break;更好像预览 `Layout` 那样按行预切片段缓存,命中/
  绘制只遍历当前行相交 span;代码块复用 `HighlightCache`。补大代码块排版/输入耗时基准。
- **不修会怎样:** 文档里一个数百行以上的代码块就能让编辑页卡顿到不可输入,性能承诺只对普通段落成立。

**10. 编辑页解锁期间，源码布局发起的选区翻译结果落地会绕过富会话直接改 `App.editor` 并触发重导入清历史**
(`crates/aimio-app/src/editor/editor_commands.rs:99-128`、`editor/commands.rs:157-185`、
`crates/aimio-app/src/richtext/bridge.rs:50-53,62-75`、`app.rs:547`)
- **是什么:** `poll_selection` 落地时只检查 `self.editor != content_snapshot || self.running`,不检查
  `is_editing_page()`/解锁态;`editor_replace` 直接修改 `App.editor` 与 dirty,不碰富会话。而 `toggle_lock`
  只看 `running`,不拦在途 `selection_rx`。
- **问题:** 源码布局选中一段文本按选区翻译(后台请求在途)→ 立刻 Ctrl+3 回预览并解锁编辑页(富会话建立,
  `synced_text`=旧编辑)→ 译文到达:`editor_replace` 把译文插入 `App.editor`;下一帧 `ensure_rich_session`
  发现 `synced_text != editor`,重导入整篇并 `focus_reset`,用户光标/选区/空历史状态被重置。这是「编辑页
  禁翻译」冻结期的旁路写入(期间若有真实编辑则快照不等丢弃,安全)。
- **修法:** `poll_selection` 增加编辑页/解锁条件(不满足时丢弃),或在 `toggle_lock` 对
  `selection_rx.is_some()` 禁止解锁并提示;确保编辑态无绕过模型事务的写入。补 Harness 测试:选区翻译在途→
  解锁→结果到达文档不变、会话不重置。
- **不修会怎样:** 偶发在解锁瞬间原文档被后台译文追加并重置编辑态,用户光标/选区丢失。

**11. 后台扫描在途时移除工作区，扫描结果落地会把已移除工作区树写回 `app.scanned`**
(`crates/aimio-app/src/workspace/sidebar/mod.rs:49-66,68-118`、`files/file_ops.rs:29-48`)
- **是什么:** `remove_workspace` 摘除 `app.workspaces`/`config`/`scanned` 并 `scan_epoch += 1`,但不递增
  `scan_generation`、不清 `scan_rx`;`poll_scan` 在 `scan_pending` 分支之后才比较 generation,且
  `app.scanned = trees` 无条件覆盖。
- **问题:** 大/慢工作区后台扫描期间从设置或菜单删除一个工作区 → 旧扫描完成时 generation 仍相等 →
  `app.scanned = trees` 把刚移除的工作区及所有文档重新写回;`move_targets_for`/`dir_count` 基于
  `scanned` 继续列出已移除目录,直到下一次 rescan(无操作就整会话残留)。
- **修法:** `remove_workspace` 递增 `scan_generation`(或清 `scan_rx=None`);`poll_scan` 落地前按当前
  `app.workspaces` 过滤 `trees`,generation 不匹配直接丢弃;补「扫描在途→移除→落地不入库」测试。
- **不修会怎样:** 移除工作区后本次会话仍能在移动目标/目录计数里看到它,保存配置后状态残留。

**12. 新高风险路径缺少失败即红的回归测试**
(`crates/aimio-app/src/richtext/tests.rs`、`tests_w3.rs`、`tests_w4.rs`;`crates/aimio-richtext/tests/{edit,roundtrip,structure,fuzz}.rs`)
- **是什么/问题:** 现有 41 个 richtext 规则测试 + 28 个 app Harness 测试全是单叶/顶层块/纯文本快乐路径:
  无跨列表/引用跨叶选区;无嵌套源码框/表格/代码操作;无编辑页切走后快捷键门控;无含行内对象/多段的复制
  粘贴往返;roundtrip 语料不含裸 URL/邮箱;无图片源尾部换行、表格粘贴、大代码块 span 性能用例。本轮探针
  发现的错误没有一条被现有测试拦住。
- **修法:** 修 1-11 时各补一条当前会失败的用例(重点:隐藏页 Ctrl+B 不改文档、列表/引用跨叶替换与 Ctrl+A、
  嵌套块编辑、复制含 U+FFFC 与多段粘贴、三种自动链接、表格单元格多行粘贴、图片源码连续 Enter 间距不变、
  >128 图/离屏图加载计数、大代码块耗时)。
- **不修会怎样:** 上述回归/性能问题在后续 Phase-10 迭代与重构中会反复出现。

## Nice to have

**13. 图片题注不换行/不截断，长 alt 溢出行宽**
(`crates/aimio-app/src/richtext/image.rs:101-148,379-389`)
- **是什么:** `image_geometry` 用单行 `fonts.measure` 算题注宽并只预留 `8z + line_height` 高度,
  `paint_image` 直接 `p.text` 画整段 `alt`;预览题注是 cpui 文本元素会按可用宽自动换行。
- **问题:** 400px 栏宽下 60+ 字符 alt 的独占图片,题注画到列右缘外并被裁切/压到侧栏区域,块高仍按一行
  预留,下一块与题注重叠;与预览排版不一致。
- **修法:** `image_geometry` 按 `max_w` 折行题注(复用 `wrap_styled`/`wrap_text`)并计入多行高度,或超宽
  截断加省略号;补长 alt 几何断言测试。
- **不修会怎样:** 带较长图片说明的文档编辑页题注越界,视觉对齐回归。

**14. Lean:新代码里的重复助手/未用参数/冗余分支**
(`crates/aimio-app/src/richtext/input.rs:291-296` 与 `command.rs:41-46` 重复 `with_editor`;
`crates/aimio-richtext/src/import.rs:21-26,137` 未使用 `top` 参数 + `let _ = top`;`edit.rs:366-369` 两臂
相同的 `new_kind` 匹配;`paint.rs:225-233` `paint_callouts` 未用 `_fonts`)
- **是什么/问题:** 两处完全相同签名的 `with_editor` 并存;`convert_block` 的 `top` 参数与占位语句无作用;
  `split_block` 的 `match kind` 两个分支都返回 `Paragraph`;`paint_callouts` 传入未用字体系统。
- **修法:** `input.rs` 复用 `command::with_editor`;删 `top` 参数与 `let _ = top`;`new_kind` 直接
  `BlockKind::Paragraph`;删 `_fonts` 参数。约 -12~15 行,0 依赖。
- **不修会怎样:** 小噪声持续增多,两套助手后续容易漂移。

**15. README 当前状态仍停在 Phase-1，与已验收的 Phase-10/安装版事实不符**
(`README.md:7-11`)
- **是什么/问题:** README 写「当前状态:开发中,Phase-1(UI 按原版逐页对齐)进行中」,能力清单不含翻译闭环、
  设置七页之后、安装版与 Phase-10 所见即所得编辑页;roadmap 已记 Phase-10 验收通过(2026-12-19)与安装版
  `dist/aimio-md-0.1.0-setup.exe`,访客入口明显失真(standards/01 §4 要求明显失真时修订)。
- **修法:** 更新「当前状态」段为 Phase-10 验收后的真实能力与版本线(WYSIWYG 锁/编辑、安装版 0.1.0),
  按需同步 crate README 链接;不必重写全文。
- **不修会怎样:** 新访客/协作者对项目阶段判断错误。

## 验证过没有问题的方面(摘要)

- **门禁与体量:** `cargo fmt --all -- --check`、`scripts/check-size`、`scripts/check-secrets` 通过(本地
  目录提醒与上轮相同);`aimio-richtext` 41 测全绿(往返语料字节一致、编辑/拆分/跨顶层块删除、fuzz 随机
  编辑不变量、W3 粘贴/拆分/退格、W4 表格/源码框/行内对象、W7 image_source 2 测)。
- **Phase-10 新层纯逻辑:** 表格列宽/等高与列对齐、行内 span 样式/折行/基线、光标导航与拖选、任务框一步
  撤销、IME 独立撤销步、外部修改重导入清历史、W7 行内 `<kbd>/<sub>/<sup>` 对齐断言(5 测)均有测试且本轮
  通过;`layout_inline`/`wrap_styled` 与预览同源实现本身未发现几何错误(性能问题见发现 9)。
- **上轮修复抽验:** 见文首,未发现回退。

Verdict: 仓库整体较上一轮无回退(门禁与 41 个 richtext 规则测试全绿、Q-163 修复真实落地),但 Phase-10
新编辑层有 3 个 Must fix 必须先修:编辑页切走后隐藏文档被快捷键改脏、跨叶选区(含列表/引用结尾文档的
Ctrl+A)静默失效、嵌套源码框/表格/代码操作与双表布局错误。随后修 4-12(剪贴板丢对象/段落、GFM 自动链接
重开后变链接、表格粘贴与源码尾换行损坏字节、图片加载风暴、大代码块平方级排版、选区翻译抢写编辑页、扫描
在途移除工作区残留、回归测试缺口),13-15 随批次收。
Lean: -~12~15 行, -0 依赖可能。(合并重复 `with_editor`、删 `import` 未用 `top` 参数与冗余分支。)

Not checked: `third_party/cpui/` 未重读(仍为上游 0.4.0 0 补丁快照,沿用 Q-160 验收);`preview/{html,mermaid,
math,svg,highlight}` 内部算法与渲染细节未逐行(只查了本轮相关调用点);`settings/`、`gallery/`、`translate/`
其余旧逻辑与 `aimio-config`/`aimio-update`/`aimio-translate` 未重读(只抽验 Q-163 修复点);`examples/*`、
`xtask/*`、`.ftl` 文案、docs 全文未逐字审;`cargo clippy --workspace`、完整 `cargo test --workspace`、
`examples/perf` 与实际窗口/网络盘/安装器未运行(本轮只跑 `aimio-richtext` 测试与仓库外探针)。

## 更新记录

- 2026-12-19:初稿(Phase-10 W0~W7 新代码 + 集成点审查 + Q-163 抽验 + 临时探针复现;发现清单供建 Q 行认领)。
- 2026-12-19:Q-164 修复全部 15 项并补回归测试(待所有者验收;见 roadmap Q-164 / CHANGELOG);原结论冻结不改。
- 2026-12-19:所有者验收通过，重建安装版 `dist/aimio-md-0.1.0-setup.exe`（7,075,598 字节，0.1.0 未升）。
