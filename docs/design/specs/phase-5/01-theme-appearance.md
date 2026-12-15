# Phase 5 / W4-W5：主题与外观对齐 cpui 官方机制

- 状态：定稿（2026-12-15）
- 日期：2026-12-15
- 关联：[phase-5 合同](../../plans/phase-5-i18n-theme.md) ·
  [00-i18n-fluent](00-i18n-fluent.md) ·
  [research/14](../../research/14-reading-layout-scroll-i18n-theme.md) §2.8 ·
  cpui `theming.md`（路径见 `local/paths.md`）

## 背景

现状：

- `config.theme` 只有 `Light` / `Dark`，没有“跟随系统”；
- `boot.rs` 用 `Options::theme(app_theme(dark, …))`，设置页用 `ui.set_theme(...)`，
  都是把亮/暗合成为**一套**主题，系统切换无从跟随；
- `ui/tokens.rs::app_theme` 只对字号用了 `with_font_size`，其余 `secondary` / `radius_*` /
  `row_height` / `motion` 直接改字段；没有用官方 `with_radius` / `with_base_color` 等入口；
- 阅读区明暗已从 `ui.theme().is_dark()` 取，但阅读排版是固定像素常量，不随系统文本缩放；
- `reduce_motion` 重建单一主题，方向正确但会抹平亮/暗差异。

## 目标

- 应用提供亮/暗两套主题，`Appearance::System` 跟随系统；设置页三档（跟随系统/亮/暗）。
- 运行时切换只走官方 `ui.set_themes` + `ui.set_appearance`；`reduce_motion` 同时作用于两套。
- 主题定义尽量走官方入口，保留的产品差异有注释与单测。
- 阅读区明暗跟随 `ui.theme().is_dark()`；阅读排版文本尺寸随 `Theme::text_scale` 缩放，
  页边距/图标等固定长度不缩放（官方 `theming.md` §6.3）。

不覆盖：自定义主题文件/主题编辑器、文档色板改版、字体替换、图标主题。

## 方案

### D1 配置与启动

`aimio-config`：

```rust
pub enum Theme { System, Light, Dark }   // Default = System
```

- serde 仍用 `"system" | "light" | "dark"`；旧配置的 `light`/`dark` 原样读取。
- 没有 `theme` 字段的旧配置迁移后得到 `System`；在 CHANGELOG 说明默认行为变化
  （新用户/旧缺字段跟随系统）。
- schema 版本升到 v7（与 Phase-5 的 language tag 同一批迁移；都只增不改旧值语义）。

`boot.rs`：

```rust
cpui::run(
    Options::new(APP_NAME)
        .themes(
            tokens::app_theme(false, config.reduce_motion),
            tokens::app_theme(true, config.reduce_motion),
        )
        .appearance(config.theme.into())
        // …
)
```

`Theme -> Appearance` 映射：`System → Appearance::System`、`Light → Appearance::Light`、
`Dark → Appearance::Dark`。

### D2 主题定义（`ui/tokens.rs`）

```rust
pub(crate) fn app_theme(dark: bool, reduce_motion: bool) -> Theme {
    let base = if dark { Theme::dark() } else { Theme::light() }
        .with_font_size(13.0)     // 界面基准；文档正文走 document_theme
        .with_radius(8.0);        // 控件 8；若派生 small/large 与视觉基准不符，见下
    Theme {
        secondary: Color::hex(if dark { 0x2a2a2e } else { 0xf4f4f5 }),
        // 保留原版差异：视觉基准要求 4 / 12 与行高 30；with_radius 派生值不同时按字段覆盖。
        radius_sm: 4.,
        radius_lg: 12.,
        row_height: 30.,
        motion: if reduce_motion { 0.0 } else { base.motion },
        ..base
    }
}
```

- 先核对 `with_radius(8.0)` 的 `radius_sm` / `radius_lg` 派生值；等于 4/12 就删掉字段覆盖，
  不等则保留并注释“视觉基准优先”。
- `secondary` 保留字段（原版差异）；不需要 `with_accent`（主色沿用 cpui 默认）。
- `reduce_motion` 只改 `motion`，两套主题分别用 `dark=false/true` 构造。
- 单测：亮/暗两套的 `is_dark`、字号 13、圆角/行高、`motion` 开关；不再断言“单一主题”。

### D3 设置页

外观区主题行：

```text
segmented: [跟随系统, 亮色, 暗色]   // Theme::System/Light/Dark
```

变更时：

```rust
app.config.theme = next;
ui.set_appearance(next.into());
save_config(app);
```

`reduce_motion` 开关变更时：

```rust
ui.set_themes(
    tokens::app_theme(false, reduce),
    tokens::app_theme(true, reduce),
);
```

- 不再调用 `ui.set_theme`（单一主题）。
- 主题/语言/缩放的框架内建文本随 `ui.set_locale` 切换（与 `aimio-i18n` 同步）；设置页文案走 `t!`。
- 亮/暗切换不需要重启；颜色过渡由 `theme.motion` 控制（官方 §5.3）。

### D4 阅读区跟随与文本缩放

- 明暗：所有阅读/缩略渲染入口统一从 `ui.theme().is_dark()` 取；禁止从 `config.theme`
  推断（System 下会错）。现有 `panes.rs` 已正确，检查 `gallery` / `thumb` / `document_theme`
  调用点并统一。
- 文本缩放：

```rust
pub(crate) fn scaled(theme: &Theme) -> Typography {
    let s = theme.text_scale;                 // 系统文本缩放（1.0 基准）
    TYPOGRAPHY.scaled_text(s)                 // 只缩放字号/行高/表格行高/块间距的文本部分
}
```

- `Typography::scaled_text` 只缩放文本相关字段：`body.size/line_height`、`headings`、
  `title_h1`、`code.size/line_height`、`table.line_height/row_height`、`caption_size` 等；
  `page.margin_x/top/bottom`、图标、圆角、边框不缩放（官方 §6.3）。
- 阅读入口（`reading_body` / 译文视图 / 宫格缩略）取一次 `&Typography` 传给渲染；
  逐步替换直接读 `TYPOGRAPHY` 常量的调用点。允许先覆盖正文/标题/表格行高，其他项在
  report 登记剩余；但 A5 验收的正文/标题/行高必须通过。
- `md_window::estimate` 使用同一份缩放后的规格，避免缩放后高度估计偏低。
- 1.0 倍时 `scaled_text(1.0)` 必须逐字段等于 `TYPOGRAPHY`（单测锁定视觉基准不变）。

### D5 测试

- `app_theme`：亮/暗 `is_dark`、字号、圆角/行高、`reduce_motion` 两套均为 0。
- 配置迁移：旧 v6（light/dark、zh-CN/en-US）读入后 theme/language 正确，其它字段不丢；
  保存为 v7。
- 离屏截图：亮/暗两套 + 150% 文本缩放下的阅读页，正文/标题/表格不溢出。
- 实机：Windows 设置切换亮/暗，System 档下界面与阅读区同帧跟随；三档手动切换。

## 数据与接口

```rust
// aimio-config
pub enum Theme { System, Light, Dark }   // Default = System
impl From<Theme> for cpui::Appearance { /* ui 层实现，config 不依赖 cpui */ }

// ui/tokens.rs
pub(crate) fn app_theme(dark: bool, reduce_motion: bool) -> Theme;
pub(crate) fn appearance(theme: Theme) -> cpui::Appearance; // 放 ui 层，避免 config 依赖

// preview/document_theme.rs
pub(crate) fn scaled(theme: &cpui::Theme) -> Typography;
```

- `config` 不依赖 cpui（红线）；`Theme -> Appearance` 映射放在 `aimio-app`。
- 阅读色板 `colors(is_dark)` 保持签名；调用方传 `ui.theme().is_dark()`。

## 验收

- A4：System 档跟随系统亮/暗；亮/暗档不跟随。
- A5：150% 文本缩放下正文/标题/行高放大、不溢出；1.0 倍截图与基准一致。
- A6：`reduce_motion` 同时关闭主题过渡与阅读滚动动画；重启保持。
- A7：旧配置迁移不丢字段。
- 单测：`app_theme`、`scaled_text(1.0) == TYPOGRAPHY`、配置迁移。

## 风险

| 风险 | 缓解 |
|---|---|
| `with_radius` 派生值与视觉基准不符 | 先核对源码；不符则保留字段覆盖并注释理由 |
| 默认改为 System 改变现有用户观感 | CHANGELOG 说明；旧配置显式 light/dark 不受影响 |
| 阅读排版常量分散，缩放大改 | 先抽 `scaled` + 入口传参；按正文/标题/表格优先级覆盖，剩余登记 |
| `Theme` 新变体影响反序列化/测试 | v7 迁移测试覆盖旧值；`Theme::default()` 明确为 System |
| System 下阅读区明暗仍读 config | 全仓 grep `config.theme` 的渲染用途，统一改 `ui.theme().is_dark()` |
