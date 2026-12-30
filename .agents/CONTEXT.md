# 会话交接接口

- 更新：2026-12-30 · 会话主题：**Q-241 验收通过（六项 + `<u>` 闭合修复），安装版 0.1.3 已重建** · 分支 `main`
- 下一轮首项：**待所有者指定下一项**——Q-241 全部验收通过、安装版已重建 `dist\aimio-0.1.3-setup.exe`。

## 当前状态（以 roadmap / CHANGELOG 为准）

- 治理：T2（标准），模板版本 v2.1；版本 **0.1.3（已发布）**；仓库 `qingbird1983/Aimio`（public）。
- **Q-241 验收通过（2026-12-30）**：六项 + 行内 HTML `<u>`/`<ins>` 下划线溢出修复（`semantic/inline_build.rs::close_html_tag` 缺 `u`/`ins` 配对臂，落入颜色帧通配查不到帧，`</u>` 不关帧；补 `underline` 帧配对，`typeset_flow` 守护改 `<u>下划线</u> 后续文本` 并断言后续文本无下划线）。全量 `cargo test --workspace` 1441 passed / 0 failed / 1 ignored；安装版重建 `dist\aimio-0.1.3-setup.exe` 8,555,773 B（0.1.3 未升；仅本地，未推送）。
- **Q-241 六项已实现（2026-12-30，测试目标全绿）**：
  - **D1 复选框缩进**：`blocks_table.rs` 任务复选框改与其他标记同锚（`text_x - marker_offset`，旧 `text_x - indent` 恒等层起点）；hit 区宽同步 `marker_offset`。
  - **D2 定义两态零高**：`layout.rs LayoutFamily::Definition { .. } => 0.0`（GitHub 口径；两态块表同构保 ADR-0023）；HTML/纯文本派生出口跳过；`editable_pos` 与 `edit_source_block` 事务模型级保留。**取舍待所有者表态**：所见即所得页内无定义维护入口（恢复方案 = Frontmatter 式折叠摘要行，现成模式）；phase23_guard / w4_content / phase20_m2（核心+app）/ 尾随空格 / cli 样例旧断言随新口径更新。
  - **D3 注释隐藏**：渲染层本就零高（tokenizer 跳过），本批补守护测试；HTML/纯文本出口跳过纯注释块（`trim_start().starts_with("<!--")`）。
  - **D4 `<u>`/`<ins>` 下划线**：`TextStyle.underline` 双路径（行内 `inline_build` Format 帧 + 块级 `tree.rs` Piece，`push_text` 合并条件加 underline）；L3 `Span.underline` 画线（基线下 descent×0.4，链接同口径）。**下划线唯一入口 `<u>`/`<ins>`；上下标两路不带下划线**（所有者确认口径，守护测试锁定）。
  - **F1 上下标方言**：解析层 `gfm_strikethrough_single_tilde = false`（`~~` 双波浪仍删除线）；`parse/node.rs split_dialect`：`~x~`→`NodeKind::Subscript`、`^x^`→`Superscript`（照 `==高亮==` flatten/配对骨架；同行内/非空/首尾非空白/未转义；Sup 内容避开 `[^…]`；含转义定界符的 Text 段保守不拆——`is_splittable_text` 的 value≠slice 保护）。`Marks`/`TextStyle` 加 sub/sup；export 序列化 `~x~`/`^x^`（roundtrip 失败自动退 `<sub>/<sup>`）；L3 复用既有 sub/sup（0.72 字号+基线偏移）。
  - **F2 CJK 定界符方言**：`split_dialect` 补判 `*…*`/`**…**`——内容含 CJK 且首或尾紧贴 CJK 标点（`is_cjk_punct` 集合：CJK 符号区/全角标点段/引号/破折省略号/间隔号）时产出 Strong/Emphasis；方言不嵌套、内容含 `*` 拒配、纯英文不补判；`**《女人啊》**MV` 与 `:*"…"*测试` 两案例全过。
- **待所有者裁决（Q-241 遗留）**：`![[...]]` Obsidian 嵌入（跨 workspace 资源解析）、`<details>/<summary>` 折叠交互（容器 HTML）——量级大单列。
- **待所有者裁决（backlog §3.1 ⏳ 未动）**：笔记方言批 B2~B8 剩余范围（WikiLink/`[TOC]`/定义列表等——B 批上下标已随 F1 落地）。

## 关键实现事实（下一轮排查/续作用）

- **split_dialect 骨架**：`parse/node.rs`——`flatten_dialect_atoms`（扫描 `*`/`~`/`^`，`~~` 双波浪跳过字面并入文本段）→ `split_dialect_children`（find-next 配对，同 Highlight 现行模型）→ `dialect_pair_ok`（marker 特定校验）。Delim 带长度（Bold 2 / 其余 1）；`plain_dialect_atoms` 字面化中间 Delim。**调用点在 `split_highlights` 之后**（`==` 已消化，dialect 不扫 `=`）。
- **TextStyle 现有槽位**：bold/italic/delete/highlight/sub/sup/underline + color(Option<u32>)；构造点 8 处（html_bridge / inline_atoms style_from_marks / inline_build 帧与 combine_styles / inline_flat combine）。sub/sup 双路合流在 `inline_flat.rs styled`（`ctx.sub || style.sub`）与 `inline_spans.rs` 两处 atom_style（`(atom.sub || atom.style.sub) && !(…)`）。
- **D2 定义零高的影响面**：块 text 为空（0 item）→ 按 `block.text.contains("[ref]")` find 会失败，用块索引断言；`layout_editable_source` 仅剩 Frontmatter 在用。
- **A1 遍历纪律**：凡在 from_mdast **之前**递归 mdast 树的后处理一律显式栈；`split_dialect` 在 from_mdast **之后**（自有 Node 层），沿用 split_highlights 的递归（自有树深已被 MAX_TREE_DEPTH 钳制）。
- **判定口径**：CLI `export --to html` 与 text 出口已同步 D2/D3 跳过；scene/layout 仍 summary（细粒度走专项单测）。
- 既有速查：`cargo test` temp PermissionDenied 时 TEMP/TMP 指仓库内 `target-scratch`——**注意 `aimio-workspace` path 测试对 TEMP 路径形态敏感**（target-scratch 会拼出 `c:/E:/...` 失败，系统 TEMP 正常）；**不要**自动启动 Aimio GUI 或桌面 bat；Bash heredoc 反斜杠坑；并发跑两次 `cargo test --workspace` 会互踩（gallery/sidebar/history flaky，单跑均过）。

## 自验（2026-12-30，Q-241 实现轮）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings` 通过。
- 全量 `cargo test --workspace` 目标全绿 / 0 failed（唯一失败项 path 测试为 TEMP 环境形态所致，系统 TEMP 通过；gallery/sidebar/history 单跑均过）。新增约 12 测试：D1 嵌套步进、D2/D3/D4 专项、方言 parse 4 个、roundtrip、CJK 补判/不误伤、转义保守、上下标无下划线守护。
- `aimio-core` 无头复测七项全过：D2 定义隐藏、T5 CJK 加粗/斜体（列表+段落）、T6 下标/上标、T6 双波浪删除线保留、D3 注释隐藏（HTML+text 出口）。
- `tmp/q241-probe/` 复测片段已清理（提交前删）。

## 风险 / 待留意

- **D2 维护入口取舍**：所有者若要求恢复定义维护，走 Frontmatter 式摘要行（24z 折叠行+展开源码卡，两态几何一致）；若接受纯源码维护，现状即终态。
- **方言等价矩阵**：`split_dialect` 是全局行为（所有 Text 段扫描），等价基线（1440 写法测试）本轮全绿未破坏；后续方言扩展（WikiLink 等）继续走同一骨架。
- **上下标误伤面**：`~x~` 方言与 Obsidian 同款语义（单波浪即下标）——已有文档中单波浪删除线写法（若存在）会变下标；双波浪不受影响。
- **CJK 定界符方言误伤面**：内容含 CJK 且首尾贴 CJK 标点才触发，纯 ASCII 不受影响；嵌套方言不支持（内容中的标记字面化）。
- **`![[...]]` 嵌入设计前置**：若裁决要做，先看 workspace 层资源解析（`resolve_local_file`）与 media 引擎接线，图片 `![[file|300]]` 宽度语法需对照 Obsidian。
- IPC overlapped 重写验收关注点、LayoutCache 失效接语言/主题切换点、本机完整性标签坑（`icacls` 排查）、发布链路代理 7897、cpui 快照补丁 13 文件（按 `third_party/cpui/AIMIO-MD-SNAPSHOT.md` 重放）、安装版构建后清理 `target/`——均为长期有效注意事项。
