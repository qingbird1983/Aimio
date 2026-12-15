# Phase-5 阶段进度报告

- 日期：2026-12-16
- 本阶段目标（一句话）：界面文案统一到 Fluent catalog（自建 `aimio-i18n`，对齐 Winc/plinth），
  主题切换统一到官方 themes/Appearance。

## 完成了什么

### i18n：独立 Fluent catalog（ADR-0008）

- **crate 与目录**：新建 `crates/aimio-i18n`（`lib.rs` / `locale.rs` / `catalog.rs` /
  `tests.rs` / `build.rs`），文案在 `locales/{zh-CN,en-US}/{common,menu,workspace,editor,
  preview,settings,commands,errors}.ftl`，编译期嵌入。
- **宏与查表**：`t!("id")` 返回 `&'static str`（按语言静态槽）；带参数返回 `String`
  （Fluent 变量与复数/平台选择）；动态 id 用 `aimio_i18n::tr(id)`；缺消息回退 zh-CN，
  再缺返回 id。
- **id 与区域**：旧 CamelCase id 全部改为 `<区域>-kebab-case`，按语义拆到 8 个区域文件；
  文件头 `##` 注释分组。平台相关文案用 `$platform`（回收站/废纸篓），数量文案用复数。
- **语言选择**：`Locale { ZhCn, EnUs }` + `LocaleChoice { Auto, Fixed }`；
  `matching` / `system()` 跟随系统首选语言（`sys-locale`）。
- **配置**：`config.language` 改存 `LocaleChoice`（`auto` / `zh-CN` / `en-US`，默认 auto）；
  旧值原样读入；未知值回退 auto。
- **cpui 桥接**：关闭 cpui `i18n` feature；启动 `Options::locale`、运行时 `ui.set_locale`
  与 `aimio_i18n::set_locale` 同步；`crates/aimio-app/src/i18n.rs` 只保留语言应用与
  provider 错误映射。
- **逻辑层解耦（保留）**：`ProviderError` 结构化；译文未译提示用 token，UI `localize_row`
  替换；`FreeSource::display_name`。
- **测试**：crate 内两语言 id 集合/变量一致、切换与动态 id；app 集成 `tests/i18n.rs`；
  离屏入口固定中文，避免随机器语言漂移。

### 主题：官方 themes + Appearance

- 启动 `Options::themes(light, dark)` + `Options::appearance(config.theme)`；
  `config.theme` 增加 `system`（默认），设置页三档，运行时 `ui.set_appearance`。
- `reduce_motion` 同时重建亮/暗两套主题；阅读区明暗统一取 `ui.theme().is_dark()`。
- 旧配置 `light` / `dark` 原样读入，行为不变。

## 未完成

- **实机验收**：语言切换、Auto 跟随系统、系统亮暗跟随、150% 文本缩放走查。
- 未新增第三种语言（流程已写在 crate README）。
- `common-trash` 等平台分支目前只在 Windows 路径被实际看到，其他平台文案未实机核对。

## 验收场景执行结果

| 场景 | 结果 | 说明 |
|---|---|---|
| A1 两语言 id/变量一致 | passed | `cargo test -p aimio-i18n` |
| A2 中/英切换同帧一致、重启保持 | 单测 passed / 实机 not run | `tests/i18n.rs`；`ui.set_locale` 同步框架文案 |
| A3 语言列表来自 `LocaleChoice::ALL` | passed | 设置页 Auto + 各语言原写法 |
| A4 Auto 跟随系统首选语言 | 单测 passed / 实机 not run | `Locale::system()`；需切系统语言目测 |
| A5 文本缩放 | 部分 passed | 字号/行高随 cpui 缩放；固定间距与表格需目测 |
| A6 减少动效 | 单测 passed / 实机 not run | 两套主题 `motion=0` |
| A7 旧配置兼容 | passed | light/dark、zh-CN/en-US 读入不变 |
| A8 逻辑层不依赖界面文案 | passed | `aimio-translate` 不依赖 i18n crate |
| A9 全量回归 | passed | `cargo test --workspace --locked` 全绿 |

## 体量核对

- 新增：`crates/aimio-i18n`（库约 400 行，区域文案 8×2 个文件）、`crates/aimio-app/src/i18n.rs`。
- 删除：旧 `Text` 枚举与 zh/en 表、`fill`、`app.locale` 的取文案职责、cpui `i18n` feature。
- 修改：全部文案调用点改 `t!` / `tr`；`aimio-config` 语言字段改 `LocaleChoice`；
  设置页语言列表与切换；离屏入口固定中文。
- 门禁：`cargo test --workspace --locked`、fmt、clippy `-D warnings`、check-size、check-secrets。

## 已知问题与风险

- **后台线程取文案的时点**：设置页探测在后台线程调用 `provider_error`，按错误产生时的
  语言渲染；显示时若已切语言仍是旧文案。概率低，登记为已知限制。
- **动态 id 缓存**：`tr` 的按语言缓存只增不减，数量有限（菜单/快捷键/模型商）。
- **`.ftl` 语法错误**：crate 测试解析全部文件；改文案后必须跑 `cargo test -p aimio-i18n`。
- **配置未知语言值**回退 `auto`，不会报坏配置。
- 150% 文本缩放下的阅读固定像素（页边距、表格行高）尚未逐项核对。

## 下一步

1. 所有者实机验收 A2/A4/A5/A6（语言切换、Auto/系统语言、系统外观、150% 缩放、减少动效）。
2. 视觉走查设置页语言/主题三档的长英文文案是否截断。
3. Phase-5 收尾后更新 roadmap 为已验收。
