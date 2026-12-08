# crates/aimio-app/AGENTS.md —— 桌面应用层区域约束

> 叠加在根 `AGENTS.md` 之上；改动 `crates/aimio-app/` 前先读本页。

1. **视觉与交互先行对照**：改字体、字号、字重、配色、间距、圆角、图片、公式、Mermaid 或目录面板前，
   先读 [docs/design/ui/visual-baseline.md](../../docs/design/ui/visual-baseline.md) 与
   [standards/10](../../docs/design/standards/10-ui-delivery.md)；不照抄参考实现 CSS 字面值，不以“能渲染”代验收。
2. **异步与网络红线**：只用 GPUI 异步模型（`cx.spawn` / `BackgroundExecutor`）与后台线程，
   应用代码禁止出现任何 `tokio` API；所有文件写入（保存 / 导出 / 配置 / 缓存）走原子写，且原文仅由保存动作写回。
3. **单一真源不漂移**：
   - 快捷键唯一来源是 `src/shortcuts.rs` 的 `DEFS`；
   - 右键与「…」菜单在侧栏与宫格共用 `src/menu.rs` 的 `RowMenu` / `menu_items`；
   - 文件重命名 / 移动 / 删除必须走 `rewrite_path_prefix` / `drop_path_prefix` 同步状态与缓存。
4. **体量与性能边界**：单源文件 ≤ 600 行（`scripts/check-size` 硬卡，超限先拆分，跳过 `vendor/`）；
   避免在 UI 线程做整篇 Markdown 解析或对长文档 `TextView` 做逐帧宽度动画。
5. **测试隔离**：涉及文件落盘与临时残留断言的单元测试必须在 `std::env::temp_dir()` 下建进程私有子目录，
   严禁扫描整层系统临时目录（防 Windows 并行测试相互误杀）。
