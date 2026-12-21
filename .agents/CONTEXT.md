# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-21 · 会话主题：**research 27 全仓健康审计（只读，报告已落盘提交）** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；当前版本 0.1.0 不升；未推送。
- Phase-12 核心 M0~M4 与 Q-164~Q-170 均已验收（细节见 roadmap / CHANGELOG / [research/26](../../docs/design/research/26-cpui-0.4.3-upgrade-evaluation.md)；cpui 快照现为 0.4.3）。
- **本轮产出 [research/27 全仓审计](../../docs/design/research/27-ponytail-audit-2026-12-21.md)**（提交 `db0a27c`，只读未改代码）：
  - 门禁实跑全绿：`cargo test --workspace --locked --offline`（app lib 333 + 核心 lib 48 + 全部集成，含门面 41 个编辑规则测试）、`clippy -D warnings`、`fmt --check`、`check-size`（2 项已知本地提醒）、`check-secrets`。
  - 上轮审计 25 的 15 项（Q-164 已修）与 Q-166~Q-170 修复**抽验无回退**；README 状态段已同步（25·15 关闭）。
  - 新发现 20 条编号（4 Must / 10 Should / 6 Nice），**Must fix 均经主线读码复核**：① 代码块行首回车缩进翻倍（`document/flow/mod.rs:123-134`）；② `scroll_clip` 平方级前缀测量（上轮平方级换址重现，`typeset/scroll_clip.rs:63-84`）；③ 窗口化估算不回写 `estimates`（大图块滚动反复跳变，`typeset/cache.rs:225-235`）；④ 全选每帧全文档测量（`query/mod.rs:115-186`）。深审代理另有 1 条误报（save.rs 基线刷新）已在报告外剔除。

## 下一步（按优先级，注明阻塞项）

1. **按 research/27 建 Q 行修复**：先 1-4（Must），再 5-14 批次（校验缺口/TSV 变形/保存守卫测试/图片重解码/选区与方向键性能/每键双解析/aria 与防抖每帧克隆/测试缺口 12 随各条补），15-20 随门面退役与顺手批次收。
2. backlog 既有项不变：属性块编辑重设计；其它后端域（P1 `aimio-workspace`、P2 `aimio-editor`）；**门面退役时必须先搬迁 `aimio-richtext/tests/` 5352 行测试到 `aimio-markdown/tests/`**（research/27·20 新确认），否则 document 失去全部外部测试。
3. cpui 后续候选优化（独立排期，见 research/26 §6）不变。

## 已确认口径（红线，不重议）

- **ADR-0017 硬原则**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`，与预览一比一；严禁编辑器再自造渲染/排版/绘制/场景/几何。
- 解析/渲染/排版/场景/查询唯一基座；`aimio-markdown` 零 UI/零 cpui/零 app；app 零纯逻辑（ADR-0015/0016）。
- 不改 `third_party/cpui`、无新依赖、不引用外部渲染库；Winc(GPL) 只读不抄；不升版本号、不推送。
- 内存口径：Q-166 C 只回收工作集；Q-169 宽度/缩放变化必须清宽度绑定缓存（其图片解码清空的重解码代价见 research/27·8，待修）。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`；`bash scripts/check-secrets`；`CARGO_NET_OFFLINE=true cargo xtask selfcheck --shots`（输出 `tmp/shots/selfcheck/`）。
- 守卫：app 禁 `aimio_markdown::edit` 越层符号；核心 `src/edit/` 不得恢复；`richtext` 必须经 `md_base::scene`/`paint_ops`/`paint_media`/`query`。
- 测试基线：app lib 333 + `structure_guard` 5 + `window_controls` 1；核心 lib 48 + 各集成全过。
- 注意：`LayoutCache` 宽度键是精确浮点（Q-169）；普通 row/column 自绘悬停必须走 `hover_shown`/`hover_commit`（Q-168；research/27·15 指出 title_bar 拖动把手是唯一遗漏点，待实机确认）；`gallery/thumb` 估算与落库共用 `estimate_doc_bytes`。
- 离屏截图：`--page wysiwyg` 自动解锁编辑页（大文档加 `--wait-ms 2500`）；本地 `tmp/shots/` 不入库。
- PowerShell 5 无 `Set-Content -NoNewline`；中文文档改动用 edit/write 工具；`docs/architecture/02-app-modules.md` 为全量架构盘点，改区域职责须同步。
- 收尾后自测合格可主动 commit（英文 message、不推送）；安装版须所有者验收合格后主动执行。
