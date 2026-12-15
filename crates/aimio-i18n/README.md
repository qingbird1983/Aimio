# aimio-i18n

界面文案的多语言支持：Fluent 语法的编译期 catalog。零 UI、零网络。

- 何时读：改界面文案、加语言、或排查 `t!` 取不到文案时。

## 结构

```text
crates/aimio-i18n/
├─ locales/
│  ├─ zh-CN/   common menu workspace editor preview settings commands errors
│  └─ en-US/   （同名区域文件）
├─ src/
│  ├─ lib.rs      查表、`t!` 宏、`tr`（动态 id）、语言切换
│  ├─ locale.rs   Locale / LocaleChoice（auto / 固定语言）
│  ├─ catalog.rs  区域文件清单（include_str!）
│  └─ tests.rs    两语言 id 与变量一致性、切换行为
└─ build.rs       locales/ 变动时重新编译
```

- 源语言 `zh-CN`：其他语言缺消息时回退中文；再缺则返回 id 本身（不会空白）。
- 文案 id 形如 `<区域>-<kebab-case>`（`settings-language`、`preview-code-copy`）。
- 区域文件头用 `##` 注释分组；可用 Fluent 的平台分支 `{ $platform -> ... }` 与复数选择。

## 用法

```rust
use aimio_i18n::t;

ui.text(t!("menu-save"));                       // &'static str
ui.text(t!("workspace-gallery-item-count", count = n)); // String
```

宏只接受字面量 id；id 来自变量（菜单项、快捷键、模型商）时用 `aimio_i18n::tr(id)`。

## 加语言

1. `locale.rs`：加 `Locale` 变体，并同步 `COUNT`、`ALL`、`tag`、`native_name`。
2. `locales/<tag>/`：复制一份区域文件并翻译。
3. 跑 `cargo test -p aimio-i18n`（id 集合、变量、语法一致性）。
