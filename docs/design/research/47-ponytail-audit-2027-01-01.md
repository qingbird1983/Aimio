# 47-全仓健康审计（ponytail-audit，2027-01-01，Phase-29 验收之后）

- 状态：定稿
- 日期：2027-01-01
- 关联：[research 45 上一轮](45-ponytail-audit-2026-12-30.md) · [Phase-29 设计稿](../specs/phase-29/00-unified-source-truth.md) · [ADR-0026](../adr/ADR-0026-source-text-single-truth.md) · [roadmap 看板](../roadmap/00-roadmap.md) · [standards/03 安全](../standards/03-security.md)
- 何时读：认领本报告发现的修复时；下一轮全仓审计时（先核对本篇 Should/Nice 收口状态）；改动 `TextDoc`、`SourceMap`、增量重解析、源码卡与共享选区前
- 方法：按 `ponytail-audit` 技能执行的只读全仓静态审查，**不改任何代码**。范围 = 12 个 crate + xtask + bin + scripts + installer + CI，重点看 Phase-29 新代码（`TextDoc` 统一文本内核、`SourceMap` 与源字节查询、增量重解析、统一块级源码卡、共享选区/标记显隐）并复核 45 之后修复。候选发现均经亲读代码行 + 全树 grep 调用方；疑点以临时探针测试实证（探针均已删除，仓库无残留）。
- 证据：本轮复跑 `cargo test --workspace --locked --no-fail-fast` = **1578 passed / 2 failed / 1 ignored**（退出码 101）；`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`scripts/check-size`、`scripts/check-secrets` 均通过（`check-size` 仅 WARN：活文档 167 > 150 软上限）。

What this repo does（本仓做什么）：单用户 Windows 桌面 Markdown 翻译阅读编辑器——打开外文 `.md`，逐段对照翻译（免费源 / OpenAI 兼容 LLM），译文不覆盖原文；CPU 渲染（cpui 0.4），无 Electron/WebView。**本轮假设负载**：单人单进程、60fps 交互、文档可达 ~1MB、几百~几千块的编辑与预览；本机文件系统与命名管道按「仅本机用户可达」对待，文档内容按不可信输入对待。

## 发现（编号连续；Must 5 / Should 6 / Nice 3）

### Must fix

**1. 分栏布局下同一键盘事件被左右两栏各处理一次：右栏预览覆盖左栏源码编辑器的全选选区与剪贴板**（`crates/aimio-app/src/editor/view/input.rs:270-280`；`crates/aimio-app/src/workspace/reading_base/overlay.rs:457-466,542-562`；失败测试 `crates/aimio-app/tests/source_editor.rs:42`）
- **What:** `Split` 布局同一帧先渲染左栏源码编辑器，再渲染右栏阅读预览；两处都读取同一份 `ui.input().keys`，右栏 `handle_selection_and_clipboard` 不检查焦点就处理 `Key::SelectAll` / `Key::Copy`。
- **Problem:** 实证（现有测试失败）：文档 `# Title\n\nbody\n` 聚焦左栏后按 Ctrl+A，左栏设选区 `0..14`，右栏同一帧用 `document_range_hit` + `reading_pos_to_source` 把共享选区改写成 `2..13`（去掉 `# ` 与末尾换行）；随后键入 `hello` 得到 `# hello\n` 而不是 `hello`。同样机制下 Ctrl+C 左栏刚写入原始 Markdown，右栏随后用 `ui.copy_text` 写入纯文本预览内容覆盖剪贴板。
- **Fix:** `handle_selection_and_clipboard` 的键盘复制/全选分支只在阅读画布持有焦点（或分栏下左栏源码编辑器未聚焦）时处理；或阅读覆盖层只消费自己 `canvas_response` 获得的按键/焦点。补分栏左栏 Ctrl+A 后键入、Ctrl+C 复制原始 Markdown 的回归测试。
- **If we skip:** 分栏是默认布局，用户全选替换会静默保留前缀/后缀并写坏文档；复制源码得到的是丢标记的预览文本。

**2. 删除/替换最后一段可编辑文本后落入 `BlockId 0`，后续键入或退格静默失败**（`crates/aimio-markdown/src/document/mutation.rs:49-57,310-341,416-439`）
- **What:** 选区覆盖某个段落全部文字时 `delete_selection_in_work` 会剪除空段落，`caret_after_removal` 在剩余文档没有可编辑叶时返回哨兵 `DocPos::start()`（`block: 0`）。
- **Problem:** 实证（核心探针）：`Hello\n\n---\n`（或结尾是 HTML 块 / 图片块的文档）中选中 `Hello` 后键入 `X` 或退格，`insert_text_in_work`/`finish_plan` 校验返回 `Err(InvalidPosition("unknown top-level block id 0"))`，UI 吞掉错误，文档毫无变化；`A\n\nB\n\n---\n` 全选后键入同样失败。用户无法删除/替换最后一个可编辑段落。
- **Fix:** 当剪除后 `work.blocks` 非空但已无可编辑叶时，不要剪掉最后一个空段落（保留编辑锚点）；或让 `caret_after_removal`/`insert_text_in_work` 在无叶时创建/复用空段落并返回合法位置。补「段落 + 分隔线/HTML/图片」的选区删除与键入测试。
- **If we skip:** 常见含分隔线/HTML/图片结尾的文档在编辑页删不掉最后一段，用户以为键盘失灵。

**3. 增量重解析对代码块删除闭合围栏与整篇解析不一致：CodeBlock 未吞并后续块**（`crates/aimio-markdown/src/document/reparse.rs:41-70,111-154`）
- **What:** `plan_reparse` 允许代码块内的任意编辑走局部重解析；`try_reparse_block` 只校验局部 `import(local_text)` 是 1 个同语言 CodeBlock 且 source 覆盖局部全文。
- **Problem:** 实证（核心探针）：源 ```` ```rust\nfn a() {}\n```\n\nAfter paragraph\n ````，只删除闭合围栏三个字符 `` ``` ``（`18..21`，落在块 source `0..21` 内）：`plan.full=false` 走局部路径，得到 2 个块（CodeBlock `fn a() {}` + Paragraph `After paragraph`）；而整篇 `import` 得到 1 个 CodeBlock 把 `After paragraph` 吞进代码块（围栏未闭合）。派生 `RichDoc` 与真实 Markdown 结构分叉，随后光标/源码映射/渲染都按错误结构工作。
- **Fix:** 局部重解析仅允许不触碰代码块首/末围栏行的编辑；或在 `try_reparse_block` 校验局部文本以完整围栏闭合（未闭围栏直接回退 `reparse_document`）。补删除闭合围栏的对拍测试。
- **If we skip:** 在编辑页/源码卡删掉代码块尾行围栏后，派生模型与源码不一致，后续编辑与预览结构错乱。

**4. 跨块选区落入 HTML/源码型块时，键入/退格只替换该块，选区其余部分被忽略**（`crates/aimio-app/src/richtext/input_source.rs:56-72`；`crates/aimio-app/src/richtext/input/keys.rs:258-262,291`）
- **What:** `active_target` 在模型光标位于 `HtmlBlock`/`Image`/`Frontmatter`/`Raw`/`Definition` 块时，把 `app.text.selection()` 用 `clamp_selection` 钳到该块 source 区间并优先接管输入；不检查选区是否跨越多个块。
- **Problem:** 实证（应用探针）：文档 `Intro paragraph\n\n<table>\n  <tr><td>Alpha cell</td></tr>\n</table>\n\nTail\n`，模型选区从第 1 段起点到 HTML 表格 `Alpha` 之后，键入 `X` 后结果为 `Intro paragraph\n\nX cell</td></tr>...`——第 1 段选区完全没被替换，只改了 HTML 块前缀。正常语义应是整段选区替换为 `X`。
- **Fix:** `active_target` 仅在选区完全落在该块 `source` 区间内（或空光标在块内）时接管；跨块选区回退到模型事务（`can_edit_selection`/planner）。补跨块拖选到 HTML 表格后键入/退格的测试。
- **If we skip:** 用户跨段落到 HTML 表格拖选后输入会悄悄保留前文、只破坏表格块，结果不可预期。

**5. 编辑页每键全量重解析：`EditPlanner::apply` 每次编辑 `refresh` 整篇 `import` + `diff_bounds`（长文档键入卡顿）**（`crates/aimio-markdown/src/document/planner/mod.rs:75-105`；`crates/aimio-markdown/src/document/source_map/remap.rs:11-18`）
- **What:** 富编辑每次产生变更计划时先 `doc.clone()` 得到 `doc_after`，再调用 `source_map::refresh(&mut doc_after)`——它内部 `import(&doc.source)` 重新 `Document::parse` 并重建整篇文档与映射；随后 `diff_bounds` 对前后全文各扫一遍。
- **Problem:** 实证（核心探针，test 构建 opt-level 1）：2000 块 / 188KB 文档每次 `type_text("x")` 平均 **108.5ms**；4000 块 / 378KB 仅 `import` 就 252ms。编辑页在 UI 线程逐键执行，1MB 长文档会到秒级；Phase-29 M3 已新增 `plan_reparse`/`reparse_blocks` 局部路径，但规划器热路径没有用上。
- **Fix:** 从 `EditPlan` 的变更范围用 `splice_incremental`/`plan_reparse` 增量更新 `SourceMap`（或让规划结果直接带最小 `TextEdit` 与映射补丁），不再整篇 `refresh`；`diff_bounds` 也由计划已知的编辑区间替代。补长文档连续键入耗时回归测试/基准。
- **If we skip:** 长文档在所见即所得编辑页基本无法流畅输入，违背「~1MB 文档 / 60fps」的负载假设。

### Should fix

**6. 第二个失败测试：`typeset_flow` 仍断言展开只失效 2 块，与新按块 `expanded` 缓存键矛盾**（`crates/aimio-markdown/tests/typeset_flow.rs:109-112`；`crates/aimio-markdown/src/typeset/cache.rs:388-392`；`cache_support.rs:36-42`）
- **What:** Phase-29 把 `expanded: bool` 放入 `BlockCacheKey`/`EstimateKey`，`view_hash` 不再哈希 `SourceDisplay.expanded`，展开/收起只应失效该块。
- **Problem:** 测试 `source_display_and_transient_participate_in_layout_cache_key` 展开标题后断言 `last_misses == 2`，实际为 1（标题块 miss、正文块 hit）；这是工作区第二个确定性失败，CI 红。测试语义过期，不是缓存实现错（设计稿/CONTEXT 明确按块失效）。
- **Fix:** 更新断言为 `last_misses == 1`、`last_hits == 1`，并保留再次同 display 命中 2 块的断言；或若决定改回全量失效则改缓存并同步设计。
- **If we skip:** 测试套件保持红灯，门禁无法作为交付证据。

**7. `SourceMap` 对转义反斜杠 `\\` 映射错位：起始匹配抢在转义分支之前**（`crates/aimio-markdown/src/document/source_map.rs:118-164`）
- **What:** `record_text` 先判断 `raw[ri..].starts_with(ch)`；当显示字符本身是 `\` 时，它匹配到 `\\` 的第一个反斜杠，只消耗 1 个源码字节，后续 `b` 又被当作 `\b` 的转义分支。
- **Problem:** 实证（核心探针）：Markdown `a\\b`（4 字节）显示 `a\b`（3 字节）；`to_source(显示 offset 2，即 b 前)` 返回源码 2（应为 3），`from_source(3)` 返回显示 3（应为 2）。分栏里源码页选中原始字节 `0..3`（`a\\`）时预览高亮会多包住 `b`；依赖源字节的选区/标记区间同样错位。
- **Fix:** 把反斜杠转义判断放到直接字符匹配之前（`raw` 以 `\` 开头且下一字符等于 `ch` 时走转义分支，`\\` 自然覆盖），或单独处理 `\\`。补转义反斜杠的 `to_source`/`from_source` 往返测试。
- **If we skip:** 含字面反斜杠（转义路径/公式外文本）的文档在源码—预览选区与标记定位上持续错一字节。

**8. 代码块 `record_embedded` 用 `raw.find(value)` 命中围栏行：内容与语言名相同时映射到围栏头部**（`crates/aimio-markdown/src/document/source_map.rs:196-219`）
- **What:** 对代码块显示文本 `value`，`record_embedded` 在整个 `doc.slice(node)`（含首行围栏 ```lang）里找首次出现位置。
- **Problem:** 实证（核心探针）：```` ```rust\nrust\n```\n ```` 的代码内容 `rust` 首次出现在围栏语言名处，映射为源码 `3..7`（应为内容 `8..12`）；```` ```md\nmd\n``` ```` 同样映射到 `3..5`（应为 `6..8`）。源码页/分栏/标记定位在代码块内容恰含语言名或围栏片段时错位。
- **Fix:** `record_embedded`（至少 Code 块）从首行围栏之后开始查找（依据 `node.range()` / AST 内容起始）；或传入代码块内容偏移。补「语言名重复在首行」的映射测试。
- **If we skip:** 代码块源字节选区与预览定位在特定内容下偏移到围栏，复制/定位不一致。

**9. `SourceMap` 构建与查询均为线性扫描：导入 O(N²)、每次 `to_source` O(叶数)**（`crates/aimio-markdown/src/document/source_map.rs:57-73,371-375`）
- **What:** `SourceMapBuilder::entry_mut` 每个文本节点都线性扫 `leaves` 找 `(block, cell)`；`SourceMap::leaf_entry` 每次 `to_source`/`from_source` 也线性扫全部叶。
- **Problem:** 实测导入 500/1000/2000/4000 块文档耗时 22/46/102/252ms（超线性）；且每次鼠标命中/选区换算都要按叶数线性扫描。这段成本叠加在每次 `import`（包括发现 5 的每键 `refresh`）上。
- **Fix:** 构建期用 `HashMap<(BlockId, Option<u32>), usize>` 索引叶子；查询期按 `top` 分组/按 source 排序二分，或要求上层一次查询批量给出候选叶。补规模基准。
- **If we skip:** 长文档打开、缩略/翻译解析、编辑键入都随块数二次增长，成为卡顿根源之一。

**10. 源码编辑防抖重解析替换活文档时不保留块 id：展开的源码卡会跳到别的块**（`crates/aimio-app/src/richtext/bridge.rs:73-99,102-109`；`crates/aimio-app/src/translate/mod.rs:179-193`）
- **What:** 分栏/源码页编辑 200ms 后后台解析落地 `install_parsed_rich`，文档源不同则 `install_live_rich` 用全新 `import()` 的 `RichDoc` 替换（块 id 从 1 重新编号）；`display.retain_blocks` 只检查 id 是否仍存在。
- **Problem:** 具体场景：分栏打开 `A\n\nB\n`，展开 B（id 2）源码卡；在左栏源码顶部插入 `New\n\n`；解析落地后新文档块 id 为 New=1、A=2、B=3，`display.expanded` 仍为 `Some(2)` 且块 2 存在 → 右栏源码卡从 B 跳到 A。另一类块 id 键控状态（折叠/展开/固定等）也可能指向错误块。
- **Fix:** 用 `reparse_preserving_ids` 或按内容/位置映射旧块 id 后再替换活文档；或在 id 空间替换时清掉 `display`/块 id 键控状态。补分栏源码编辑后展开目标保持/不误指的测试。
- **If we skip:** 分栏/源码编辑后右侧展开层与交互状态漂移到其它块。

**11. 批量源码编辑的固定标记平移用旧坐标顺序调用：后段 pin 不被删除/错位**（`crates/aimio-app/src/editor/mod.rs:61-78`；调用 `crates/aimio-app/src/editor/find_replace.rs:58-77`）
- **What:** `editor_replace_batch` 把一组基于旧文本的替换范围排序后，逐个调用 `display.shift_edits(range, inserted)`；第一次调用后，后续范围的坐标已因前面编辑的 delta 偏移，却仍拿旧范围去比较 pin。
- **Problem:** 具体场景：全量替换删除两个匹配 `10..11` 与 `20..21`（delta=-1），pin 在 `20..21`。第一次移 `10..11` 把 pin 变成 `19..20`；第二次用旧范围 `20..21` 判断 `pin.end <= 20` 成立而保留，得到 `19..20`（应随第二个匹配被丢弃）；多行 Tab 缩进同理可能重复平移。
- **Fix:** 一次遍历按原始范围升序、使用累计 delta 计算新 pin 位置（或对每个 pin 求命中/平移后的最终位置），不要把多次 `shift_edits` 串行叠在旧坐标上；补 replace_all/多行缩进 pin 测试。
- **If we skip:** 源码页批量替换/缩进后固定标记漂移到无关文本或残留在被替换内容位置（纯显示状态错误）。

### Nice to have

**12. 死文件：`planner/session.rs` 与 `planner/store.rs` 是 `phase11.rs` 的逐字节重复副本且未被模块树引用**（`crates/aimio-markdown/src/document/planner/{session,store,phase11}.rs`）
- **What:** 三份文件内容完全相同（各 402 行），`planner/mod.rs` 只有 `mod phase11;`，`session.rs`/`store.rs` 没有任何 `mod`/`#[path]` 引用。
- **Problem:** 它们是 `d54d0de` 重构时留下的两份死拷贝，占仓库 804 行且会误导读者以为有三个实现。
- **Fix:** 直接删除 `planner/session.rs` 与 `planner/store.rs`。
- **If we skip:** 死代码按目录体量长期膨胀，后续改规划规则可能误改副本。

**13. `aimio-editor::model` 的旧 `EditorState` 历史/选区/替换接口生产零调用（仅自测覆盖）**（`crates/aimio-editor/src/model.rs:135-232,297-410,448-540`）
- **What:** Phase-29 把源码文本编辑/撤销统一到 `TextDoc`，app 只用 `EditorState` 的高亮、布局缓存与 `focused/readonly/...` 字段；`History`、`EditGroup`、`apply`、`record/replace/replace_group/undo/redo/can_undo/can_redo/select/invalidate/indent/outdent`、`Cursor` 仅被 `model_tests.rs` 触达。
- **Problem:** 约 300 行旧实现与测试维护两套撤销/选区语义（旧 `Cursor` 与 `TextDoc::selection` 并存），但生产路径已不使用。
- **Fix:** 删除未用接口与对应旧测试（保留仍被 `find::replacement_edits` 用于的 `TextPatch`、`LineIndex`、`Join`、`clamp_pos` 等）；若个别测试仍要锁旧 CRLF/行范围行为，迁到 `TextDoc`/`LineIndex` 测试。
- **If we skip:** 两套编辑器模型持续漂移，后续维护要同时理解/修两处。

**14. 重复实现：`retain_expanded_block` 在 `blocks.rs` 与 `bridge.rs` 各有一份**（`crates/aimio-app/src/richtext/blocks.rs:56-68`；`crates/aimio-app/src/richtext/bridge.rs:102-109`）
- **What:** 两个函数同样按 `editor.doc.find_block(id).is_some()` 清理失效的 `display.expanded`。
- **Problem:** 修改失效判定（如结合 id 映射修复发现 10）必须同时改两处，容易漏改。
- **Fix:** 保留 `bridge.rs` 的 `App` 方法（或抽到 `RichEditorState`/`blocks` 一处），另一处删除并复用。
- **If we skip:** 小规模重复，但正好处在发现 10 要改的路径上。

## 缺测试汇总（修复对应发现时一并补）

分栏左栏 Ctrl+A/复制（#1）；段落 + 分隔线/HTML/图片的选区删除与键入（#2）；删除代码块闭合围栏的增量/全量对拍（#3）；跨段落到 HTML 表格选区后键入/退格（#4）；长文档连续键入耗时/预算（#5）；`typeset_flow` 展开缓存 miss/hit 断言（#6）；转义反斜杠与代码块围栏重复内容的 `SourceMap` 往返（#7/#8）；`SourceMap` 规模基准（#9）；分栏源码编辑后展开块身份保持（#10）；replace_all/多行缩进后的 pin 平移（#11）。

## 查过、无问题（负结论，防下轮重复劳动）

- **门禁与守卫**：`fmt`、`clippy -D warnings`、`check-size`、`check-secrets` 全过；核心/应用结构守卫（`dependency_guard`、`structure_guard`、`phase29_guard`）全绿；`block id 0`、分栏复制等失败均在测试/探针中复现，非环境噪声。
- **45 审计修复主干**：`write_escaped ^`、`split_dialect` 线性候选、长文档全选、`<br>`/callout 投影、CLI output=input、CRLF 编辑器行尾、配置 BOM/缺 version、原子写长文件名等修复仍在位（本轮测试通过）。
- **TextDoc 撤销/重做**：顺序补丁层逆序 undo、正序 redo 与分组合并语义检查一致；`apply_batch` 多补丁逆序写入/正序回滚正确；`invalidate/reset` 清历史。
- **统一源码卡编辑主干**：`source_focus` 全程经 `TextDoc::apply` + `reparse_preserving_ids`/`reparse_blocks`，块身份/展开态基本保持；源码卡命中排除 padding、IME 预编辑不写历史，测试通过。
- **标记显隐**：`marker_reveal_ranges` 的源区间映射与 `MarkerTransient`/`marker_pins` 缓存失效接线有测试覆盖，行内 bold/italic/delete/highlight/sub/sup/code/link 与块前缀 reveal 无新发现。
- **45 负结论仍成立**：单实例命名管道延迟写、junction 扫描、原子写主链、删除/移动误删面、翻译缓存/SSE 上限与 API key 处理未重开。

## 结论

- **Verdict:** 基础工程纪律仍健康（格式/lint/体量/密钥扫描/守卫全过、TextDoc 主干清晰），但**当前 HEAD 测试套件红（2 项确定性失败）**，且 Phase-29 新核心路径有 **5 条 Must 必须先修**：分栏左栏键盘事件被右栏覆盖、删除最后可编辑段落报 `block id 0`、代码围栏缺失时增量重解析与全量分叉、跨块选区落入 HTML 块只改该块、编辑页每键整篇重解析（2000 块/188KB 实测约 108ms/键）。建议先修 Must 1~5 并把 `typeset_flow` 断言更新（#6）恢复门禁，再按域收 Should #7~#11 与 Lean #12~#14。
- **Lean:** -约 1,120 行可能（804 行死规划文件 + 约 300 行旧 `EditorState` 历史/选区接口 + 约 15 行重复函数）；-0 依赖。
- **Not checked:** `third_party/cpui` 快照内部；`aimio-markdown` 的 `render/highlight` 词法、`diagram` 布局细节、`semantic/footnote.rs`；翻译 provider/投影/缓存全量；实机 UI 目测与 `cargo xtask bench`（本轮仅离屏单测与临时探针）；依赖漏洞公告扫描。

## 更新记录

- 2027-01-01：初稿（全仓健康审计，Phase-29 验收之后；5 Must / 6 Should / 3 Nice；含 2 个失败测试与 6 条临时探针实证，探针已删除）。
- 2027-01-01：Q-252 修复全部 14 条发现（Must #1~#5、Should #6~#11、Nice #12~#14）并补齐对应回归测试与规模基准；全量 workspace 测试、fmt、clippy、check-size、check-secrets 通过（见 CHANGELOG Q-252）。
