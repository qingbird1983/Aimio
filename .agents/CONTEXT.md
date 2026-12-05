# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-022 侧栏宽度可拖拽**；看板 Q-001 ~ Q-012、Q-015 ~ Q-017、Q-019 ~ Q-022 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016、Q-017、Q-019、Q-020、Q-021、Q-022 ✅**（Q-017 由所有者 2026-12-05 当面验证通过）。
- **Q-018 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见视觉重做 §4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 ~ Q-017 / Q-019 ~ Q-022 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **Q-022 主页侧栏宽度可拖拽**（所有者裁定「用分栏左右拖拽一样的」）：
  - 把手换组件库的 `resizable::resize_handle`——**与分栏分隔条同一份渲染器**：发丝线 +
    悬停小胶囊（20/0.35 → 按住 28/0.6 → 拖拽 44/0.9，组件自带过渡）。此前手画的三档
    div 版与 `RailMotion` 之外的拖拽状态机全部删除。
  - 把手**跨骑边界**（容器 left = 栏宽−1，带子自己 left −4、宽 9），一半在侧栏内一半在外——
    内侧被滚动条吃按下（deferred 绘制），外侧 4px 才真能按。
  - **按下位置**：把手带 `occlude` 挡住祖先的 `on_mouse_down`；解法是把手之上盖一层
    **不遮挡**的透明探测层收 `on_mouse_down` 记锚（自己收得到、把手照常启动拖拽）。
    `on_drag` 构造器的指针偏移只喂拖拽预览，落点读到的原始载荷改不了——此路不通，别再试。
  - 宽度 = 起点宽度 + 位移，`rail_width_for` 收口：240..=800 + 正文保底 540（窄窗下限优先）；
    落盘 `config.sidebar_width`（新配置项，load 时 clamp），拖动静置 350ms 才写盘（不依赖 mouse_up）。
  - 位移监听在根节点 `on_drag_move`（capture）；设置页左栏恒 280，不提供拖拽。
- 测试期间的 `config.json` 已还原（`sidebar_width` = 280）。

## 验收证据（分级，不混用）

- **passed（门禁）**：fmt、clippy `-D warnings`、`cargo test --workspace`、check-size（app.rs 曾超 600 行，
  已把配置路径规范化挪进 `workspace::normalize_config_paths` 解决）、check-secrets。
- **passed（真机，窗口 1416×908）**：拖 100px → `config.json` 精确 280→380（按下位置由探测层记录，无阈值误差）；
  拖窄撞下限停 240、边界像素 = 8+240 = 248 逐像素吻合；悬停出胶囊、光标 col-resize（`GetCursorInfo` 句柄 65553）。
- **取证脚本**：`F:/tmp/`下 `mouse.py`（move/click/drag，先邻近点再落点）、`shot.py`（GDI 截图 + ink 列扫描）、
  `cursor.py`（光标句柄）、`crop.py`（放大，需 `AppData/Local/Programs/Python/Python313` 解释器）。
  **注意**：改 lib 后必须 `cargo build`（全工作区）而不是 `-p loommd-app`，否则 exe 不更新、真机跑旧逻辑。

## 架构要点（改动涉及的文件）

- `crates/loommd-app/src/rail.rs`：`rail_edge(width, cx)`（把手 + 探测层）、`RailDrag`（空载荷类型）、
  `rail_width_for(start, delta, viewport)`（3 组单测）、`begin_rail_drag` / `drag_rail_to` / `finish_rail_drag`、
  `RAIL_SAVE_IDLE` 防抖落盘。
- `crates/loommd-app/src/app.rs`：`rail_drag: Option<(f32, f32)>`、`rail_save_task`；根节点 `on_drag_move`
  与 `on_mouse_up`；`rail_edge` 挂在 `rail_open` 分支的浮层之后。
- `crates/loommd-app/src/workspace.rs`：新 `normalize_config_paths(config) -> bool`（app.rs 拆出来凑 600 上限，
  工作区 + 最近文档统一绝对路径去重）。
- `crates/loommd-config/src/lib.rs` + tests：`sidebar_width`、`SIDEBAR_WIDTH_DEFAULT/MIN/MAX`、clamp、round-trip 单测。
- 文档：视觉重做新增 **§8（Q-022）**；roadmap 看板加 Q-022 行；CHANGELOG 加条目。

## 下一步（按优先级，注明阻塞项）

1. **所有者目测 Q-022**：拖拽手感（240/800 两端的停顿感、胶囊三档变化是否自然）；顺带补看 Q-021 三张
   页宽卡与 208 宽面板。拖拽长文档若卡顿（Q-019 的逐帧重排问题同源），再降频处理。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在视觉重做 §4；缩略图按 0.28 线性重排。
3. **可选**：按文档记忆宽度（backlog）、sccache 修复（换工具链后需 `RUSTC_WRAPPER=` 绕过）。
