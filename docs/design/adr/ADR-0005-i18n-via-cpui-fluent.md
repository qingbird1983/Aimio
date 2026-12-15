# ADR-0005：i18n 迁到 cpui 官方 Fluent

- 状态：被 [ADR-0008](ADR-0008-i18n-crate-aligned-with-winc-plinth.md) 取代
- 日期：2026-12-15
- 关联：[research/14](../research/14-reading-layout-scroll-i18n-theme.md) §2.7/§3 D6 ·
  [Phase-5 合同](../plans/phase-5-i18n-theme.md) ·
  [specs/phase-5/00-i18n-fluent](../specs/phase-5/00-i18n-fluent.md) ·
  cpui `i18n.md`（路径见 `local/paths.md`） · standards/02（依赖准入）

## 背景

现状是两套并行机制：自研 `aimio-i18n`（零依赖 `Text` 枚举 + `tr`/`fill`）负责应用文案，
cpui `Locale` 只负责框架内建文案。设置页切换语言要同时改 `config.language`、`app.locale`、
`ui.set_locale`；语言列表写死中/英；没有 Fluent 的变量/复数/属性/回退；`aimio-translate`
逻辑层直接依赖界面文案表，无法独立本地化。

cpui 0.3 提供可选 `i18n` feature：Fluent `.ftl`、`Translations::install/add/check`、`t!`、
`ui.set_language`、`cpui::i18n::languages()`，并让框架文案随安装语言自动切换。

## 决策

1. **应用文案统一走 cpui Fluent**：启用 `cpui` 的 `i18n` feature；`aimio-app` 内嵌
   `locales/zh-CN/*.ftl` 与 `locales/en-US/*.ftl`；启动 `Translations::install()`；
   渲染处用 `t!`；切换语言用 `ui.set_language(tag)`，列表用 `languages()`。
2. **源语言为 zh-CN**（产品主语言；缺失文案回退中文），en-US 为第二语言。
3. **逻辑层不产出界面文案**：`ProviderError` 保留结构化变体，UI 层用 `t!` 映射；
   `aimio-translate::view` 的占位提示改为结构化行或固定 token，由 UI 层本地化；
   `FreeSource::label(locale)` 改为固定品牌名。
4. **`aimio-i18n` 收缩后删除**：先解除 `aimio-translate` 依赖，再删 crate、workspace 成员、
   架构文档与 standards/01 表项；迁移完成前禁止新增该 crate 的界面文案。
5. **配置只存语言 tag**（或枚举映射 tag），不再在应用层维护 `app.locale`。

## 备选与否决理由

- **保留自研枚举，仅补 `Locale` 与语言列表**：两套机制继续并行，新增语言要改三处；
  没有复数/属性/变量/回退，框架文案与应用文案无法统一；不采纳。
- **运行时加载外部 `.ftl`**：需要文件监控与错误回退，当前无产品需求；先编译期内嵌。

## 后果

- `cpui` 编译启用 `i18n`，引入 Fluent 依赖闭包（cpui 的 optional dependency，不新增直接依赖）；
  编译时间与二进制略增。
- 文案调用点机械迁移量较大（shell/settings/workspace/preview/translate）；用
  `Translations::check()` + 全仓 grep `aimio_i18n` 守住完整性。
- Fluent catalog 是进程级全局；语言相关测试集中在同一测试函数内，避免并行互相覆盖。
- 与新语言（zh-TW/ja/ko）后续兼容：只需新增 `.ftl` 与设置页语言名映射，不再改调用点。
