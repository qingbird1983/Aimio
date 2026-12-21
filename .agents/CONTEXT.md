# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Q-171 按 research/27 修复全部 20 条（AI 自测门禁全过，待所有者验收）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送、未重建安装版（待所有者验收后构建）。
- Phase-12 核心 M0~M4 与 Q-164~Q-170 均已验收（cpui 快照 0.4.3）；research/27 全仓审计 20 条见
  [research/27](../../docs/design/research/27-ponytail-audit-2026-12-21.md)。
- **本轮 Q-171**：20 条修复 18 条（Must 4 + Should 10 + Nice 4）+ fuzz 新算子挖出并修复 3 个确定性失真：
  - Must：代码块行首回车只换行不叠缩进（`flow/mod.rs::code_newline_insert`，边界取严格 `<` 缩进末尾——审计写 `<=` 会丢缩进，已按「缩进之后行为正确」自洽修正）；`scroll_clip::clip_text` 单字符累加 O(n)（测试用测量次数计数断言，计时在优化 test profile 下不可区分）；窗口化实排回写 `estimates`（`cache.rs` 两个实排分支）；`text_selection_rects` 加 `viewport: Option<(f32,f32)>` 参数（overlay 传实际视口，`selection_rects`/测试传 None）。
  - Should：url/title 拒 `\n\r`、lang 拒 `` ` ``、tex 拒 `$`（`EditError::InvalidText`）；`parse_tsv_rows` 复用 `is_tsv_grid`（**既有 ragged 直调测试已改**：ragged 走 Unsupported 由 UI 回退纯文本粘贴——UI 真实路径 looks=false 本就不进粘贴）；save.rs 外部修改守卫 2 测试（基线过期拒绝 / 二次保存不误报）；图片解码缓存两代（`previous_images`，复用条件 `content_w >= new_px || content_w < old_px`；base_path 变化两代全清；测试用 `MediaHandle::downcast` + `Rc::ptr_eq` 证复用）；`scene::build` Image 分支 rect 剔除（a11y/hit 保留）；`move_vertical` 顺序游标（`Rows` 迭代器，行为等价靠既有测试）；`inline_roundtrips` thread_local memo（键 = RichText Hash + candidate Hash，上限 4096 清空；RichText 已 derive Hash）；`EditPlan.doc_hash` + `RichEditor.doc_hash` 哈希短路（哈希同才深比较兜冲突；undo/redo/reload 后刷新）；fuzz 新算子 21-24；aria `Arc<str>` 缓存（`rebuild_aria_value` 在 bridge 两处同步点调用）；防抖代次门控（`editor_mutated` + `debounce_rev_seen`，置位点：bridge 回写/`editor_external_change`/源码编辑 rev）。
  - Nice：⑮ title_bar 把手 hover_shown/commit；⑯ 顶层段首回车上方插空段（**改掉测试固化的旧决策**，edit.rs/structure.rs 两处测试已更新）+ enter 分支显式分类 `Unsupported`；⑰ switch_to/clear_document 清 `outline_target/active/tops`，richtext 无条件写；⑲ `local_image_key` url 哈希键；⑳ Lean（caret_box/block_rect/scene::Size 删除、`object_atom_style` label 参数删除、md_base allow 收窄 + `adapters.rs` 拆分出 625 行超限的 cache.rs、空文档建段 helper、`split_item_path`、mutation/backspace 交叉注释、clipboard `readable_dest` 包 `<>`、write_alt 行首状态、laid/outline_tops 每帧克隆消除）。
  - **fuzz 挖出 3 个确定性失真已修**：Markdown 无法表达相邻顶层列表——`outdent_item` 子列表平铺按段打包、`set_block_kind`/paste 空段替换后 `merge_adjacent_lists`（`mutation.rs` 新 helper）；回归测试 `outdent_and_convert_keep_lists_expressible`。
- 门禁证据：`cargo test --workspace --locked --offline`（865 通过 0 失败）、clippy `-D warnings`、fmt、
  check-size（2 项已知本地提醒：briefs 68 / tmp 113）、check-secrets、`cargo xtask selfcheck --shots`（9 页）全绿。

## 下一步（按优先级，注明阻塞项）

1. **所有者实机验收 Q-171**（验收合格后按授权主动构建安装版；默认不升版本号）。建议走查：代码块行首回车、大文档横向滚动、含大图长文档改窗宽后滚动、全选、TSV/带标题粘贴、拖窗口图片不闪、段首回车插空段。
2. backlog 既有项不变（属性块编辑重设计；P1 `aimio-workspace`、P2 `aimio-editor`；门面退役须先迁 `aimio-richtext/tests/` 5352 行测试）。**本轮新增两条**：roundtrip 长尾（空行 + 缩进子列表，动 parse 须先设计）；math 行内 CJK Tok 合并（审计修法与折行/一比一冲突，须先定方案）。
3. `cargo test -p aimio-richtext --test fuzz -- --ignored` 可随时跑随机种子探测器；命中即把种子填进 `fuzz_seed` 固化复现（P-053）。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一；严禁编辑器再自造渲染/排版/绘制/场景/几何。**本轮新确认**：审计修法与一比一冲突时以一比一为准（⑱ CJK Tok 合并转 backlog 的依据）。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app；app 零纯逻辑（ADR-0015/0016）。
- 不改 `third_party/cpui`、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- 内存口径：Q-166 只回收工作集；Q-169 宽度/缩放变化清宽度绑定缓存——**本轮细化**：本地图片解码保留最近一代（`previous_images`），复用条件是位图清晰度不再提升。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`（**cache.rs 拆出 adapters.rs 后通过**；超 600 行会阻断）；`bash scripts/check-secrets`；`CARGO_NET_OFFLINE=true cargo xtask selfcheck --shots`。
- 测试基线：workspace 865；fuzz 固定种子 4 条门禁内 + 时间种子 `#[ignore]` 探测器；fuzz 哨兵断言「无相邻顶层列表」每步执行。
- 注意：`EditPlan` 新增 `pub(crate) doc_hash`（唯一构造点 `finish_plan`）；外部直接改 `RichEditor.doc` 会让 `doc_hash` 过期——app 层无此路径，测试直接改 doc 的不受影响；`text_selection_rects` 签名加参（调用方 2 处已改）；`md_base::cache` 的 Host/端口适配移至 `adapters.rs`（`Host` 字段 pub(crate) 供 `run()` 构造）；本地图片缓存键是 `(url 哈希, max_px)`。
- PowerShell 5 无 `Set-Content -NoNewline`；中文文档改动用 edit/write 工具；`docs/architecture/02-app-modules.md` 为全量架构盘点，改区域职责须同步（本轮未改区域职责，仅文件内拆分）。
- 收尾后自测合格已主动 commit（英文 message、不推送）；安装版须所有者验收合格后主动执行。
