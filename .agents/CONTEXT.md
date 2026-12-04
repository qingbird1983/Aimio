# 工作上下文交接卡

> 模板文件：每轮会话收尾**整体重写**本卡（覆盖式，不追加），≤ 150 行（规则见 `.agents/README.md`）。

- 更新：2026-12-05（会话主题：**Q-017 四次返工：毛玻璃真因定位 + 三处「一份实现」收敛**；看板 Q-001 ~ Q-012、Q-015、Q-016 全绿）

## 当前状态（对照 roadmap 看板）

- **Q-001 ~ Q-012、Q-015、Q-016 ✅**；**Q-017 🔄 四次返工，待所有者复验**。
- **Q-018 ⏳ 未开始**：文档库宫格（真实缩略图卡片 + 文件夹卡，公式见 phase-2 §10.4）。
- 视觉等级：Q-005 / Q-006 / Q-007 / Q-009 / Q-012 / Q-015 / Q-016 / Q-017 均记 L1（**待所有者目测**）。
- git：main，无远端。**提交无需再问**；推送 / 建分支 / 开 PR / 发布 / 改仓库设置仍须所有者明确要求。

## 本轮完成了什么

根因一句话：**毛玻璃前三次"无效"，是因为 `gpui-component` 的 `Root` 插件给整窗表面铺了一层不透明主题底色，
比应用根元素更底层**；设置页与主页"同属性不同观感"，是因为**只复用了常量，没有复用组件与状态机**。

- **① 毛玻璃真正生效**（`glass.rs`）：`set_background_appearance(Blurred)` 之外，把 `Root` 的
  `style().background` 覆盖为透明；渲染期间改 `Root` 会撞 `Entity` 租借，用 `cx.defer` 推到本轮末尾。
  `App.applied_glass` 初值改 `None`（原来 `Some(config.rail_glass)` 会跳过首帧，窗口创建那次也没人清 Root）。
  **像素取证**：同一区域桌面 std 25.7 / 高频 4.8 → 透过侧栏 10.0 / 0.9（42% 白覆盖只能解释 1.7 倍衰减，
  实测 5.4 倍 ⇒ 模糊确实存在）。证据 P-017。
- **② 左栏收放收敛为一份**：新增 `sidebar::rail_frame(id, open, bg, border, inner)`——宽度弹簧、底色、
  右边框、`overflow_hidden` 全在这里；主页侧栏与设置页导航都调它，**「隐藏」只有一种表达**（宽度收到 0，
  元素仍在）。设置页原来用 `nav_visible.then(|| ...)` 条件渲染，元素不复存在 → 没有状态 → 只能瞬变。
  实测采样：280 → 263 → 237 → … → 2（≈300ms 弹簧）。
- **③ 图标两态对齐**：设置页顶栏展开入口改用 `PanelLeftOpen`（与主页顶栏同一个），左栏内收起仍是 `PanelLeft`。
- **④ 分段开关与图标按钮收敛**：新建 `segmented.rs`（`SegLabel::{Icon, Text}`），顶栏布局切换与设置页
  「主题 / 文档默认显示 / 翻译默认方式」共用；滑块去掉 `shadow_sm`（那圈被当作"焦点边框"的就是它）。
  `sidebar::icon_button` 改为委托 `title_bar::icon_button`，不再两份样式。
- **⑤ 文档**：phase-2 §10.1 毛玻璃行 + §10.3 复用口径、roadmap 决策日志两条、CHANGELOG、P-017 新增、
  P-016 标注被取代。

## 验收证据（分级，不混用）

- **passed**：`cargo fmt --check`、clippy `-D warnings`（全工作区）、`cargo test --workspace`、check-size、check-secrets。
- **passed（截图 + 像素统计）**：文档页与设置页左栏都透出桌面模糊色彩；统计见上）。
- **passed（采样）**：设置页收起左栏的宽度序列（弹簧中间值可读）。
- **passed（人眼 + 截图）**：设置页收起后顶栏左侧出现展开图标、右栏内容完整不跳页；分段开关无描边/阴影。
- **未做**：`Ctrl+,` 合成键（`keybd_event` 带扫描码也无效，工具局限，历史遗留）。

## 架构要点（改动涉及的文件）

- `crates/loommd-app/src/glass.rs`：窗口背景 + Root 表面底色。
- `crates/loommd-app/src/sidebar.rs`：`rail_frame` / `rail_colors` / 行渲染 / `icon_button`（适配层）。
- `crates/loommd-app/src/segmented.rs`：整仓唯一分段控件 + `SEG_*` 常量 + `SegLabel` / `icon_option`。
- `crates/loommd-app/src/title_bar.rs`：`icon_button` 唯一实现、`Hint`、布局切换改为调 `segmented`。
- `crates/loommd-app/src/settings_view.rs`：骨架（顶栏 + 内容列 + 左栏外框）、分区渲染。
- `crates/loommd-app/src/settings_pages.rs` / `settings_widgets.rs`：页面内容与卡片 / 行 / 下拉（宽度一律 `w_full`）。

## 下一步（按优先级，注明阻塞项）

1. **所有者复验 Q-017**：毛玻璃透出程度（不透明度 40~100）、收起有过渡、两个图标状态、分段开关无多余描边。
2. **Q-018 文档库宫格**（无阻塞）：公式与卡片几何在 phase-2 §10.4；缩略图按 0.28 线性重排。
