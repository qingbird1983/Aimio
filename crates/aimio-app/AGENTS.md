# aimio-app —— UI 层区域规则

cpui 接触面**全仓唯一**在本 crate。改本区域前先读根 `AGENTS.md` 与本文件;视觉类改动另读
[visual-baseline](../../docs/design/ui/visual-baseline.md) 并过 [standards/10](../../docs/design/standards/10-ui-delivery.md) 交付循环。

1. **immediate-mode**:状态平铺在 `app::App` 结构体上,每帧由 `ui()` 重新声明界面;不用 Entity/回调持有状态。
2. **借用纪律**:children 闭包先取文案/数据再构建(闭包不能再借 `App`);模态确认用 take-then-restore;
   mpsc 事件 drain 到 Vec 后处理;树渲染用解构取 disjoint 字段。
3. **后台模式**:后台工作 = `std::thread` + `mpsc` + `ui.waker()`;切换文档清事件通道(代次失效);禁 tokio。
4. **体量**:单文件 ≤ 600 行(scripts/check-size 硬卡);超限先拆模块再提交。
5. **视觉纪律**:颜色/字号/间距走 cpui theme 与本仓 document_theme 常量,禁裸值;四态(空/载/错/禁用)齐备才算 L2。
