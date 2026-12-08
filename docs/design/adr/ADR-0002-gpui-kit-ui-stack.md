# ADR-0002：桌面 UI 技术栈定为 gpui-kit ^0.12 且禁引 tokio 运行时

- 状态：生效
- 日期：2026-12-04（2026-12-05 补充 dev 依赖优化）
- 关联：[standards/02 附录 A](../standards/02-coding.md) · [roadmap §5](../roadmap/00-roadmap.md)
- 取代：早期 cpui `^0.1.3` 与自绘编辑器决策（2026-12-04 决策日志）
- 何时读：评估升级 UI 框架、引入异步/网络依赖或调整构建配置前

## 背景

初版方案拟采用 `cpui ^0.1.3` 并自绘编辑器与排版层。三方对比（cpui / gpui-kit / nsh）发现 cpui 无 Markdown 组件与语法高亮、输入框无撤销/选区/等宽字体，最大自研量全在绕框架短板；而桌面原生阅读器需要 GPU 加速渲染、中文 IME、编辑器与虚拟列表开箱可用。

## 决策

1. **UI 框架采用 `gpui-kit = "^0.12"`**，上游 GPUI 版本由 gpui-kit 精确锁定，应用侧不直接对齐 Zed 上游快照。
2. **应用层不引入 `tokio` 作为异步运行时**：异步任务走 GPUI 内置 `cx.spawn` / `BackgroundExecutor`，网络调用放在后台线程并用同步客户端 `ureq ^3`（SSE 中断 = drop reader）。即使 `gpui-kit` 内部传递存在 `tokio` / `gpui-pre-reqwest`，应用代码严禁调用其 API。
3. **开发构建为依赖开启优化**：`[profile.dev] opt-level = 1` 且 `[profile.dev.package."*"] opt-level = 3`，避免 debug 排版慢 8 倍误导性能判断。

## 理由

- gpui-kit 已具备编辑器、Markdown TextView、虚拟列表、分割布局、中文 IME 与商业实战验证；否决 cpui（能力缺口过大）与 nsh（跨全平台定位过重且高速动荡）。
- 同步 `ureq` + 后台线程最契合 GPUI 事件模型，避免双异步运行时与改名包 `gpui-pre-reqwest` 绑定。

## 后果

- 积极：大幅缩减自研编辑器与排版工作量，10 万字滚动 P95 ≤ 10.1ms。
- 代价与风险：gpui-kit 0.x minor 可能破坏 API，需将接触面收敛在 `crates/aimio-app/` 并按其 CHANGELOG 窗口化升级；dev 构建首次编译时间增加。
