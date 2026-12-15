# ADR-0008：界面文案用自建 `aimio-i18n`（Fluent catalog，对齐 Winc/plinth 格式）

- 状态：生效
- 日期：2026-12-16
- 关联：[ADR-0005](ADR-0005-i18n-via-cpui-fluent.md)（被本 ADR 取代）·
  [Phase-5 合同](../plans/phase-5-i18n-theme.md) ·
  [specs/phase-5/00-i18n-fluent](../specs/phase-5/00-i18n-fluent.md) ·
  参考实现 `Winc/crates/winc-i18n`、`plinth/crates/plinth-i18n`（格式与目录；Winc 为 GPL-3.0，
  只读不复制代码）

## 背景

ADR-0005 把界面文案交给 cpui 的 `i18n` feature（`Translations` + `cpui::t!` + `ui.set_language`）。
所有者要求按同机参考项目 **Winc / plinth** 的 i18n 格式实现：

- 独立 i18n crate（`locales/<tag>/<区域>.ftl`，编译期嵌入）；
- `t!` 宏按有无参数分别返回 `&'static str` / `String`，无参数走每语言静态槽；
- 显式的 `Locale` 枚举与 `LocaleChoice`（Auto / Fixed），支持系统首选语言；
- 文案 id 用 `<区域>-<kebab-case>`，区域文件按 `common/menu/workspace/editor/preview/settings/commands/errors` 划分；
- Fluent 的平台分支 `$platform` 与复数选择可用。

cpui 内置机制与这套格式在语言枚举、宏签名、文案组织上都不一致；继续并行会留下两套入口。

## 决策

1. **自建 `crates/aimio-i18n`**：依赖 `fluent-bundle`、`unic-langid`、`sys-locale`；
   代码结构对齐参考（`lib.rs` / `catalog.rs` / `locale.rs` / `tests.rs` / `build.rs`），
   实现独立编写。
2. **文案目录**：`crates/aimio-i18n/locales/{zh-CN,en-US}/{common,menu,workspace,editor,preview,settings,commands,errors}.ftl`；
   源语言 zh-CN，缺消息回退源语言。
3. **宏与查表**：`t!("区域-id")` 返回 `&'static str`；带参数返回 `String`；
   动态 id（菜单/快捷键/模型商等静态字符串）用 `aimio_i18n::tr(id)`。
4. **语言选择**：配置存 `LocaleChoice`（`auto` / `zh-CN` / `en-US`，默认 `auto`）；
   切换时 `aimio_i18n::set_locale`，并通过 `Options::locale` / `ui.set_locale` 同步
   cpui 框架内建文案；不启用 cpui `i18n` feature。
5. **保留 ADR-0005 的解耦成果**：`aimio-translate` 不产出界面文案（结构化错误、
   `UNTRANSLATED_TOKEN` / `TRANSLATE_THIS_TOKEN` 由 UI 替换、免费源品牌名）。
   与参考项目不同，逻辑层不直接引用 `t!`。

## 备选与放弃

- **继续用 cpui `Translations`**：与参考格式不一致；宏返回 `Message`，无法提供
  `&'static str` 的零分配常用路径；语言列表与配置枚举都绑在框架内。
- **复制 Winc 的 i18n crate**：许可证不允许（GPL-3.0，只读）；plinth 为 Apache-2.0，
  可复制但本仓按「格式对齐、实现自写」处理，减少后续同步负担。
- **运行时加载外部 `.ftl`**：当前无插件需求；先编译期嵌入，保持部署简单。

## 后果

- 新增/修改文案只改 `crates/aimio-i18n/locales/<tag>/*.ftl`；`aimio-i18n` 的测试校验
  两种语言的 id 集合与变量一致。
- 新增语言：加 `Locale` 变体、`COUNT`/`ALL`/`tag`/`native_name`，并补一套区域文件。
- `aimio-config` 依赖 `aimio-i18n` 只为存/读 `LocaleChoice`；i18n crate 零 UI、零网络。
- 文案 id 从 CamelCase 改为区域前缀 kebab；调用点统一 `t!` / `tr`。
- 已知限制：动态 id 的缓存按语言保存一份、首次查表泄漏一次（数量有限）；
  配置里未知语言值回退 `auto`。
