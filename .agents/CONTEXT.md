# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**Q-172 修复编辑页两个 bug（待验收）+ 提出 Phase-13 规划草稿** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4d 与 Q-164~Q-171 均已验收（cpui 快照 0.4.3）。
- **Q-172（修复完成，待所有者实机验收）**：两个编辑页基础问题
  - IME 预编辑占位：`richtext::render` 聚焦且有 `ui.input().preedit` 时克隆 `RichEditor` 临时插入组合文本
    （`EditKind::Ime`、同步 `pending_marks`，不写真实文档/历史/投影）交给基座排版，后文与折行随预编辑让位；
    `overlay::paint_caret` 不再自绘预编辑文字，只画下划线与 `ime_caret`。
  - 阅读↔编辑滚动保持：核心 `query::scroll_anchor`/`query::scroll_offset_for`（块 id + 块内偏移）；
    `ReadingBase`/`RichEditorState` 各存锚点，`toggle_lock`/`set_layout` 双向传锚点并在目标页首帧换算偏移；
    删除首次进编辑页的 `scroll_reset` 归零；`preview_scroll_reset` 恢复到 `preview_scroll` 而非固定 0。
  - 回归：`richtext::tests::regressions` 2 条（拆到 `tests_regressions.rs`，`tests.rs` 493 行）；
    新经验 [P-054](pitfalls/P-054-editor-preedit-and-mode-scroll-anchor.md)。
  - 门禁：`cargo test --workspace --locked --offline`（867 通过；app lib 338 / richtext 8）、clippy `-D warnings`、
    fmt、check-size、check-secrets、`cargo xtask selfcheck --shots` 全绿；尚未提交/构建安装版（待验收后按授权）。
- **下一轮规划草稿**：[Phase-13 编辑页体验回归](docs/design/plans/phase-13-editor-experience-restore.md)
  ——推荐在统一基座上恢复 M4d 移除的编辑能力：M1 行内写作闭环（查找/替换、链接/行内对象浮层、选区工具栏/
  右键/斜杠、显示 Markdown 标记开关）先行；M2 属性块编辑重设计（先设计稿，代码块→表格→容器/源块→图片）；
  M3 细节/回归；M4 收口。P1 `aimio-workspace`/P2 `aimio-editor` 后端域下沉排 Phase-13 之后。**待所有者定稿**。

## 下一步（按优先级，注明阻塞项）

1. **所有者验收 Q-172**：实机试（a）中文输入法组合时后文是否随预输入后移、提交正常；（b）预览滚到任意段切编辑
   与编辑滚到任意段锁回阅读是否停在同一段落。验收通过后按惯例构建安装版（`cargo build --release -p aimio --locked`
   → ISCC，ISCC 路径见 `local/paths.md` → `dist\aimio-md-0.1.0-setup.exe`，0.1.0 不升），并按授权提交。
2. **定稿下一轮范围**：确认 Phase-13 草稿的 M1 先行（可拆 3 个 Q 任务）或调整优先级；定稿后写
   `specs/phase-13/` 设计稿并登记 roadmap 进行中。
3. 其余 backlog 按所有者排期：属性块编辑重设计、公式/图表细化、roundtrip 长尾（空行+缩进子列表）、
   math 行内 CJK Tok 合并（须先定折行/一比一方案）、P1 `aimio-workspace`、P2 `aimio-editor`。
4. `cargo test -p aimio-richtext --test fuzz -- --ignored` 可随时跑随机种子探测器；命中即填 `fuzz_seed` 固化（P-053）。
5. research 账本当前编号到 `27`，下一份调研从 `28` 起（先核对序列并登记 `docs/design/README.md`）。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一；
  严禁编辑器再自造渲染/排版/绘制/场景/几何。
- **ADR-0016**：UI 层零纯逻辑；`aimio-app` 只留 UI/适配/瞬态状态/编排，后端域分组入口化（P1~P4 待排期）。
- **编辑事务只能产出 Markdown 可表达的结构**（P-053）；加算子同步扩 fuzz。
- **模式切换滚动按内容锚点**（P-054）：同一文档两种排版缓存（估算/实排）不同，禁止只同步像素偏移。
- **IME 预编辑进基座排版**（P-054）：会改变文本占位的临时显示态走派生文档，不叠画自算文字。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app。
- 不改 `third_party/cpui`、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- 内存口径：Q-166 只回收工作集；Q-169 宽度/缩放变化清宽度绑定缓存；Q-171 本地图片解码保留最近一代
  （复用条件是位图清晰度不再提升）。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；
  `cargo fmt --all -- --check`；`bash scripts/check-size`、`bash scripts/check-secrets`（系统 `bash.exe` 是 WSL 占位，
  用 Git Bash 执行）；`CARGO_NET_OFFLINE=true cargo xtask selfcheck --shots`。
- 测试基线：workspace 867；app lib 338（`richtext::tests` 6 + `regressions` 2）；fuzz 固定种子 4 条门禁内 +
  时间种子 `#[ignore]` 探测器。
- `richtext` 新字段：`scroll_to: Option<f32>`（首帧回退偏移）、`pending_anchor`（待恢复锚点）、
  `anchor`（当前视口顶锚点）；`ReadingBase` 新增 `scroll_anchor`/`pending_anchor` 与 `current_anchor`/
  `set_pending_anchor`/`take_restore_offset`；`query::scroll_anchor`/`scroll_offset_for` 是公开纯查询。
- `md_base::mod` 不再重导出 `cpui_font`（仅 `paint.rs`/`adapters.rs` 内部使用）；`overlay::paint_caret`
  签名含 `preedit: Option<&DocSelection>`。
- PowerShell 5 无 `Set-Content -NoNewline` 的写法要注意编码；中文文档改动用 edit/write 工具。
- 安装版构建链：`cargo build --release -p aimio --locked` → `ISCC.exe installer\aimio-md.iss` →
  `dist\aimio-md-0.1.0-setup.exe`（版本号从 exe 资源读取，ISCC 路径见 `local/paths.md`）。
- 上一轮 Q-171 修复见 `5b73748`；本轮 Q-172 修复与 Phase-13 规划草稿已本地提交（未推送），
  安装版待所有者验收后按授权重建。
