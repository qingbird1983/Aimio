# Phase 5：i18n 与主题对齐官方机制（自建 Fluent catalog + cpui themes/Appearance）

> 本文件是阶段的**范围合同**：做/不做清单与验收场景一经定稿即约束实现。
> 关联调研：[research/14](../research/14-reading-layout-scroll-i18n-theme.md)（已定稿）。

- 状态：已实施（2026-12-16；代码与门禁完成，待所有者实机验收）
- 日期：2026-12-15
- 关联：[roadmap](../roadmap/00-roadmap.md) §1 ·
  [Phase-4 合同](phase-4-reading-layout-scroll.md) · cpui `i18n.md` / `theming.md`（路径见 `local/paths.md`）

## 1. 目标

把界面文案统一到自建 `aimio-i18n` 的 Fluent catalog（格式对齐 Winc/plinth：独立 crate、
`locales/<tag>/<区域>.ftl`、`t!` 返回 `&'static str` / `String`、`Locale` / `LocaleChoice`，
见 ADR-0008）；把主题切换统一到官方 `Options::themes` + `Appearance` + `ui.set_themes`
（含跟随系统与文本缩放），删除/收缩自研的平行机制。

## 2. 范围

### 做

- W1 i18n crate 与文案迁移：新建 `crates/aimio-i18n`（Fluent catalog、`t!`/`tr`、
  `Locale`/`LocaleChoice`）；`locales/` 按区域拆中英 `.ftl`；调用点统一 `t!`/`tr`；
  设置页语言列表来自 `LocaleChoice::ALL`。
- W2 逻辑层解耦：`aimio-translate` 不依赖 i18n crate；错误结构化，由 `aimio-app` 映射。
- W3 配置：`config.language` 存 `LocaleChoice`（默认 `auto`）；`config.theme` 增加
  `System`；旧 `zh-CN`/`en-US`、`light`/`dark` 原样兼容（版本不升）。
- W4 主题机制：`Options::themes(light, dark)` + `Options::appearance`；设置页主题三档
  （跟随系统/亮/暗）；运行时 `ui.set_themes` / `ui.set_appearance`；`reduce_motion` 同时作用于两套主题。
- W5 阅读区主题跟随：阅读色板从 `ui.theme().is_dark()` 取；阅读排版字号/行高接入
  `Theme` 的文本缩放（视觉基准按 1.0 倍保持）。
- W6 测试：crate 内两语言 id/变量一致性；语言切换后的关键文案；亮暗/跟随系统/文本缩放
  的离屏截图与实机目测。

### 不做（明确排除）

- 新增语言（本阶段仍只装中/英；zh-TW/ja/ko 需产品确认后另立 Q）。
- 布局镜像/RTL（cpui 官方尚未支持，`i18n.md` §5 已说明）。
- 自定义主题文件/主题编辑器；只做官方 Theme 调整入口。
- 文档阅读色板（飞书视觉基准）改版；只改明暗来源与缩放接入。
- 字体替换、图标替换、品牌视觉调整。
- 新网络能力；除 Fluent 运行时（`fluent-bundle` / `unic-langid` / `sys-locale`）外不新增第三方 crate。

## 3. 交付形态与完成度

| 交付物 | 完成度等级 | 说明 |
|---|---|---|
| i18n crate、配置、逻辑层解耦 | 功能完成 | 两语言 id/变量一致；语言切换只走一条路径 |
| 设置页语言/主题三档、系统跟随 | **L2 精修** | 切换即时生效、重启保持、框架文本同步 |
| 阅读区文本缩放 | L1 可用~L2 | 150% 下不溢出、不裁切；视觉基准 1.0 不变 |

## 4. 开工前置条件

- Phase-4 已验收（阅读几何与字号入口稳定，避免两阶段同时改排版）。
- 参考实现（Winc/plinth 的 i18n crate）格式已读；`.ftl` 文案清单从现有 `Text` 枚举导出并核对
  （含参数/复数/平台）。
- 旧配置样本（v6，light/dark + zh-CN/en-US）用于迁移测试。

## 5. 交付物

| 类别 | 清单 |
|---|---|
| 代码 | `crates/aimio-i18n`、设置页语言/主题、`boot.rs` Options、`aimio-config` 语言字段、`aimio-translate` 错误结构、`preview/document_theme` 缩放入口 |
| 文档 | [specs/phase-5/00-i18n-fluent.md](../specs/phase-5/00-i18n-fluent.md)、[01-theme-appearance.md](../specs/phase-5/01-theme-appearance.md)、`report.md` |
| 其他 | 两语言一致性测试、配置兼容测试、语言/主题截图 |

## 6. 验收场景（结果记入 report.md）

- [ ] **A1 文案完整性**：所有 `.ftl` 中英 id 一致、变量一致（crate 测试）。
- [ ] **A2 语言切换**：设置页切到 English → 应用文案 + 框架文案（对话框/编辑菜单）同帧
      切英文；切回中文同样；重启保持。
- [ ] **A3 语言列表**：设置页列表来自 `LocaleChoice::ALL`（跟随系统 + 各语言自身名称）。
- [ ] **A4 系统外观**：`System` 档下切换 Windows 亮/暗 → 界面 + 阅读区同帧跟随；亮/暗档
      不受系统影响。
- [ ] **A5 文本缩放**：系统文本缩放 150% → 阅读区标题/正文/行高放大，不溢出、不裁切；
      1.0 倍视觉基准不变。
- [ ] **A6 减少动效**：`reduce_motion` 切换后主题过渡与阅读滚动动画同时关闭；重启保持。
- [ ] **A7 迁移兼容**：旧配置（light/dark、zh-CN/en-US）读入不丢失其它字段；未知语言回退 auto。
- [ ] **A8 回归**：`cargo test --workspace --locked`、fmt、clippy、check-size、check-secrets
      全绿；Phase-4 滚动/目录/译文排版无回归。
- [ ] **A9 实机目测【一票否决】**：语言/主题/缩放切换由所有者实机确认。

## 7. 依赖与风险

- 启用 cpui `i18n` feature 会引入 Fluent 依赖（cpui 的 optional dependency，不新增第三方
  直接依赖）；编译时间/二进制体积略增。
- 风险：文案调用点数量大 → 机械迁移 + `check()` + 分批提交；配置 schema 迁移 → v7 迁移
  测试；Fluent 全局 catalog 在并行测试中互相影响 → 语言相关测试集中串行；删除
  `aimio-i18n` 触及 `aimio-translate` 测试 → 分两步（先结构化错误，再删依赖）。
