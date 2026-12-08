# ADR-0007：界面多语言采用零依赖类型安全文案表

- 状态：生效
- 日期：2026-12-04
- 关联：[standards/02 附录 A](../standards/02-coding.md) · [standards/04 §5](../standards/04-size-control.md)
- 取代：无
- 何时读：新增界面语言、修改 `aimio-i18n` 或评估引入国际化库前

## 背景

Aimio 需支持简体中文（`zh-CN`）与英文（`en-US`）两套界面文案，初期候选方案为引入 `fluent-bundle` + `unic-langid`。

## 决策

1. **`aimio-i18n` 不引入 `fluent-bundle` / `unic-langid`**，改用零依赖的类型安全文案表（`enum Text` + `tr(locale, text)`）。
2. 界面语言切换时同步调用 `gpui_kit::component::set_locale`（键名映射为 `zh-CN` / `en`）以对齐底层组件内置文案。

## 理由

- 界面文案规模较小且仅两种语言，Fluent 带来的 ICU 数据与解析器属于“为小功能引入大依赖”。
- Rust 枚举匹配可在编译期强制检查漏译，无需运行时回退链。

## 后果

- 积极：零额外编译负担，新增或修改文案绝不漏译。
- 修订触发：当支持语言超过 3 种，或出现复杂复数/性别/多变量插值语法需求时重开评估。
