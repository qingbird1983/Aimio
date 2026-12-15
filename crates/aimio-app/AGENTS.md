# aimio-app —— UI 层区域规则

cpui 接触面**全仓唯一**在本 crate。改本区域前先读根 `AGENTS.md` 与本文件;视觉类改动另读
[visual-baseline](../../docs/design/ui/visual-baseline.md) 并过 [standards/10](../../docs/design/standards/10-ui-delivery.md) 交付循环。

1. **immediate-mode**:状态平铺在 `app::App` 结构体上,每帧由 `ui()` 重新声明界面;不用 Entity/回调持有状态。
2. **借用纪律**:children 闭包先取文案/数据再构建(闭包不能再借 `App`);模态确认用 take-then-restore;
   mpsc 事件 drain 到 Vec 后处理;树渲染用解构取 disjoint 字段。
3. **后台模式**:后台工作 = `std::thread` + `mpsc` + `ui.waker()`;切换文档清事件通道(代次失效);禁 tokio。
4. **体量**:单文件 ≤ 600 行(scripts/check-size 硬卡);超限先拆模块再提交。
5. **视觉纪律**:颜色/字号/间距走 cpui theme 与本仓 document_theme 常量,禁裸值;四态(空/载/错/禁用)齐备才算 L2。

## 目录分区(2026-12-14,Q-100)

`src/` 按产品领域分 9 组 + 入口层(全貌、替换接缝与动效边界见
[docs/architecture/02-app-modules.md](../../docs/architecture/02-app-modules.md)):

| 组 | 职责 |
|---|---|
| `shell/` | 顶栏、菜单、快捷键、文件对话框、toast |
| `ui/` | token、通用控件、动效原语与预设 |
| `workspace/` | 侧栏、文档、正文区容器、大纲、状态栏、扫描 |
| `preview/` | Markdown 渲染、窗口化、图片、阅读主题 |
| `editor/` | 选区命令、查找替换 |
| `translate/` | 翻译会话、视图、导出 |
| `settings/` | 设置页、探测、配置写回 |
| `files/` | 文件动作、fs 辅助、保存 |
| `gallery/` | 宫格、卡片、转场 |

入口层:`lib.rs` / `app.rs` / `boot.rs` / `i18n.rs` / `single_instance.rs`。界面与框架文案在
`locales/<tag>/*.ftl`（cpui Fluent；`i18n::translations` 安装，源语言 zh-CN），代码里用
`cpui::t!`，不新增自研文案表。新文件先归既有组;确需新组时
先改 02-app-modules 并登记。组根统一 `mod.rs`,组内模块 `pub(crate) mod`,跨组引用
`crate::<组>::<模块>`。
