# 27-全仓健康审计(ponytail-audit,2026-12-21,Phase-12 与 Q-164~Q-170 之后)

- 状态:定稿
- 日期:2026-12-21
- 关联:[research/25 上一轮](25-ponytail-audit-2026-12-19.md)(15 项已由 Q-164 修复验收) · [research/26 cpui 0.4.3 调研](26-cpui-0.4.3-upgrade-evaluation.md) · [ADR-0015/0016](../adr/README.md) · [roadmap 看板](../roadmap/00-roadmap.md)(发现清单供建 Q 行认领)
- 何时读:接手下一轮修复 / 建 Q 行认领 / 复查 Phase-12 迁移后的编辑事务与排版管线时
- 方法:按 `ponytail-audit` 技能执行的一次性只读审查;**不改任何代码**。范围:当前 `main`(`07b0bd3`)全仓约 85k 行
  Rust。三路并行深审:①`aimio-markdown/src/document/` 编辑事务 28 文件约 9.8k 行逐行;②`aimio-markdown`
  的 typeset/scene/query/render + app `md_base`(缓存/绘制桥);③app 集成层(richtext/gallery/app/shell/
  editor/workspace/files/translate/preview 轮询)+ aimio-translate/config/update/i18n。另有主线自查
  (boot/single_instance/gallery/memory/ui/motion/门面/README/依赖清单)。
- 证据:本轮实地运行 `cargo test --workspace --locked --offline` 全绿(app lib 333 + 核心 lib 48 + 全部
  集成测试,含门面 `aimio-richtext/tests/` 41 个编辑规则测试);`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings` 通过;`cargo fmt --all -- --check` 通过;`bash scripts/check-size`
  通过(2 项已知本地目录提醒:briefs 68>30、tmp 113>20,与上轮相同);`bash scripts/check-secrets` 通过
  (250 文件)。Must fix 1/2/3/4 与 Should fix 5/7/8/9 由主线亲自读码复核;其余发现为深审推导(触发
  条件见各条),本轮未写仓库外探针复现;未跑 clippy 之外的完整 lint 与真实窗口/网络盘。

What this repo does(本仓做什么):Aimio-MD 是单用户 Windows 桌面 Markdown 翻译阅读/编辑器,Rust 编写,
跑在 CPU 渲染 immediate-mode `cpui` 0.4.3(快照 0 补丁)之上。Phase-12 后分层:`aimio-markdown` 总后端
(parse→semantic→render→typeset→scene→query + document 编辑事务),app 零纯逻辑只做 cpui 集成。逐段
调用免费源或 OpenAI 兼容模型翻译、块级缓存、导出 `.zh.md`。**本轮假设负载**(同前):单人单进程、个人库
几百~几千篇 `.md`、文档 ≤200KB 流畅/1MB 降级、1-8 个翻译 worker、本地文件为主但工作区可能含 SMB/网络盘;
多编辑器协同(VS Code 改同一文档)仍是真实工作流。

## 上轮(审计 25 / Q-164)修复抽验(摘要)

- 三路深审交叉确认无回退:富编辑器切走后 `focused` 残留(帧首 `blur()` + `is_editing_page()` 四重门控,
  无旁路)、跨叶选区删除(`delete_cross_leaf` 全链推演正确)、嵌套块定位(一律从顶层下钻)、GFM 自动链接
  转义(roundtrip 兜底)、表格单元格多行粘贴拒绝、源码框尾换行 `trim_trailing_eol`、选区翻译三重丢弃
  (快照全量比对/running 冻结/解锁丢弃,有专测)、扫描在途移除工作区(代际校验 + 落地过滤,有专测)、
  图片活动集淘汰与远程图预算均在位。
- Q-166~Q-170 抽验:宫格内存回收状态机与缩略图预算正确(有测试);`LayoutSpec` k=1200/c=60 数学正确
  (ζ=0.866 不变);`hover_shown/hover_commit` 全仓 grep 无残留旧式悬停缓存,reading_base 有等价 take+diff
  手写版;Q-169 宽度清缓存生效(副作用见发现 8)。
- README「当前状态」已更新至 Phase-10 事实(上轮发现 15 关闭)。

## Must fix

**1. 代码块行首(缩进前)按 Enter:原行缩进翻倍、多出空行、光标落在缩进正中**
(`crates/aimio-markdown/src/document/flow/mod.rs:123-134`、调用点 `:191-204`)
- **是什么:** Enter 在代码块内插入 `"\n" + 当前行缩进`(`code_newline_insert` 不区分光标是否已在缩进之后)。
- **问题:** 光标在行首(Home 落点,offset 在缩进之前)按 Enter → 插入的缩进与原行自带缩进落在同一物理行:
  `abc\n␣␣␣␣def` 行首回车变成 `abc\n\n␣␣␣␣␣␣␣␣def`,原行 4 空格变 8 空格,新光标落在 8 个空格中间。
  光标在缩进之后时行为正确,已有测试只覆盖行尾场景,故漏网。主线已复核代码现场。
- **修法:** `code_newline_insert` 加分支:`offset <= line_start + indent.len()`(光标在行首空白区内)时只
  插 `"\n"`。补行首回车测试。
- **不修会怎样:** 代码块里最自然的「回车换行」高频操作产生错误缩进与幻影空行,是核心交互错误。

**2. clip_text 平方级前缀测量:横向滚动长行(不折行代码块/宽表)每帧 O(n²),上轮平方级问题换址重现**
(`crates/aimio-markdown/src/typeset/scroll_clip.rs:63-84`)
- **是什么:** 横向滚动裁剪时,对每个字符调 `engine.width(font, &text[..next])` 测**整个前缀**;超出视口的
  长行每帧每行跑一次平方级循环。lexer 单行上限正是 10k 字符。
- **问题:** 主线已复核代码现场:一行 10k 字符 → 约 5×10⁷ 字符 shaping/行/帧;含 minified JSON/长代码行的
  文档在 `scroll_x>0` 时拖一下横向滚动条即数百 ms/帧,直接卡死。上轮(审计 25·9)修掉的 `layout_inline`
  平方级已随旧代码删除,但 W2 重写的 `scroll_clip` 重新引入同型问题。
- **修法:** 与 `inline_query::hit_line` 同口径:逐字符累加 `width(单字符)` 建前缀和,一次 O(n)。补 10k
  字符行 + CJK 混排的裁剪正确性与耗时上限回归(参照审计 16 给 highlight 的 pathological 测试)。
- **不修会怎样:** 含超长行的真实文档一拖横向滚动即不可用。

**3. 窗口化估算高度不回写 estimates:大图片/Mermaid 块的滚动跳变反复发生**
(`crates/aimio-markdown/src/typeset/cache.rs:225-235`(estimates 只在 miss 时插入)、`cache_estimate.rs:113-115`)
- **是什么:** 视口外图片块按固定 140z(图表封顶 640z)占位;实排后真实高度写进 `entries`,但 `estimates`
  里的占位值永不更新。
- **问题:** 主线已复核 miss-only 插入:一旦 estimates 被逐出或 `core.clear()`(宽度变化、远程图注入),
  该块再次从 140z 起步;滚动接近时瞬间实排,高度突跳,后续块整体下移——每次重宽/注入后都要重跳一次。
- **修法:** 实排写入 `entries` 时同步 `estimates.insert(key, EstimateEntry { height: laid.height, .. })`。
  补「实排后 estimates 与 entries 一致」回归。
- **不修会怎样:** 含多张大图/图表的长文档,每次改窗口宽度或图片注入后重新滚动,反复内容跳动。

**4. 全选/跨屏选区高亮每帧测量全文档所有行,先算后滤**
(`crates/aimio-markdown/src/query/mod.rs:115-186`、`crates/aimio-app/src/workspace/reading_base/overlay.rs:68-73`)
- **是什么:** `text_selection_rects` 对 start..=end 之间**所有块所有行**做两次 `measure_range`,overlay
  拿到结果后才按视口过滤;有选区时每帧调用。
- **问题:** 主线已复核:Ctrl+A 选 200KB 文档 → 每帧数千行 × 2 次测量,持续吃满帧预算;随文档大小线性恶化。
- **修法:** 视口过滤下推:`lines_between` 前先按 `top + line.top` 与视口比较,视口外行跳过测量(overlay
  已有 viewport 可传)。
- **不修会怎样:** 大文档全选/跨屏拖选时输入延迟与帧率明显劣化。

## Should fix

**5. 链接 url/title、代码语言、公式 tex 无字符校验:可写出损坏投影字节**
(`crates/aimio-markdown/src/document/edit/ops.rs:166-168,116-120`、`source.rs:310-329,225-263`、`inline.rs:454-472`)
- **是什么:** `invalid_link_text` 只校验**文本**;`set_link` 对 url 只 trim/非空,`set_code_language` 只
  trim,`set_inline_math` 只拒空/换行。
- **问题:** 主线已复核:`apply_link` 的 url 含 `\n` 时 `write_link_dest` 原样写出真实换行,`[t](http://x↵y)`
  重解析断链,`inline_roundtrips` 兜底失败后仍采用候选串;lang 含反引号破坏代码围栏闭合;tex 含裸 `$`
  破坏 `$...$` 定界。与文本侧的校验不对称。
- **修法:** 入口处 url/title 拒 `'\n'`/`'\r'`(同 invalid_link_text),lang 拒 '`',tex 拒 '$'(或序列化侧
  转义)。补三条拒绝路径测试。
- **不修会怎样:** 对话框/API 输入含换行 URL 等内容时,投影写入坏字节、重导入语义漂移。

**6. TSV 判定两处规则不同源:带标题行 + 不齐整 TSV 粘贴整段误变表格**
(`crates/aimio-markdown/src/document/paste.rs:185-213` vs `:319-342`)
- **是什么:** `is_tsv_grid`(供结构化 Markdown 判定)要求所有行列数一致;`parse_tsv_rows`(实际粘贴)只要
  有 tab 且任一行 ≥2 列即接受并补空列。
- **问题:** 输入 `# T\nA\tB\tC\n1\t2`:looks 判定返回 true → `paste_markdown` 把**三行全变表格**,标题行
  成了表头单元格;预期是标题 + 内容。两处判定应同源。
- **修法:** `parse_tsv_rows` 复用 `is_tsv_grid` 的列一致性检查(单一真源)。补组合场景测试。
- **不修会怎样:** 从 Excel 复制的带标题内容粘贴后整体变形。

**7. 保存的外部修改守卫与基线刷新是数据损失唯一防线,却没有任何测试**
(`crates/aimio-app/src/files/save.rs:54-71`)
- **是什么:** `save()` 以 mtime ≠ `loaded_mtime` 拒绝覆盖外部改动;保存成功后刷新基线。
- **问题:** 主线已复核:全仓 grep `loaded_mtime` 在 tests 目录零匹配,现有测试只覆盖另存扩展名守卫与写
  失败保 dirty。守卫被将来一次重构(如换内容哈希比对)静默打掉时无任何红灯。
- **修法:** save.rs 测试区补两个纯状态测试:(a) 基线过期时 `save()` 返回 false、dirty 保持、文件字节不变;
  (b) 保存成功后基线等于写后 mtime,连续二次 `save()` 不误报。
- **不修会怎样:** 「外部改动被无警告覆盖」这类数据损失退化只能实机偶然发现。

**8. Q-169 清缓存的副作用:拖窗口期间每次宽度变化,全部本地图片从磁盘重读重解码**
(`crates/aimio-app/src/md_base/cache.rs:350-359`、`:107-147`)
- **是什么:** Q-169 的 `reset_layout_caches` 除核心块/Math/Mermaid 外把本地图片**解码结果**也清空(远端图
  按 URL 保留)。
- **问题:** 主线已复核:拖动窗口边缘宽度逐帧变化 → 每帧可见图片全部磁盘重读 + 解码(大 PNG 数十 ms/张)
  → 拖拽期间 CPU 峰值与闪烁。内存累积(Q-169 目标)已解决,但解码是最贵的部分,不必随宽度作废。
- **修法:** 图片缓存改「保留最近一代」:reset 时把当前 map 移入 `previous`,load 两级查找命中即复用;宽度
  增大按需换代,最多两代,内存仍有界。
- **不修会怎样:** 大文档拖拽窗口明显卡顿,「1MB 降级」承诺在拖拽场景打折。

**9. 场景 Item::Image 缺 rect 级视口剔除,与 Math/Mermaid/Text 口径不一**
(`crates/aimio-markdown/src/scene/build.rs:283-317`)
- **是什么:** 其他 Item 都有 `paint_visible`/`rect_culled` 精确剔除,Image 只用块级 `hit_visible`(±240px)。
- **问题:** 主线已复核:一个高数千 px 的图片流块只要一角进入余量,块内**所有**图片(含视口外数千 px 的)
  每帧都 push `DrawOp::Image` 并声明为 absolute 元素,是否被下游裁剪取决于 cpui 实现细节。
- **修法:** Image 分支 push 前加与同类项相同的 rect 剔除(a11y/hit 保留)。
- **不修会怎样:** 大图长文档滚动时帧预算被视口外大图侵蚀。

**10. move_vertical 每次上下键全量重建行表:遍历全部实排行测量 + 排序 + 反复 filter**
(`crates/aimio-markdown/src/query/caret.rs:396-457`)
- **是什么:** 每次方向键遍历全部实排块的行,逐行 `measure_range` 构建 rows 后 `sort_by`,循环内再对 rows
  反复 `filter`。
- **问题:** 视口+800px 余量下通常几百行,单键 1-5ms;文档大量实排(全选后编辑)时线性放大,方向键出现
  可感知延迟。
- **修法:** 行 top 在正常流单调递增,从当前行二分取相邻行组,去掉全量 rows+sort;或按块缓存行 top 表。
- **不修会怎样:** 长文档编辑时方向键延迟随实排规模恶化。

**11. 每次按键约 5 次全文档 O(n) 遍历 + 2 次深拷贝;带样式段落每键双解析**
(`crates/aimio-markdown/src/document/edit/mod.rs:301`、`sync.rs:214-223`、`history/mod.rs:113,248`、`inline.rs:43-66`)
- **是什么:** 快照式历史(W1 实测定稿设计,非回归)+ `inline_roundtrips` 对任何带 bold/italic/link 的段落
  每次按键跑一次完整 markdown 解析验证,且无结果缓存。
- **问题:** 200KB 目标内可用;接近 1MB 时每键约 4-5MB 内存搬运明显卡,而大样式段落的双解析是更早出现的
  卡顿点(几十 KB 段落即有感)。
- **修法:** `inline_roundtrips` 按 `RichText` 内容哈希做块级 memo;history apply 的相等检查用代次/指针比较
  替代。属 1MB 降级路径优化项。
- **不修会怎样:** 1MB 级文档编辑每键可感知卡顿,先于其他瓶颈出现。

**12. 本轮全部新发现的高风险路径都没有失败即红的测试**
(`crates/aimio-richtext/tests/`(41 测全是既有路径)、`crates/aimio-markdown/tests/`(6 文件均不覆盖 document)、`crates/aimio-app/src/md_base/tests.rs`)
- **是什么/问题:** 发现 1/2/3/5/6 的错误路径现有测试一条都拦不住:无代码块行首回车用例;scroll_clip 无
  性能/多字节用例;无「实排后 estimates=entries」用例;无 url/lang/tex 拒绝用例;无 TSV 组合用例;fuzz
  只有 4 个固定种子×90 步,且不含非空选区 enter、`edit_table`、`apply_link`、`insert_line_break` 算子。
- **修法:** 修 1-6 时各补一条当前会失败的用例;fuzz 增加随机种子模式与上述算子。
- **不修会怎样:** 这批回归在后续迭代与重构中会反复出现。

**13. 编辑页每帧克隆最多 256KB 的 aria_value 文本**
(`crates/aimio-app/src/richtext/mod.rs:236-247`)
- **是什么:** 无障碍值每帧从 `synced_text` `to_owned()`(≤256KB,超限截 64KB)。
- **问题:** 编辑页光标闪烁保底 2fps、输入时每帧一次 0.25MB 堆分配+memcpy,大文档恒定帧预算税。
- **修法:** String 缓存进 `RichEditorState`,`synced_text` 变化时才重建(`sync_rich_to_app` 处置脏标记)。
- **不修会怎样:** 大文档编辑页帧率下探,无正确性问题。

**14. 翻译防抖镜像每帧全串比较**
(`crates/aimio-app/src/translate/mod.rs:296-297`)
- **是什么:** 每帧 `self.editor == self.source` 全量字节比较作早退。
- **问题:** 相等(常态)时也是 O(n) memcmp;1MB 文档 ≈ 每帧 0.5ms 恒定开销,随库内长文线性变差。
- **修法:** 先比 len/代次(apply_source 时记长度),不同再全比;或编辑事件后置脏标记。
- **不修会怎样:** 大文档恒定帧开销。

## Nice to have

**15. 侧栏拖动把手悬停未走 hover_shown/hover_commit(Q-168 唯一遗漏点,疑点)**
(`crates/aimio-app/src/shell/title_bar.rs:102-116`)
- **是什么/问题:** `grab.hovered() || grab.pressed()` 直接喂 `motion::hover`,而 grab 是普通 column 的
  response——正是 Q-168 定性的「hot 变化不自动补帧 + 本帧读旧值」模式;其余 6 处都已迁移。置信度中低:
  该区紧邻 resize 边缘,animate_with 目标变化后自行续帧,缺的只是第一帧。
- **修法:** 按 Q-168 同款迁移,或实机确认无问题后注释豁免理由。
- **不修会怎样:** 最坏是分隔线悬停高亮偶尔不亮。

**16. 段首 Enter 无反应;app 层 `is_ok()` 吞掉全部编辑错误类型**
(`crates/aimio-markdown/src/document/edit/mod.rs:370`(决策已由测试固化)、`crates/aimio-app/src/richtext/input.rs:323,355`)
- **是什么/问题:** 非空段落段首拆分被拒(有测试固化=决策),但引用/列表内段首回车有处理,顶层段落段首
  没有——同语义行为不一致;且 UI 层 `is_ok()` 使 `Unsupported` 与内部错误不可区分,无法降级提示。
- **修法:** 段首 Enter 支持上方插空段(与通用编辑器一致);至少 UI 层区分错误类型。
- **不修会怎样:** 「按了没反应」的观感即数据丢失类故障,用户无从理解。

**17. 切换/清空文档未清大纲消费状态(防御性)**
(`crates/aimio-app/src/workspace/document.rs:119-282`、`crates/aimio-app/src/richtext/mod.rs:200-202`)
- **是什么/问题:** `switch_to`/`clear_document` 清了 outline 主体但漏 `outline_target`/`outline_active`/
  `outline_tops`;richtext 只在 `outline_tops` 非空时覆盖。当前无触发路径,属「页面切换残留状态」这一类
  历史 bug 的备用入口。
- **修法:** 两处补清三字段;richtext 改无条件写。
- **不修会怎样:** 今天无事;将来任何延迟跳转改动会拿到上一篇文档的索引。

**18. 行内公式段落每 CJK 字符一个 Tok、逐字测量逐字分配,且无全角挤压**
(`crates/aimio-markdown/src/typeset/math_inline_source.rs:341-437`)
- **是什么/问题:** 含 `$…$` 的中文段落走 math_inline 管线,每个汉字一个 Tok(display 每字一次堆分配)+
  一次 width;折行无预览 wrap.rs 的全角挤压——同段落有无公式不仅重排成本差 3-5 倍,标点行为也不同。
- **修法:** 连续 CJK 合并为一个 Tok 整段测宽;挤压后补与预览对齐。
- **不修会怎样:** 公式混排中文长段编辑每键重排成本数倍于普通段落。

**19. 本地图片缓存以完整 data URL 字符串为键**
(`crates/aimio-app/src/md_base/cache.rs:25,117`)
- **是什么/问题:** `HashMap<(String, u32), …>` 键保留整段 data URL(几 MB base64 原样常驻),与位图并存;
  每帧查表整串比较。
- **修法:** 键改 `(u64, u32)`(对 url 哈希)或 `Rc<str>`。
- **不修会怎样:** 多张大 data 图文档常驻内存近似翻倍。

**20. Lean:死代码、双实现与每帧小浪费(合并计数,约 15 处)**
- Phase-11 补丁 API `RichDoc::edit_block`/`replace_block`(`document/export.rs:348-473`)生产零调用,仅门面
  测试引用;`shift_range` 在 export.rs 与 sync.rs 逐字节重复两份——随 ADR-0015 门面退役一并删除(注意:
  门面退役时必须先搬迁 `aimio-richtext/tests/` 5352 行测试,否则 document 失去全部外部测试)。
- 零调用项:`query::caret::caret_box`、`LaidDoc::block_rect`、`scene::Size`;`object_atom_style` 的 `label`
  参数全部调用处传参但函数体弃用;`md_base/mod.rs:5` 模块级 `#![allow(dead_code, unused_imports)]` 掩盖
  上述项,建议收窄。
- 重复分支:`paste.rs:502-506` blank_paragraph 两分支同 splice;`edit/mod.rs:396-434` 空文档建段落 12 行两份。
- 防御:`flow/mod.rs:274-276` 等 3 处 `len-2` 潜在下溢(当前不可达),统一 `len>=2` 守卫 + 抽
  `split_item_path` helper 顺带消除三份重复;「文本合并」`mutation.rs:211-240` 与 `flow/backspace.rs:164-242`
  规则不同源(当前靠约定同步),抽公共 helper 或补交叉注释 + backspace roundtrip 测试。
- 每帧小浪费:`richtext/mod.rs:329` `laid` 每帧克隆仅测试消费(改 `#[cfg(test)]` 或改注释)、`mod.rs:196-202`
  每帧 `outline_tops.clone()`、`workspace/filter.rs:53-66` 每帧两次 `ensure_visible` 全量克隆比较、
  `gallery/thumb/prefetch.rs:119` `tasks.contains` O(n²)(n≤128)、译文页常驻 400ms 空转帧(原版同口径)。
  另:`clipboard.rs:100-125` 表选区复制 Image url 不包 `<>`;`inline.rs:474-483` `write_alt` 含换行不更新
  行首状态;`scene/build.rs:220` 视口剔除余量硬编码 24/48px 不随字号缩放(当前规格无症状,字号上限放宽
  即成难排查的显示 bug)。
- 修法:按上表逐项删除/合并/加守卫;多数随门面退役批次收。
- 不修会怎样:噪声累积、双实现漂移、宽 allow 掩盖新死代码。

## 验证过没有问题的方面(摘要)

- **门禁与测试:** 全套件 `cargo test --workspace --locked --offline` 全绿(app lib 333 含 gallery/memory 2、
  thumb 15、md_base::cache 1;核心 lib 48;全部集成含门面 41 个编辑规则测试);clippy `-D warnings`、fmt、
  check-size、check-secrets 通过;无未登记的 `shortcut:` 标记,唯一 TODO(i18n locale 同步)有说明。
- **上轮修复与 Q-164~Q-170:** 见文首抽验摘要,均未回退。
- **编辑事务(代理逐行):** RichText 全部 run 操作字符边界正确;`sync.rs resync` diff 补丁各分支一致且
  失败即拒绝事务;export 各块类型序列化与 inline 侧翼退避防御网有效;History 快照/合并/redo/fuzz 不变量;
  table 行列增删 target clamp;search replace_all 倒序安全;ID 分配与 debug 不变量检查 + fuzz 双保险。
- **缓存键完整性(代理核对):** BlockCacheKey 覆盖 BlockEnv 全部 6 字段,Typography 全部由 (size, line_height)
  派生;dark/颜色/宽度进 Math/Mermaid 键,主题切换无旧色残留;HighlightCache 键与主题无关、LRU 256 正确;
  滚动条 gutter 有预留空间,宽度精确浮点键不会因滚动条出现而每帧清缓存。
- **集成层(代理核对):** 翻译 worker panic 兜底防提交器卡死(有测试);解析/扫描/探测线程 generation+
  Disconnected 自愈;缩略图预算/mtime CAS/generation 取消(有测试);保存路径 write_atomic + 坏配置
  `.json.bad` 保护(有测试);网络唯一 ureq、三层超时、更新下载 sha256+大小上限+SSRF 校验、API key 不入
  日志/错误文案;翻译层无自动重试风暴;死代码全仓 grep 无幽灵项(`Entry::Failed` 已显式标注)。

Verdict: 仓库整体健康——门禁与全部测试全绿,上轮 15 项修复无回退,Q-164~Q-170 落地真实;但 Phase-12
编辑层重写引入 4 个 Must fix 须先修:代码块行首回车缩进翻倍(1)、clip_text 平方级换址重现(2)、窗口化
估算不回写导致滚动反复跳变(3)、全选每帧全文档测量(4)。随后按 5-14 批次收(校验缺口/TSV 变形/守卫
测试/图片重解码/选区与方向键性能/每键双解析/两处每帧克隆),15-20 随门面退役与顺手批次收。

Lean: -130~160 行, -0 依赖可能。(死 API `edit_block`/`replace_block`+双 `shift_range` 约 90 行、零调用
项约 30 行、重复分支与弃用参数约 15-40 行;0 新依赖。)

Not checked: `third_party/cpui/` 内部未重读(0.4.3 快照 0 补丁,Q-170 已实机验收);`preview/{math,
mermaid,svg,md_image/decode}` 内部算法、`highlight/lexer/*` 内部(只核对缓存与病态测试)、`semantic/*`
细节、`editor/`(源码编辑器自有管线)深部、`gallery/` 动效细节(只查状态保留与槽位回收)、
`aimio-translate` 的 view/catalog/unit/key/commit/plan/free-markup/google/mock、`aimio-update` 的
proxy/install/version、`aimio-config` 的 model/legacy/proxy、`aimio-i18n/locale.rs`、`aimio-markdown
/tests/` 6 文件逐行、安装器与真实窗口/网络盘/更新通道实机流程未运行(本轮只实跑门禁与全套测试)。

## 更新记录

- 2026-12-21:初稿(Phase-12 迁移后全仓三路深审 + 门禁实跑 + Must fix 主线复核;发现清单供建 Q 行认领)。
