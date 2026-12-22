# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**全仓健康审计（ponytail-audit，research/28）+ 代码卫生 backlog 重扫** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- Phase-16 已验收并提交（`50e12b0`）；工作区在审计开工时已干净。
- **本轮产出：审计报告 [research/28](../research/28-ponytail-audit-2026-12-22.md) 已定稿落盘**，
  覆盖 Phase-16 全部新增/改动 + 代码卫生 backlog 全仓重扫。18 条发现（Must 2 / Should 10 / Nice 6），
  关键断言均经第二读者交叉核实；发现去向已登记 roadmap §3.1（「修复审计 28」条目 + 代码卫生条目更新）。
- **Must 2 条（建议下一轮先修，均为一行级改动 + 各补回归测试）**：
  1. 列表行缓存每帧失效：`list::render` 无 `store_rows` 写回 → 列表模式每帧全量重建排序；
  2. 宫格/列表缓存键不含 recent 状态：「最近访问」排序在「打开文档→返回」后不更新。
- 代码卫生重扫结论：死状态纯删 ≈-350 行先行（`aimio-app/src/editor/model_tests.rs` 是不参与编译的
  孤儿副本 201 行、`typeset/inline_html.rs` 整模块死等）；重复提取净 ≈-200 行；长函数 >200 行 30 个
  （`app.rs` 600 行贴顶）。分批 Q 任务见 research/28 §10/§11/§13。
- 门禁（本轮实跑全绿）：fmt / clippy `-D warnings` / 全量测试 86 target 970 通过 0 失败 /
  check-size（briefs 73>30、tmp 157>20 两项本地提醒）/ check-secrets。

## 下一步（按优先级，注明阻塞项）

1. 所有者认领「修复审计 28」建 Q 行；建议批次：Must 1/2 + 各自回归测试 → Should 3~8 →
   代码卫生批次（纯删先行）→ Nice。
2. 其余 backlog 见 roadmap §3（表格/瀑布流视图、Phase-8 剩余、缩略缓存状态机去 App 字段、
   roundtrip 长尾、1MB 编辑性能、`thumbnail_image_area…` 偶发失败等）。
3. 图片类编辑另开版：等所有者单独要求再立项。
4. 收尾门禁顺序执行：fmt → clippy → 全量测试 → check-size → check-secrets → selfcheck。

## 已确认口径（红线，不重议）

- **ADR-0016**：UI 层零纯逻辑；纯逻辑归各后端 crate 公开入口（`aimio-workspace` / `aimio-gallery` /
  `aimio-editor` / `aimio-platform` / `aimio-translate` 等），`aimio-app` 只留 UI/适配/编排。
- **ADR-0017**：编辑页显示层统一走基座 `typeset`/`scene`/`md_base::{paint_ops,paint_media}`。
- **Phase-16 口径**：列表与宫格共用数据/点击/菜单/转场，仅跳过弹簧布局动效与缩略图（点击转场
  动效保留）；排序与作用域对宫格和列表同时生效；「最近访问」= 应用内打开记录；每文件夹覆盖完整
  排序规则；视图模式全局记忆；列表右键/「⋯」与宫格共用同一份菜单实现。
- 编辑事务只能产出 Markdown 可表达结构（P-053）；模式切换滚动按内容锚点（P-054）；IME 预编辑进
  基座排版（P-054）；三套入口统一命令层。
- 图片类编辑暂全部跳过；不改 `third_party/cpui`、不加新依赖、不引用外部渲染库；Winc(GPL) 只读
  不抄；不升版本号、不推送。
- 显示标记口径：`Smart` 智能识别（默认渲染外观，仅聚焦光标落处显示标记）；阅读/译文/缩略图
  固定 `Hidden`。
- P-058 回焦滚动纪律：新增任何菜单/工具栏/浮层回焦路径都要在已滚动到底部的编辑页测
  `view_offset` 不变（[P-058](pitfalls/P-058-cpui-focus-scrolls-tall-editor-to-top.md)）。
- 看板强制限制：严禁路线图总览记流水账（roadmap 顶部规则第 6 条 + standards/06 §4）。

## 关键证据 / 注意

- 命令：`cargo test --workspace --locked --offline`；`cargo clippy --workspace --all-targets
  --locked --offline -- -D warnings`；`cargo fmt --all -- --check`；`bash scripts/check-size`、
  `bash scripts/check-secrets`（Git Bash：`C:\Program Files\Git\bin\bash.exe`）；
  `$env:CARGO_NET_OFFLINE='true'; cargo xtask selfcheck --perf --shots`。
- 本轮只读审计：未改任何代码；报告内所有「修法」均为建议，实施时按各条最小修法走并补失败即红测试。
- 单文件 600 上限：`app.rs` 正好 600 行贴顶（research/28 §13 建议随长函数批次外移拼装逻辑）。
- 既有提醒：`briefs/` 由所有者管（73>30 软上限）；`tmp/` 本地产物待按需清理（157>20）。
- 子菜单交互要点：展开态存 `OpenMenu.submenu`（跨帧保持），指针移入二级面板时主行不 hover 不收起；
  键盘激活缺口见 research/28 发现 7。
