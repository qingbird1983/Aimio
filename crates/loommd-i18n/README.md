# loommd-i18n

界面文案多语言（Q-008 交付）。零依赖的类型安全文案表。

## 用途

- `Text` 枚举穷尽全部界面文案，`tr(locale, text)` 按语言取文案（当前 `zh-CN` / `en-US`）。
  每种语言一个穷尽 `match`——**任何语言漏译在编译期报错**，不需要运行时回退链。
- 带参数的文案在模板里写 `{name}` 占位符，由 `fill(template, args)` 替换；语序由各语言自己决定。
- `ALL` 列出全部变体（由宏与枚举同时生成，永远一致），供一致性测试遍历。
- 只管界面文案：文档内容与译文目标语言不受影响。

```rust
use loommd_i18n::{Locale, Text, fill, tr};

assert_eq!(tr(Locale::ZhCn, Text::TranslateAll), "翻译全文");
assert_eq!(tr(Locale::EnUs, Text::TranslateAll), "Translate all");
assert_eq!(
    fill(tr(Locale::EnUs, Text::TranslateDone), &[("done", "3"), ("total", "16")]),
    "Translated 3/16"
);
```

界面语言来自配置文件（`%APPDATA%\LoomMD\config.json` 的 `language` 字段），启动时生效。

## 安装 / 用法

workspace 内依赖：`loommd-i18n = { workspace = true }`；单独构建 `cargo build -p loommd-i18n`。

## 测试

```bash
cargo test -p loommd-i18n
```

一致性测试覆盖：两语言都非空、逐条不相同、**占位符集合跨语言一致**、占位符名只含标识符字符。

## 依赖边界

零依赖、零 UI（standards/01 §2）。使用方：`loommd-app`（全部界面文案）与
`loommd-translate`（对照视图提示与 provider 错误文案）。
不引入 fluent-bundle 的理由见 standards/02 附录 A「已否决」与 roadmap §4 决策日志。
