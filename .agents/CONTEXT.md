# 会话交接接口

> 模板文件。每个会话末尾**重写**（不追加式累积），保持 ≤150 行，规则见 `.agents/README.md`。

- 更新：2026-12-22 · 会话主题：**Phase-16 宫格/列表视图与排序验收 + 验收反馈修复** · 分支 `main`

## 当前状态（以 roadmap 为准）

- 治理：T2（标准），模板版本 v2.1；版本 0.1.0 不升；未推送、未打 tag。
- Phase-15 已验收；Phase-13/14 已验收；图片类编辑暂全部跳过。
- **Phase-16 已验收（2026-12-22 所有者实机验收通过）**：顶栏显示方式切换（宫格/列表）与排序
  （字段/方向/文件夹优先/仅此文件夹），列表不加载缩略图/不跑弹簧布局、点击转场保留、菜单与宫格
  共用、目录最近访问、视图模式全局记忆。roadmap 已移入已完成表，CHANGELOG/报告/方案/设计稿已标验收。
- **本轮验收反馈修复（2026-12-22）**：
  - 文档→宫格/列表「闪一下才稳定」：Snapshot 转场收尾改帧首 `poll` 到点即清（`due`），不再露一帧
    清屏色；Snapshot 转场期间暂停缩略图预取（`poll_rebuild` 早退），转场结束后按需加载淡入。
  - 宫格面包屑样式与文档面包屑统一：无背景 `row + text`，悬停字体 muted→墨色，字号不变；保留点击
    返回与 Exit 转场意图；测试改点 `Role::Label`。
  - 侧栏展开/折叠当前目录右栏重建闪：右栏已是该目录宫格/列表时，点该目录行只切换侧栏展开/折叠，
    不重开右栏、不重置滚动、不触发转场（按下帧也不登记意图）；`tree.rs` 的 `activate` 拆至
    `workspace/sidebar/tree_actions.rs`（守 600 行）。Phase-8 设计稿 §2.3 第 4 条同步修订。
- **安装版已重建**：`dist\aimio-md-0.1.0-setup.exe`（7,251,892 B，0.1.0 未升）。
- 测试与门禁（本轮）：app lib 299（`gallery::list_tests` 5）、集成 `gallery_list_view` 3、
  `layout` 面包屑转场 1；fmt/clippy/全量测试/check-size/check-secrets/selfcheck 全绿。

## 下一步（按优先级，注明阻塞项）

1. 等所有者对「侧栏展开/折叠右栏重建闪」修复的实机反馈；若通过则提交本轮改动。
2. 其余 backlog 见 roadmap §3（表格/瀑布流视图、手动排序、类型排序、列显隐、宫格缩放跟手、
   Phase-8 剩余、缩略缓存状态机/预取线程去 App 字段、roundtrip 长尾、1MB 编辑性能等）。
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
- 单文件 600 上限：本轮拆出 `gallery/list_snapshot.rs`、`ui/menu_panel.rs`、
  `workspace/sidebar/tree_actions.rs`；`list.rs`/`menu_system.rs`/`app.rs`/`tree.rs` 均 ≤600。
- 依赖：本轮未改任何 crate 依赖。
- 自检后缀：`boot::offscreen` 支持 `+list`（列表视图截图）；`+formats-empty` 等既有后缀不变。
- 既有提醒：`briefs/` 由所有者管；`tmp/` 本地产物待按需清理。
- 子菜单交互要点：展开态存 `OpenMenu.submenu`（跨帧保持），指针移入二级面板时主行不 hover 不收起。
