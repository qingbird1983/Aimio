# Phase-5 阶段进度报告（进行中）

- 日期：2026-12-16
- 本阶段目标（一句话）：把界面/框架文案统一到 cpui Fluent，把主题切换统一到官方 themes/Appearance。

## 完成了什么

- **主题机制切到官方入口**：启动用 `Options::themes(light, dark)` + `Options::appearance`；
  设置页改「跟随系统 / 亮色 / 暗色」三档，运行时 `ui.set_appearance`，不再用单一主题
  `set_theme` 合成亮暗。
- **跟随系统**：`config.theme` 增加 `system`，旧配置的 `light`/`dark` 不变；新用户/缺字段
  默认跟随系统。
- **减少动效**：开关同时重建亮/暗两套主题（只改 `motion`），不再抹平两套差异。
- **阅读区明暗**：预览/译文/宫格缩略已从 `ui.theme().is_dark()` 取，不依赖配置猜明暗。
- **文本缩放**：阅读区字号/行高由 cpui 的 `text_size` / `line_height` 随 `theme.text_scale`
  缩放；页面边距/固定长度保持（与官方 §6.3 口径一致）。

## 未完成

- **i18n Fluent 迁移（W1~W3）未开始**：仍是 `aimio-i18n` 枚举 + `Locale` 两套机制；
  下一步按 [00-i18n-fluent](00-i18n-fluent.md) 迁 `Translations`/`t!`/`ui.set_language`。
- 阅读排版的表格行高/固定间距在 150% 文本缩放下尚未逐项核对。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A4 系统外观 | 代码完成 / 待实机 | 设置页三档 + `Appearance::System`；需实机切 Windows 亮暗 |
| A5 文本缩放 | 部分通过 | 字号/行高随 cpui 缩放；表格/固定间距待视觉走查 |
| A6 减少动效 | 单测通过 | 两套主题 `motion=0` 单测；实机待看 |
| A7 迁移兼容 | 通过 | 旧 light/dark 读入不变；system 字面量测试；其它字段不丢 |
| A1~A3、A8~A9 | 未开始 | 等 i18n 迁移 |

## 体量核对

- 修改：`aimio-config` 的 Theme、`aimio-app` 的 boot/tokens/settings、i18n 文案 1 条。
- 测试：config 30 例、tokens 2 例、workspace 全量通过（lib 175 / layout 37）。
- 文档：Phase-5 合同与设计稿已在上一轮定稿；本报告新增。

## 已知问题与风险

- 主题默认从 Light 改为 System：新用户/缺 `theme` 字段的旧配置会跟随系统；显式 light/dark
  的配置不变。CHANGELOG 已注明。
- 阅读区固定像素（页边距、表格行高）不随系统文本缩放；150% 下的裁切风险待实机看。
- 设置页主题三档的视觉走查未做。

## 下一步

1. 实机验证系统外观跟随与三档切换。
2. 开始 i18n Fluent 迁移（W1 安装与文案、W2 逻辑层解耦、W3 配置/测试）。
3. 补文本缩放 150% 下的阅读区走查。
