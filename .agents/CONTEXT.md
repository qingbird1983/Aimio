# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-04（会话主题：**Q-002 实测完成收口**——助手以 computer-use 真机自动化实测四项，
  三项全过 + 一项部分过；预算定案回填方案 A2/A4；下一步解锁 Q-003 ∥ Q-006）

## 当前状态（对照 roadmap 看板）

- **Q-002 ✅ 完成（2026-12-04）**：四项风险验证全部有实测数据与结论（release 版真机实测）：
  - ① IME：微软拼音组字串正确显示、**候选窗贴随光标**（组字串正下方，全屏截图核实）、
    选词上屏无重复丢字；
  - ② 中文粗体：多级标题 / 表格 Bold-Regular 对比 / 行内粗体均为**真实字形加粗**；
  - ③ 10 万字滚动：103,994 字符，滚动帧耗峰值**预览 11.4ms / 编辑器（含语法高亮）13.1ms**，
    均低于 60FPS 帧预算 16.7ms；MEM 载入 121MB → 滚动 199MB 后稳定（无泄漏）；双向滚动、
    分栏独立滚动正常，无白屏错位；
  - ④ 分割：嵌套 v_resizable 真拖动通过（位移吻合、宽度限制生效）、三栏渲染正确；
    **外层 h_resizable 拖拽手感一项合成鼠标未触发（自动化局限，非缺陷证据），留所有者
    日常首用时顺手确认**（不成阻塞——同一拖拽机制在嵌套 handle 实测可用，Q-005 分屏开发时也会自然覆盖）。
- **预算定案（方案 A2/A4 已回填）**：滚动帧耗峰值 ≤ 16.7ms（60FPS 一帧）；A4 按键到出帧 ≤ 33ms（两帧，
  Q-006 实测回填数字）。原 cpui 的 2ms/4ms 预算作废。
- 技术栈挂入不变：gpui-kit `^0.12`（+tree-sitter-markdown）+ gpui-fps，现挂 `loommd-app`
  [dev-dependencies]，**Q-005 lib 装 UI 时挪回 [dependencies]**。
- 文档回填完成：standards/02（HTTP 定 ureq ^3 + gpui-fps 准入）、standards/10（token 清单 + 按钮 API）、
  roadmap（Q-002 结论 + 风险簿两项消除/定案 + 新增 release 编译内存风险）、方案 A2 勾选与预算。
- 看板：Q-001 ✅；**Q-002 ✅**；Q-003 ~ Q-008 未开始；依赖顺序解锁（Q-003 ∥ Q-006）。
- git 已启用（main，无远端）；**本轮及上轮改动均未提交**（改动清单见 git status；所有者要求时一并处理）。

## 本轮完成了什么（3~5 条）

- 以 computer-use 驱动 release 版原型真机实测：IME 组字/候选/上屏（全屏截图核实候选窗位置）、
  中文粗体字形判定、10 万字滚动 HUD 读数（帧耗峰值/内存）、嵌套分割真拖动。
- 10 万字样例生成逻辑（运行时 repeat，chars ≥ 100_000 断言）实测可用；`fps_monitor` HUD 读数稳定。
- 预算定案并落方案 A2/A4 + 风险簿：两项风险消除/定案，新增 release 编译内存风险与对策。
- 排障记录：release 全量编译 rustc 被 OOM 杀（exit 0xfffffffe）→ `RUSTC_WRAPPER= cargo build
  --release -j 2` 绕过；CUA 拖拽坐标/机制经诊断可用（嵌套 handle 成功），仅外层竖 handle 未复现。

## 下一步（按优先级，注明阻塞项）

1. **Q-003（解析层）与 Q-006（编辑器集成）可并行开工**（Q-002 前置已解除，无阻塞）：
   - Q-003：`loommd-md`——Markdown 解析选型（`markdown` mdast 同源 vs pulldown-cmark）；
     开工前按 standards/02 附录 A 登记（版本线 + 许可证）。
   - Q-006：gpui-kit `Editor`（等宽/行号/tree-sitter-markdown 已随 Q-002 挂入并验证高亮可用）；
     A4 按键到出帧 ≤ 33ms 在此实测回填。
2. 所有者顺手项（非阻塞）：日常首用原型时拖一下外层三栏分割线确认手感（`cargo run -p loommd-app
   --example q002-probe --release`）。
3. git 提交与远端：所有者要求时一并处理（建远端后另行授权 push）。

> 任务目标与交付形态唯一来源：roadmap 看板 Q 行；设计有变更先改文档再写码。

## 未决问题

- Markdown 解析库选型（`markdown` mdast vs pulldown-cmark）——Q-003 定（重点：AST 块结构 + position
  偏移要同时满足映射键与 TextView 渲染对齐）。
- ureq 具体版本线（^3 下取最新 minor）与 MSRV 核对——Q-007 引入前确认。
- "计划引入"依赖（解析库、serde、fluent-bundle、icu_segmenter）引入前补齐 standards/02 附录 A。
- 许可证与开源方式未定（LICENSE 为"保留所有权利"占位）——对外发布前拍板。
- 远端未建：push 需所有者先建远端仓库并明确授权。

## 关键提醒（坑/规范变更/易错点，链接 pitfalls 编号）

- **release 全量编译内存**：gpui-component 全并行 opt-level=3 时 rustc 会被杀（exit 0xfffffffe，无
  诊断输出）——用 `RUSTC_WRAPPER= cargo build --release -j 2`；CI 2 核不受影响。
- **gpui-kit 的 gpui 重导出**：`use gpui_kit::gpui::{...}`（kit 把 `::gpui::*` 并入根并
  `pub use crate as gpui`）。trait 必须显式引入：`AppContext`（cx.new）、`InteractiveElement`（div().id）、
  `Focusable`（entity.focus_handle）、`ActiveTheme`（cx.theme()）。
- **ResizablePanel 禁用 `.overflow_hidden()`**（裁掉 resize 手柄）——overflow 包在外层普通 div 上。
- **cargo 1.88+ unused dependency 警告**：只被 examples 用的依赖挂 `[dev-dependencies]`；
  lib 真用后才挂 `[dependencies]`（Q-005 挪回 gpui-kit）。
- **rustfmt 默认行宽会折长行**——fmt diff 属正常（import 排序也被整理）。
- **gpui-kit 0.x minor 可能破坏 API**：锁 `^0.12`；接触面收在 `loommd-app`；升级按其 CHANGELOG 核对。
- **上游 GPUI 不要直接对齐**；**quiet-md Nucleo 图标不可提取**（图标走 gpui-kit 内置 Lucide）。
- **不引入 tokio**：网络选型 ureq（standards/02 选型记录）；tokio 作为 gpui-kit 传递依赖存在不破红线。
- **Winc 是 GPL-3.0-or-later**：只读学习禁止复制；路径见 `local/paths.md`。
- **check-size / check-secrets**：Git Bash 且 cwd 为项目根；`SRC_DIRS` 已覆盖 `crates`（examples 在内）。
- **computer-use 实测手法（供下轮复用）**：绑定 `getApp({pid})` 后先 `getScreenshot` 刷新帧缓存再操作；
  a11y 元素索引优于坐标（元素数 ~31，按钮可按 title 定位）；IME 测试须逐键 `pressKey`（虚拟键码走
  IME 通道，`typeText` 直通）；候选窗在 TextInputHost 全屏透明层，应用窗口截图看不到，需 PowerShell
  全屏截图核实位置；CUA 拖拽对 h_resizable 外层竖 handle 不触发（v_resizable 可），勿再盲试坐标。
