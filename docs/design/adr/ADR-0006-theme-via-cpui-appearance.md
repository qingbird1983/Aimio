# ADR-0006：主题与外观走 cpui 官方 themes/Appearance

- 状态：生效
- 日期：2026-12-15
- 关联：[research/14](../research/14-reading-layout-scroll-i18n-theme.md) §2.8/§3 D7 ·
  [Phase-5 合同](../plans/phase-5-i18n-theme.md) ·
  [specs/phase-5/01-theme-appearance](../specs/phase-5/01-theme-appearance.md) ·
  cpui `theming.md`（路径见 `local/paths.md`）

## 背景

现状用 `Options::theme(app_theme(dark, …))` 与 `ui.set_theme(...)`，把亮/暗合成为**一套**
主题；`config.theme` 只有 Light/Dark，没有“跟随系统”；`app_theme` 只对字号用了
`with_font_size`，其余直接改字段；`reduce_motion` 通过重建单一主题实现；阅读区排版是固定
像素，不随系统文本缩放。

cpui 官方机制是两套主题 + `Appearance`：`Options::themes(light, dark)`、
`Options::appearance`、`ui.set_themes` / `ui.set_appearance`；`Appearance::System` 跟随系统
并随系统切换。主题调整有 `with_base_color` / `with_accent` / `with_font_size` /
`with_radius` / `compact` 等入口；文本尺寸随 `Theme::text_scale` 缩放。

## 决策

1. **提供亮/暗两套主题**：`Options::themes(app_theme(false, …), app_theme(true, …))`；
   运行时 `ui.set_themes`；不再用 `Options::theme` / `ui.set_theme` 合成单一主题。
2. **`config.theme` 增加 `System` 并作为默认**；`Options::appearance` 映射
   `System/Light/Dark`；设置页三档；旧配置显式 light/dark 语义不变。
3. **主题定义优先走官方入口**：`with_font_size`、`with_radius`；`with_radius` 派生值与
   visual-baseline 不符时保留字段覆盖并注释理由；`secondary`/`row_height` 等原版差异保留。
4. **`reduce_motion` 同时作用于两套主题**（只改 `motion`，不合并亮暗）。
5. **阅读区明暗统一从 `ui.theme().is_dark()` 取**；文档色板（飞书视觉基准）保持独立，
   不并入 cpui `Theme`。
6. **阅读排版文本尺寸接入 `Theme::text_scale`**：字号/行高/表格行高按 scale 缩放，
   页边距/图标/圆角等固定长度不缩放；1.0 倍保持视觉基准。

## 备选与否决理由

- **保持单一主题、只改 `set_themes` 入口**：无法跟随系统，`reduce_motion` 仍会抹平亮暗；
  不采纳。
- **自绘外观/主题文件系统**：产品无此需求，且与 cpui 内建组件样式分叉；不采纳。
- **把阅读色板并入 `Theme`**：飞书阅读视觉是产品基准，混入 UI 主题会让系统亮暗切换改变
  阅读排版语义；保留独立色板，只让明暗来源跟随 `ui.theme()`。

## 后果

- 配置 schema 升到 v7：`theme` 增加 `system`，语言存 tag；旧 v6 迁移测试覆盖。
- 默认从 Light 改为 System：新用户/缺字段配置跟随系统，CHANGELOG 说明；显式 light/dark
  的旧配置不受影响。
- 阅读排版从 `TYPOGRAPHY` 常量改为入口按 `text_scale` 缩放的一份规格；布局估计与绘制
  共用同一份，避免缩放后高度错位。
- 主题过渡由 `theme.motion` 控制；`reduce_motion` 下颜色/动画即时切换。
