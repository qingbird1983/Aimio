# ADR-0001:UI 栈换 cpui——GPUI→cpui 的映射与降级决策

- 状态:生效
- 日期:2026-12-12
- 关联:[research/01 架构迁移基线](../research/01-architecture-migration.md) · [research/02 cpui 能力矩阵](../research/02-cpui-capability.md) · 原工程 ADR-0002(UI 栈,当时从 cpui 重选型到 gpui-kit);本 ADR 是反向迁移
- 修订:[ADR-0002](ADR-0002-offscreen-via-cpui-test.md)(2026-12-12)——本 ADR 降级清单中的「宫格缩略快照」项升级为真快照管线,其余降级不变

## 背景

Aimio 的目标是在 cpui 0.3(CPU 渲染、immediate-mode)上完全复刻 Aimio 的功能与
逻辑方式。原工程在 2026-12-04 曾从 cpui 迁往 gpui-kit(附录 A 记录:当时的取舍涉及
组件完备度与 Editor/TextView 的成熟度);cpui 0.3 发布后组件面已覆盖本项目所需。

## 决策

1. **逻辑层原样迁入**(aimio-md/translate/config/i18n/update + 7 个纯逻辑文件):
   逻辑行为、缓存格式、配置 schema、i18n 文案与原版逐字节等价,crate 名不变。
2. **UI 层按 cpui 重写**(crates/aimio-app):immediate-mode 取代 Entity 模型;
   后台工作用 `std::thread + mpsc + Waker`(与 ureq 同步模型契合,禁 tokio 不变)。
3. **cpui 用 path 依赖**:框架高频迭代,便于调试与上游联动;转正时切 crates.io。
4. **接受的降级**(差距源于框架能力,不改变功能语义):
   - 侧栏毛玻璃 → 纯色(配置项 `rail_glass` 保留,cpui 尚无窗口模糊);
   - 宫格缩略快照 → 文本微缩卡(原版回退路径;离屏渲染待研究);
   - 编辑器 tree-sitter 高亮/行号 → M2 用 textarea,自定义编辑器列后续阶段
     (参考 plinth-editor,Apache-2.0 可复制);
   - KaTeX/Mermaid/HTML 白名单渲染 → 后续渲染升级阶段(参考 plinth;Winc 为 GPL-3.0
     **只读借鉴,禁止复制代码**)。
5. **身份**:应用名 Aimio（2026-12-27 正名，早期临时名 Aimio-MD 见 [ADR-0024](ADR-0024-rename-aimio-and-release-channel.md)）；
   配置目录 `%APPDATA%\Aimio`（XDG `aimio`）；环境变量前缀 `AIMIO_*`；bin 产物 `aimio.exe`。

## 后果

- 逻辑层集成测试(1,654 行)直接随迁,翻译/缓存/解析的行为正确性有基线保障。
- UI 层 ≈24,400 行 gpui 代码全部重写——工作量主体;按 M0~M6 里程碑分阶段交付,
  每阶段可运行可验收。
- 性能预期变化:cpui 全帧 CPU 光栅化,大文档滚动成本与 gpui-kit 的 GPU 合成不同,
  M4 渲染阶段建立本项目自己的滚动预算量具(自做帧耗时 HUD 替代 gpui-fps)。
