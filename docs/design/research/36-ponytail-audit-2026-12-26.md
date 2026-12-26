# 36-全仓健康审计(ponytail-audit,2026-12-26,Phase-22 二十轮 · Q-215/Q-216 之后)

- 状态:定稿
- 日期:2026-12-26
- 关联:[research/35 上一轮](35-ponytail-audit-2026-12-25.md) · [roadmap 看板](../roadmap/00-roadmap.md) §1/§3 · [Phase-22 设计稿](../specs/phase-22/00-media-blocks.md) · [Phase-22 方案](../plans/phase-22-editor-media-blocks.md) · Q-215(35 号修复)/ Q-216 / Phase-22 一~二十轮
- 何时读:建下一批修复 Q 行认领发现时;复查 Q-215 修复完成度与 Phase-22 媒体/链接/表格编辑现状时
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。基线 `01f9c0a`(全仓约 15.0 万行源码与测试,540 个 `.rs`);重点 = 自上轮 `193ea36` 以来 31 提交 / 173 文件(+14.4k/−2.0k):Q-215 修复(审计 35)、Phase-22 十二~二十轮(焦点环、源码卡高亮、表外操作列、HTML 表格文字与 `<br>` 映射、页边 38、多窗口链接)。三路并行深审(app 编辑与多窗口 / markdown 媒体与表格 / 后端 crates 与审计 35 逐条复核),关键发现逐行经第二读者核实。
- 证据:本轮实地运行 `cargo fmt --all -- --check` 通过、`cargo clippy --workspace --all-targets --locked --offline -- -D warnings` 通过、`cargo test --workspace --locked --offline` **1182 通过 0 失败 1 ignored**、`scripts/check-size` 通过(briefs/tmp 两条既有提醒)、`scripts/check-secrets` 通过(358 文件);源码 >600 行 0(超限者为测试/示例豁免文件)。发现均为代码审查推导(行号已核);未做运行复现、未实机操作 UI。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读编辑器,Rust 写就,跑在 CPU 渲染 immediate-mode `cpui` 之上。打开 Markdown 提供源码/分栏/预览/所见即所得编辑四态,共用 parse→semantic→typeset→scene 唯一渲染基座;逐段调用免费源或 OpenAI 兼容模型翻译并分级缓存(工作区桶 × 引擎域 × scope),可导出 `.zh.md`;另有宫格/列表文档库、分层按需目录树缓存、`aimio-core` 无头 CLI 与应用内更新。**本轮假设负载**(同前几轮):单人单进程、个人库几百~几千篇 `.md`、文档 ≤100k 字符、千级条目目录、本地文件为主但工作区可能含 SMB/UNC/映射盘;多编辑器协同改同一文档与远程图片(含 GIF)是正常输入;README 主打「内置免费源开箱即用」为主线。

## 上轮(审计 35 / Q-215)修复复查结论

20 条编号发现 + 1 条未编号 Should 中,**16 条完整落地且带回归测试**(1/2/5~13/16~20 + 未编号);4 条部分或留尾:
- ③ 幽灵节点:节点文件剪除 + 目录 mtime 校验已做,但删/移目录后 `forget_dir_cache_under` **没清 `sidebar_loaded`**(提交说明与 CONTEXT 声称已清,实际只加了 `sidebar_wants`/`pending`)→ 同名重建目录侧栏仍假空(**本轮 Must 3**)。
- ④ 外部修改失效:mtime 校验已做,但只存秒级,且 `read_dir` 失败仍返回带有效 mtime 的空节点并持久化(**本轮 Nice**)。
- ⑭ UI 帧同步 IO:三处已后台化,但慢盘首帧超时后宫格/根视图渲染空态而非骨架(**本轮 Nice**)。
- ⑮ 路径归一:`normalized_path_text` 已共享,但未统一分隔符/大小写相对路径(**本轮 Should 8**)。
- Nice 13 条中 11 条落地;`move_block_to` 补丁残留重复段(**本轮 Should 9**);每待读目录一线程未收(本轮 Nice)。

## Must fix

**1. 含 `<` + 中文的普通段落令排版 panic(输入触发崩溃)**
(`crates/aimio-markdown/src/typeset/source_scan.rs:40-44`;入口 `crates/aimio-markdown/src/typeset/layout_flow.rs:105-110`)
- **是什么:** `raw[i..i + 4].eq_ignore_ascii_case("<img")` 直接在 UTF-8 字符串上按字节索引切片;guard 的 `raw[i..].len() >= 4` 不保证 `i + 4` 是字符边界。
- **问题:** 段落写 `x < 中`(或 `<a中`/`<😀`):例如 `<` 在字节 2、`中` 占 3 字节,`i + 4` 落在汉字中间,`raw[i..i+4]` 直接 `byte index ... is not a char boundary` panic;`layout_paragraph` 对每段都调用 `markdown_image_sources`,打开/输入该段落即崩(阅读与编辑都走)。
- **修法:** 改字节域比较:`bytes.get(i..i + 4).is_some_and(|b| b.eq_ignore_ascii_case(b"<img"))`,后续 `bytes.get(i + 4)` 保持字节;补 `"x < 中"`/`"<😀"` 单测。
- **不修会怎样:** 含 `<` 比较符的中文技术文档一打开就进程崩溃。
**2. 子窗口再 Ctrl+点击本地 md:窗口 key 冲突、显示错会话、关窗可能丢未保存内容**
(`crates/aimio-app/src/doc_windows.rs:25-30,51-64,87-103`;`crates/aimio-app/src/app.rs:452,460-466,548-554,564-570`;`crates/aimio-app/src/richtext/hits.rs:98`)
- **是什么:** `DocWindows { next_id, sessions }` 每个 `App` 各有一份。子会话 C1 的 `drain` 从 0 命名 `Window::named(("doc", 0))`(与 C1 本人同键)并把孙会话 C2 插入 C1.sessions;`App::ui` 开头按 `ui.window()` 查**自己的** `doc_windows.session`,再调 `cpui::App::ui(child, ui)` 走同一 trait 方法(会再查一层)。
- **问题:** 主窗 Ctrl+点击 `a.md`→C1(键 `("doc",0)`);在 C1 里 Ctrl+点击 `b.md`:C1 生成同键的 C2 放进 C1.sessions,`open_window` 同键只置前不开新窗;下一帧根派发到 C1,C1 的 `App::ui` 开头按同键查到 C2 → 该窗口改显 C2 的文档、C1 被隐藏;关窗时根 `close_requested` 检查 C1 的 dirty(不是正在显示的 C2)→ C2 未保存内容可能无提示丢失;C1.sessions 也从不被 `retain` 回收。
- **修法:** 文档窗口/会话统一由根 `App` 的唯一注册表管理(全局唯一递增 id、子会话请求上送根 `drain`,子会话不再自建窗口与 `DocWindows`);分派命中会话后直接调子会话的内部渲染入口(勿再进带分派的 trait `ui`)。
- **不修会怎样:** 从子窗口再跳链接会串文档/关错会话,未保存编辑可丢。
**3. 审计 35·3 未修完:删目录后同名重建,侧栏 `sidebar_loaded` 仍短路(假空目录)**
(`crates/aimio-app/src/workspace/sidebar/dir_cache.rs:406-418` `forget_dir_cache_under`、`:352-356` `ensure_sidebar_dir_loaded`;`crates/aimio-app/src/workspace/sidebar/tree_change.rs:48-52`)
- **是什么:** 删/移目录只清 `dir_cache`/`dir_cache_used`/`sidebar_wants`/在途 `pending`(节点文件剪除已修),`sidebar_loaded` 与 `expanded` 未同前缀清理。
- **问题:** 侧栏展开过 `sub` → 应用内删除 `sub` → 重建同名 `sub` 并在侧栏展开:首行见 `sidebar_loaded.contains` 直接 return;父目录新列表里 `sub` 仍是 `unloaded` 占位,侧栏永久显示假空目录(重启前;`ensure_expanded_loaded` 同样跳过,仅从宫格进入该目录才顺带修正)。
- **修法:** `forget_dir_cache_under` 对同前缀 `sidebar_loaded`、`expanded` 做 retain;补「展开→删除→同名重建→展开可见内容」回归测试。
- **不修会怎样:** 审计 35 点名的删→重建场景仍复发,用户以为新目录是空的。
**4. HTML 表格单元格含实体时,光标偏移映射进 raw 实体内部,输入/退格破坏 HTML**
(`crates/aimio-markdown/src/semantic/html/tree.rs:261-277`;`crates/aimio-markdown/src/typeset/inline_spans.rs:227-241`;`crates/aimio-markdown/src/typeset/inline_query.rs:333-363`;`crates/aimio-markdown/src/query/caret.rs:126-168`)
- **是什么:** `push_text` 把 `&amp;`(raw 5 字节)解码为 `&`(展示 1 字节),`SourcePiece.len` 记展示长度、`offset` 记 raw 起点;`model_forward/backward` 与 `base_offset_for_model` 却按 `offset + 展示长度` 当模型边界。
- **问题:** `<td>&amp; b</td>` 中光标放 `b` 前按左箭头:`model_backward` 对实体 span 返回 raw offset 5(在 `&amp;` 内部)而非 4;`source_context` 把它当 raw 光标,输入 `X` 变成 `&aXmp; b`,退格删掉 `&` —— 稳定复现的 HTML 源码写坏。
- **修法:** 让 `Span`/`SourcePiece` 保留 raw 起止(或非等长片段用 `Anchor` 而非 `Consecutive`),`Consecutive` 的 end 按 raw 长度算;`source_insert` 拒绝落在实体/字符内部的光标;补实体后左移/退格/输入测试。
- **不修会怎样:** 含 `&amp;`/`&nbsp;`/数字实体的 HTML 表格文字一编辑就损坏源码。
**5. 「导出到…」的原文保护按字面 Path 相等,`../` 或大小写写法不同即可把译文覆盖写回原文**
(`crates/aimio-translate/src/export.rs:7-9`;`crates/aimio-app/src/translate/translate_export.rs:99`;路径来源 `crates/aimio-workspace/src/links.rs:200-219`)
- **是什么:** `is_source_target` 用 `document == Some(target)`;Rust `Path` 相等按组件比较,大小写敏感且不解析 `..`(实测:`C:\Docs\sub/other.md` == `C:\Docs\sub\other.md` 为 true;`C:\Docs\Doc.md` != `doc.md`;`sub\..\doc.md` != `doc.md`)。
- **问题:** 文档 `C:\Docs\sub\a.md` 有链接 `[x](../b.md)`;Ctrl+点击新窗口(或阅读页点击)打开后 `document_path = C:\Docs\sub\../b.md`;用户「导出到…」在对话框选中同一文件 `C:\Docs\b.md` → guard 判不等 → `export_now` 直接把译文写回原文,绕过「原文仅由保存写回」与未保存确认;大小写不同的链接同理。
- **修法:** `is_source_target`(与 `export_is_expected`)改统一路径判定:组件比较 + `canonicalize` 兜底(同 `same_file` 口径);补 `..`/大小写写法测试。
- **不修会怎样:** 打开过相对跳转链接的文档,导出到它自己会静默毁掉原文。
**6. Ctrl+点击本地文件链接可启动任意本地程序/脚本(路径与扩展名无限制)**
(`crates/aimio-workspace/src/links.rs:159-170`;`crates/aimio-app/src/richtext/hits.rs:99-101`;`crates/aimio-app/src/workspace/reading_base/action.rs:131-165`)
- **是什么:** `resolve_local_file` 只做 `base.join(path_part)` + `is_file()`;`LocalFile` 直接 `ShellExecuteW("open", path)`(Windows 按关联程序执行)/`open`/`xdg-open`。
- **问题:** 不可信 Markdown 写 `[文档](notes.exe)`、`[资料](\\server\share\run.bat)` 或 `[x](../../x.lnk)`:悬停气泡虽显示地址,用户按提示 Ctrl+点击即运行该程序/脚本;相对路径也可用 `..` 逃出文档目录。
- **修法:** 本地文件目标限制在文档目录(或配置范围)内(canonicalize 后校验前缀),只放行安全扩展名白名单(pdf/图片/纯文本等),可执行/脚本/快捷方式(`exe/bat/cmd/ps1/vbs/js/lnk/msi/scr`)拒绝或弹确认框;补恶意扩展名/UNC/逃逸路径测试。
- **不修会怎样:** 打开一份来源不可信的 markdown 即可被诱导执行本机代码。

## Should fix

**7. HTML 标签扫描器与语义层忽略规则不一致:图片/链接序号错位,源码卡与写回改错标签**
(`crates/aimio-markdown/src/document/image_link_html.rs:274-330`、`html_text_link.rs:22-74`;对照 `semantic/html/tree.rs:117`、`semantic/html/parse.rs:98-101`、`semantic/html/table.rs:47-75`、`semantic/html_bridge.rs:70-86,123-137`)
- **是什么:** 语义层跳过 `script/style/template/noscript/head/title` 与 `<caption>`、嵌套表内容;document 层两个扫描器只在整段 raw 上按标签文本计数(只跳注释)。
- **问题:** `<table><caption><img src="cap.png"></caption><tr><td><img src="cell.png"></td></tr></table>`:语义层只有单元格图(ordinal 0),`html_image_tag_at(raw, 0)` 却取到 caption 图 → HTML `<img>` 源码卡显示/编辑/复制错图;`<script>var s="<a href=x>"</script>` 里的假标签同样抢占文本链接 ordinal,写回可能改到 script 内。
- **修法:** document 扫描器复用同一忽略规则(至少跳过上述标签与嵌套表),或由语义层直接产出每图/每链接 raw 区间;补 caption/script/template/嵌套表测试。
- **不修会怎样:** 这类 HTML 块的源码卡与链接写回指错标签,把属性写进 script/caption。
**8. 路径归一口径仍分裂:`/` 与 `\`、大小写、`..` 不统一,同一文档译文缓存按入口分叉**
(`crates/aimio-translate/src/view.rs:249-260,287-294`;`crates/aimio-app/src/workspace/document.rs:215-220`;`crates/aimio-app/src/gallery/mod.rs:82-94`;`crates/aimio-workspace/src/path.rs:52-73,189-197`)
- **是什么:** 审计 35·15 后 `normalized_path_text` 仍只剥前缀 + `to_lowercase()`:不替换 `/`→`\`、不解析 `..`;`strip_path_prefix` 仅 ASCII 折叠;`switch_to`/`gallery::open`/`workspace_root_for` 的 `starts_with`/`strip_prefix` 大小写敏感。
- **问题:** Ctrl+点击 `[x](sub/Other.md)` 得 `C:\Docs\sub/Other.md`,与侧栏打开 `C:\Docs\sub\Other.md` 归一后分别哈希成 `c:\docs\sub/other.md` 与 `c:\docs\sub\other.md` → 同一文档两份译文缓存、互不命中(重翻 + 磁盘翻倍);小写盘符/目录写法使 `starts_with` 失配 → `active_workspace`/侧栏联动/宫格面包屑失效。
- **修法:** 归一 util 统一分隔符、剥尾分隔符、折叠 `.`/`..`、Windows Unicode 折叠;所有前缀/哈希/去重改调它(`strip_path_prefix`、`same_path`、`same_spelling`、`workspace_root_for`);补混合分隔符/大小写哈希一致测试。
- **不修会怎样:** 从链接打开与从侧栏打开同一文档重复翻译,工作区联动偶发失效。
**9. `move_block_to` 合并残留重复段:双份 clone/校验/remove-insert,原位放回还会折叠跨块选区**
(`crates/aimio-markdown/src/document/block_ops.rs:64-73`)
- **是什么:** 审计 35 Nice 新增 `if from != target_index { ... }` 段后,旧 `validate_selection + clone + remove/insert` 未删(第二次 `work = doc.clone()` 覆盖第一次结果,顺序碰巧等价,但工作做两遍)。
- **问题:** 每次拖拽/`Alt+↑↓` 深克隆整篇 `RichDoc` 两次、校验两次、remove/insert 两遍(长文档白耗);`from == target_index` 原位放回时仍执行 remove/insert,且跨块选区会因 `moved_anchor != moved_caret` 被折叠成光标——文档其实没动。
- **修法:** 删掉 64-69 或 70-73 其中一段,只留一次校验/克隆/条件移动;原位放回返回空 patches 且不改选区;补原位/相邻/跨块断言。
- **不修会怎样:** 拖拽性能莫名翻倍,原位放回破坏用户选区。
**10. 宽表横向滚动不移动表格内图片的媒体槽:图片左移了,悬停/按钮/焦点环还在原位**
(`crates/aimio-markdown/src/typeset/layout.rs:96-101`;`crates/aimio-markdown/src/typeset/scroll_clip.rs:130-200`;`crates/aimio-markdown/src/typeset/blocks_table.rs:173-199`)
- **是什么:** `scroll_clip::apply/apply_leaves/apply_lines` 只平移 `items/leaves/lines`,不处理 `out.media`(rect/chrome_rect/hit_rect/ring_rect/buttons)与 `out.chrome`。
- **问题:** 超过 `max_auto_columns` 的 HTML/GFM 宽表含 `<td><img ...></td>`,横向滚动 `scroll_x=100` 后绘制图片左移,但媒体槽坐标不动:点可见图片不命中槽/不出悬停钮,旧坐标反而命中错误图片槽;按钮/焦点环画在错位位置。
- **修法:** 在滚动裁剪切点同步平移 `ScrollRegion` 内媒体槽(同 `apply_lines` 的 y 归属判断);补宽表含图 + `scroll_x > 0` 悬停/命中测试。
- **不修会怎样:** 滚动宽表后表格图片的悬停、放大、源码卡全部错位。
**11. 表格单元格多图不换行且列宽下限只算单张图:第二张图压进邻列**
(`crates/aimio-markdown/src/typeset/blocks_table.rs:173-199`;`crates/aimio-markdown/src/typeset/images.rs:300-373`;`crates/aimio-markdown/src/typeset/table_width.rs:57-79`)
- **是什么:** 表格调用 `layout_image_row(..., wrap=false, ...)` 强制单行;`column_widths` 对单元格图片只取 `mins[col].max(单张 px)`。
- **问题:** `<td><img src=a width=60><img src=b width=60></td>`(或两枚徽标):列宽下限约 60+padding,两图 + gap 实占约 124px,第二张图、其槽与按钮直接画进右列/表外,邻列被盖、命中串列。
- **修法:** 单元格图片流允许换行(`wrap=true`)或按列宽缩排;列宽下限至少按多图合计或单行上限;补多图单元格布局与命中测试。
- **不修会怎样:** 单元格多图(徽标组)重叠错位,点击/源码卡作用到错误图。
**12. 空渲染 HTML 块(注释/空 div/纯 script)编辑页高度 0、无源码入口,内容不可见不可改**
(`crates/aimio-markdown/src/semantic/block.rs:225-234`;`crates/aimio-markdown/src/typeset/layout_flow.rs:209-219,334-335`;`crates/aimio-markdown/src/typeset/media_card.rs:214-219`)
- **是什么:** `HtmlBlock` 的 `edit_source` 只挂到 `html_blocks_to_layout` 出来的第 0 个子块;`blocks_of` 对 `<!-- c -->`/`<div></div>`/`<script>` 返回空 → 没有 `LayoutBlock`。
- **问题:** 编辑页该块高度 0、`out.media`/`out.block_source` 皆空,`finish_block_chrome` 直接返回 → 无可见内容、无块级源码按钮/可点击行,用户无法在所见即所得中看到或修改它(只能切源码布局)。
- **修法:** HTML 块级源码不依赖 `blocks.first()`(在 `normalize_group`/`LayoutGroup` 存 raw 兜底);空渲染块至少生成 1 行占位(高度/悬停/源码按钮);补注释/空 div 编辑测试。
- **不修会怎样:** 只含注释或空标签的 HTML 块在编辑页「消失」,用户以为内容丢失。
**13. `source_scan` 漏跳 HTML 注释/行内公式且未闭合 `![` 呈 O(n²):徽标源码卡张冠李戴、长段落排版卡顿**
(`crates/aimio-markdown/src/typeset/source_scan.rs:5-64,97-199`;`crates/aimio-markdown/src/typeset/layout_flow.rs:105-110`)
- **是什么:** 扫描只跳反引号代码与反斜杠,不跳 `<!-- … -->`/`$…$`;每个 `![` 都扫到匹配 `]`/段尾。
- **问题:** 段落 `<!-- <img src="old.png"> --> ![badge](u)` 或 `$![x](y)$ ![real](z)`:语义层只有 1 张真图,`markdown_image_sources` 返回 2 段,`source_cursor` 顺序配对 → 真徽标的源码卡显示/复制假片段;长段落粘贴几千个未闭合 `![` → 每次排版 O(n²)。
- **修法:** 与语义层同口径跳过注释/行内数学(或由语义层给源片段);未闭合 `![` 记录已扫上限/一次括号索引;补错位与长输入测试。
- **不修会怎样:** 徽标源码卡显示错误源码,大段落输入卡顿。
**14. 收起只读徽标/图片/表格源码卡时,光标被强制跳出当前块**
(`crates/aimio-app/src/richtext/blocks.rs:244-261,119-131,264-270`)
- **是什么:** `close_source` 只要 `caret_in_block(app, block)` 就调 `leave_media_block` 跳到下一/上一块首个可编辑位;不看源码卡是否可编辑/光标是否在卡内。
- **问题:** 光标在段落里编辑文字 → 点行内徽标源码钮展开只读卡(只读不落光标)→ 再点关闭或按 Esc:`close_source` 把光标弹出本段到下一块/上一块;表格单元格内关只读图卡同样把光标弹出表格。
- **修法:** 仅当源码卡可编辑(`source_card_editable` 为真且 `source_active`)时才 `leave_media_block`;只读卡收起保持原光标/选区。
- **不修会怎样:** 每次收起只读源码卡都打断当前编辑位置。
**15. 新建文档子窗口的读盘线程捕获 `ui_waker=None`:慢盘/大文件可停在骨架直到用户动一下**
(`crates/aimio-app/src/doc_windows.rs:87-103`;`crates/aimio-app/src/workspace/document.rs:253-258`;`crates/aimio-app/src/app_init.rs:124`)
- **是什么:** `new_document_session` 在子会话首帧前 `App::new`(ui_waker 为 None)并立即 `open_document` → `spawn_document_load` 捕获 `None`;线程完成只 `send` 不唤醒。
- **问题:** Ctrl+点击网络盘/大文件:新窗口渲染出静态骨架(无动画/无定时重绘)后无后续帧,读盘结果不回填,窗口停在骨架直到鼠标/键盘事件触发重绘。
- **修法:** `drain` 取 `ui.waker()` 赋给 `child.ui_waker` 后再 `open_document`(或推迟到子会话首帧加载)。
- **不修会怎样:** 新窗口看似卡死在加载状态。
**16. 编辑页切走后远程图片在飞任务可长期占满 8 个名额:后续远程图永远 Pending**
(`crates/aimio-app/src/richtext/mod.rs:119-129,268-293`;`crates/aimio-app/src/md_base/remote.rs:33-38,135-152,237-241`)
- **是什么:** `decodes` 只在对应 URL 被 `poll` 时收割;`blur()` 不清 `rich_editor.remote_watch`,也不清理 `RemoteImages.decodes`。
- **问题:** 编辑页一屏 8 张远程图在飞(decodes 满)→ 锁回阅读页/切分栏并滚到不含这些图的位置(或切源码视图):这些 URL 不在新宿主 watch 里、永不收割 → `inflight_full` 恒真,之后新远程图停在 Pending 占位;8 个解码结果长期滞留内存。
- **修法:** 离开宿主(blur/切布局)清 watch;`RemoteImages` 每帧收割所有已就绪 decodes 或对超过一帧未被观察的任务主动释放名额。
- **不修会怎样:** 切回阅读/编辑后远程图片大面积永久不加载。
**17. 读取失败的文档仍可解锁成空编辑会话(状态机错乱)**
(`crates/aimio-app/src/richtext/bridge.rs:50-55,120-143`;`crates/aimio-app/src/doc_windows.rs:101`)
- **是什么:** `toggle_lock` 解锁分支只拦 `Document::Loading`,不拦 `Failed`/`None`;`poll_offscreen_unlock` 在 `units_ready` 后无条件 `toggle_lock`。
- **问题:** Ctrl+点击目标读失败(权限/已删/非 UTF-8)→ `Document::Failed` + `units_ready=true` → 同帧自动解锁,`page_locked=false` 且建立空 `RichEditor` 会话(页面仍显示错误页);主窗口错误页点锁按钮同样进入空编辑态,标题栏锁图标/快捷键/编辑状态与页面不一致。
- **修法:** 解锁分支要求 `matches!(self.document, Document::Loaded { .. })`,`poll_offscreen_unlock` 同加该条件。
- **不修会怎样:** 错误页背后跑着不可见空编辑会话,状态错乱。
**18. SSE 读取把未消费缓冲重复计入 `total_read`,大响应被误判超 16MB 协议上限**
(`crates/aimio-translate/src/openai.rs:319-351`)
- **是什么:** 每行循环里 `total_read += buf.len()` 位于 `consume(pos + 1)` 之前,同一 `BufReader` 缓冲的剩余字节每读一行都被重复累加。
- **问题:** 8KB 缓冲含 N 条 `data:` 行时该缓冲被累计约 N 次(放大约 10×+);实际响应约 1.5~2MB 时 `total_read` 越过 `MAX_SSE_READ_BYTES=16MB` → 报 `Protocol("SSE stream exceeds byte limit")`,同段重试永远失败。
- **修法:** 只在 `consume` 时按实际消费字节累加(或按 `line_buf` 长度 + 换行符计);补单缓冲多行/跨缓冲大响应测试。
- **不修会怎样:** 大模型长段翻译偶发/稳定报协议超限,无法恢复。
**19. `gallery::same_path` 把两个不存在的路径判为同一路径**
(`crates/aimio-gallery/src/index.rs:433-435`)
- **是什么:** `a == b || same_spelling(a, b) || a.canonicalize().ok() == b.canonicalize().ok()`;双方 canonicalize 都失败时 `None == None` 为真。
- **问题:** 两个离线映射盘/已删除目录(如 `Z:\gone\a` 与 `Z:\gone\b`,或两个离线工作区根)被 `same_path` 判等:`entries_under_sorted` 面包屑定位到错误根、`subtree_for` 返回错误子树、`keep` 例外把无关空目录当新建目录保留、工作区条目匹配错数据。
- **修法:** 改为 `matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)` 兜底;`same_spelling` 补 `\\?\UNC\` 还原;补两缺失路径不相等测试。
- **不修会怎样:** 断连盘/已删目录的匹配出现假命中,导航与保留逻辑错乱。
**20. 宫格点击「当前已打开文档」残留 `suppress_sidebar_sync`,下一次侧栏打开不联动**
(`crates/aimio-app/src/gallery/mod.rs:378-383`;`crates/aimio-app/src/workspace/document.rs:97-105`)
- **是什么:** `activate_item` 无条件置 `suppress_sidebar_sync = true`;`open_document` 对同路径 `Loaded/Loading` 直接 return(不 `take()` 该标志)。
- **问题:** 当前文档 A 已开 → 进宫格点 A → 早退,flag 留 true → 随后从侧栏打开文档 B:`switch_to` 里 `take()` 得 true → `follow_sidebar = false`,侧栏不高亮 B / 不展开父链(直到取消对话框等入口偶然复位);审计 35 Nice 只清了取消分支。
- **修法:** `open_document` 早退分支清 `suppress_sidebar_sync = false`,或把「不联动」改为参数而非全局可变状态。
- **不修会怎样:** 宫格看回当前文档后,下一次侧栏打开行为一次性异常。

## Nice to have(未编号,列名)

- 右键行内图片的「编辑图片…」是死项:菜单出现,点击 `inline_edit::open_at` 对图片返回 false,`refocus` 又排除 `EditImage` → 无反应且画布失焦(`richtext/context_menu.rs:221,408-414,445-452,518-521`;`inline_edit.rs:99-107`)。
- 移除链接浮层后核心残留休眠 API:`document/image_link*.rs`、`html_text_link.rs` 的 context/set/remove 与 `MediaLinkEdit`/`ImageLinkEdit`/`ImageLinkAction`/`LinkEditTarget`/`Item::Link.edit` 全仓无 app 调用(仅测试),连同 i18n 键 `richtext-media-link-edit` → 决定删(约 1k 行)或接线。
- 休眠 HTML 写回 API 的正确性缺陷:`escape_attr` 不转义 `'` 且不记录引号/无引号属性值(`alt='Bob's cat'`/`alt=My Logo` 生成非法标签,`image_link_html.rs:115-193,219-251`);`decode_entities` 缺 `mdash/nbsp/…` 与语义层不同口径,只改 URL 会把 alt 的 `&mdash;` 双重转义(`:9-51` vs `semantic/html/parse.rs:336-356`);`non_raw_text_run_at` 用 `start < offset`,行内 HTML 链接文字起点匹配不到(`image_link_runs.rs:148-155`)。
- `debug_log` 门控关闭时元组仍求值 `OpenOptions::open`,每次调用创建/打开日志文件(`gallery/mod.rs:32-49`)。
- 启动 `normalize_and_save` 只规范化 `app.config`,当前会话 `app.workspaces` 仍是旧写法(相对/正斜杠旧配置首会话前缀匹配失配)(`boot.rs:303-307`;`app_init.rs:31-35`)。
- `pending_anchor` 在 `switch_to`/`clear_document` 未清:打开 `other.md#intro` 途中改开第三篇可误跳/残留(`workspace/links.rs:64,88-90`;`workspace/document.rs`)。
- 目录节点 `dir_mtime` 秒级截断(同秒改动漏检);`read_dir` 失败返回带有效 mtime 的空节点并被持久化(`dir_view.rs:108-111,261-273,363-371,428-435`)。
- 慢盘首帧 100ms 等待后宫格/根视图渲染「空」而非骨架,每次新目录再阻塞 100ms(`gallery/data.rs:97-113`;`gallery/mod.rs:131-147`;`dir_cache.rs:183,256-333`)。
- `dir_load.pending` 仅在收结果时清;后台线程 panic/挂死时该目录永不重试(`gallery_folder_summaries.inflight` 同)(`dir_cache.rs:186-219,300-333`;`folder_summary.rs:24-36,96-103`)。
- 主窗口关闭仍有子窗口时,外部打开/双击转发仍落根 App(`focus_window(MAIN)` 无效),文档静默加载到不可见会话(`app.rs:449-456`;`single_instance.rs:78-88`)。
- `button_rects` 对 < 68px 小徽标居中会向左右溢出,按钮压在邻字/邻槽(`media_card.rs:144-162`)。
- 源码卡展开/收起动画每帧重新高亮且 `source_reveal` 进缓存键 → 大源码卡动画重排整窗骨架(`media_card.rs:426-451`;`typeset/cache_window.rs:43-50`)。
- 删除 HTML raw 内 `<img>` 后 `source_media = Some(i)` 越界残留,卡消失但 `source_open` 仍指该块(`richtext/blocks.rs:81-102,210-219,271-274`)。
- 选中链接文字后右键无「移除链接」(`caret_in_link` 要求空选区)(`richtext/links.rs:79-90`;`context_menu.rs:169-174`)。
- 子窗口转场位图层 `App::paint` 只查根 App 的 `transition.paint_plans`(`app.rs:557-560`;`paint_layer.rs:9-14`)。
- 每目录/每文件夹摘要仍各起一线程(审计 35 Nice #11 未收)(`dir_cache.rs:313-326`;`folder_summary.rs:96-103`)。
- 测试缺口:`<` + 多字节 panic、HTML 表格实体后左移/退格、扫描器 caption/script、属性写回单引号/无引号、`move_block_to` 原位、子窗口二次打开/关窗、宽表横滚媒体槽、SSE 单缓冲多行等均无「破坏即红」的测试。

## 已核实无问题的重点链路(留档,供复核)

- 门禁与基线数据见「证据」;`check-size` 源码 >600 行 0(超限者为 `tests/` 与 `examples/` 豁免文件)。
- 审计 35 的 16 条完整修复逐条对照现行代码确认落地(清译文缓存分域、默认免费源域、`DirNode` v4 mtime、空文件夹 keep、域切换重读、`clear_remote` 状态机、Loading 拦截、死读盘转 Failed、草稿覆盖、窗口缓存 retain、远程 inflight=8、预取取消、三处后台化、移除工作区清 expanded、refresh 摘要合并、本地图双宿主注入等)。
- `Path` 相等语义实测(分隔符等价、大小写与 `..` 不等)后才定 Must 5;`App::ui` 多窗口分派链逐行核实(含 `cpui::runner::open` 同键仅置前)后才定 Must 2;`ModelMap`/`SourcePiece`/`base_offset_for_model` 逐函数核实后才定 Must 4。
- 排除两处误报:`aimio-editor/src/highlight.rs` 的 `old_states.first()` 在 `drain(..head)` 之后已是第 `head` 行状态,无错色;`move_block_to` 重复段的第二次 `work = doc.clone()` 覆盖前次结果,不会打乱块序(仅白做,归 Should 9)。
- `PAGE_MARGIN_X = 38` / `SCROLLBAR_OVERLAY = 14` 四页 geometry 公式与测试一致;删除 `.scrollbar_gutter` 的口径全仓统一;`chrome_overhang` 画布扩宽三处调用同源。

## Verdict / Lean / Not checked

Verdict: 门禁与 1182 条测试全绿,但测试未覆盖本轮 6 条 Must:① `<` + 中文段落直接 panic;② 子窗口嵌套跳链接串会话、关窗丢未保存;③ 审计 35·3 修复漏 `sidebar_loaded`;④ HTML 表格实体编辑写坏 raw;⑤ 导出到自身保护被 `../`/大小写别名绕过;⑥ 本地链接可启动任意程序。建议先修 1~6,再按 7~20 批量收(8/13/14/15/16 各一处小改);Nice 项按「一个函数一提」节奏随批或移交 backlog。

Lean: 约 -1,000 行、-0 依赖 可能(删除已移除链接浮层的核心休眠写回 API 与死枚举/分支、`EditImage` 死菜单、`move_block_to` 重复段;无新增依赖)。

Not checked: `aimio-app` settings/*、gallery 其余(transition/list/thumb scale)、shell/*、翻译会话窗口化(`translate/*` 除 translate_base)、`richtext` 的 slash_menu/popup_list/find 后半;`aimio-markdown` 的 `document/edit/ops`、`render/typography`、`media/math|diagram`、`semantic` 与 `typeset` 其余未改文件(多轮审计未报、本轮无改动迹象);`third_party/cpui` 其余文件(仅分派/窗口相关段);`docs/` 文档内容与 `installer/*.iss`、`scripts/` 本基线零变更未审;未实测 SMB/映射盘断连、远程 GIF、性能曲线;所有发现未做运行复现(均为静态推导,行号已核)。

## 更新记录

- 2026-12-26:初稿(基线 `01f9c0a`;审计 35 / Q-215 逐条复核 + Phase-22 十二~二十轮与多窗口/链接/HTML 表格深审;20 条编号发现:Must 6 / Should 14;另 17 条未编号 Nice;排除误报 2 处)。
- 2026-12-26:Q-217 全部编号发现 + Nice 修复落地（6 Must + 14 Should + Nice 逐项见 CHANGELOG Q-217 与方案 §17b；全量 1222 通过 0 失败 1 ignored、门禁全绿）；所有者实机验收通过，安装版已重建（0.1.0 未升）。
