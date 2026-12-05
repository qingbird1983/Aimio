# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-021 顶栏「更多」面板**；看板 Q-001 ~ Q-012、Q-015 ~ Q-017、Q-019 ~ Q-021 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016、Q-017、Q-019、Q-020、Q-021 ✅**（Q-017 由所有者 2026-12-05 当面验证通过）。
- **Q-018 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见视觉重做 §4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 / Q-019 / Q-020 / Q-021 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

- **Q-021 顶栏「更多」面板**（`more_menu.rs`，新模块）：
  - 顶栏翻译按钮后的下拉箭头换 `IconName::Menu` 三横杠，气泡「更多」（`Text::More`）。
  - 面板 208 宽、p4、圆角 10、`popover` 底 + 1px border + `shadow_lg`；一行 30 高、圆角 7、左图标 + 文字 + 右尾位；
    顺序 **页面设置 / 发丝线 / 译文 / 对照 / 发丝线 / 保存 / 导出译文**，发丝线左右各留 8（两头不到边）。
  - **页面设置悬停向左展开二级面板**（176 宽 + 8 缝）：小标题「正文宽度」+ 标准 / 较宽 / 全宽，右侧勾位；
    写入 `config.body_width`（`App::set_body_width`），与设置页 › 通用 › 正文宽度**同一份状态**。
  - 悬停其余任一行即收起二级面板；保存未改动变灰、导出未就绪变灰、源码布局下译文两项变灰。
  - 顶栏删掉保存 / 导出两个图标与 `Hint::with_action`（`Hint` 只剩 `text`，纯文字气泡）。

## 验收证据（分级，不混用）

- **passed（门禁）**：`cargo fmt --check`、clippy `-D warnings`（全工作区）、`cargo test --workspace`、check-size、check-secrets。
- **passed（真机，窗口 1416×908，浅色）**：三横杠入口 + 气泡「更多」；面板五行两线的顺序与留白；
  悬停页面设置 → 二级面板贴左展开、`标准` 带勾；点 `全宽` → 面板关、正文墨迹起点 458 → 308、`config.json` 写 `"full"`。
- **passed（两处入口互认）**：设置页 › 通用 › 正文宽度显示 `全宽` 选中；在设置页选回 `标准` → 配置写 `"standard"`、
  回到文档正文起点 458；再开面板二级里 `标准` 带勾。
- **passed（面板内动作）**：源码布局下打字 → 标题出现 `*` → 面板「保存」转深色 → 点击后 `*` 消失、文件哈希变化；
  「导出译文」写 `sample.zh.md` 并在面包屑右侧提示路径。「对照」点击 → 勾选并转逐段对照，再点回原文。
- **passed（深色）**：面板 / 二级面板文字与发丝线可读；`theme.popover` 与页面底色同为 `#0a0a0a`，
  面板靠 1px border + 阴影界定（全局下拉同款观感，未单独提亮）。
- **已还原**：测试期间改过的 `config.json`（`body_width` / `theme`）与 `tmp/samples/sample.md` 均按备份复原，仅 `recent` 顺序变化。

## 架构要点（改动涉及的文件）

- `crates/loommd-app/src/more_menu.rs`（新）：`Tone`（hover / ink / dim 三色收成一个参数，避 clippy 7 参上限）、
  `row()`（30 高 + 可选图标 + 尾位 + 禁用）、`check_slot()`（恒占 16）、`hairline()`（mx 8）、
  `page_width_panel()`、`menu_item()`（设置页下拉沿用）。
- `crates/loommd-app/src/title_bar.rs`：删两图标按钮与相关导入；`Hint` 只剩 `text`。
- `crates/loommd-app/src/translate_group.rs`：`menu_item` 改从 `more_menu` 取，删死代码。
- `crates/loommd-app/src/app.rs`：`more_menu_open` / `more_submenu_open`（取代 `translation_menu_open`）。
- `crates/loommd-i18n/src/lib.rs`：`More`、`MenuPageSetup`。

## 下一步（按优先级，注明阻塞项）

1. **所有者目测 Q-021**：面板行距 / 208 宽 / 二级面板与「页面设置」行未对齐（顶边对齐，差 13px）是否要调；
   深色下要不要给面板提亮（要改就整组下拉一起改）。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在视觉重做 §4；缩略图按 0.28 线性重排。
3. **可选**：按文档记忆宽度（backlog）、sccache 修复（换工具链后需 `RUSTC_WRAPPER=` 绕过）。
