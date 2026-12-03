# loommd-i18n

界面文案多语言。Q-008 交付（当前为 Q-001 空壳）。

## 用途

- 按 locale 提供界面文案；MVP 首轮中文单语，结构先就位。

## 安装 / 用法

workspace 内依赖：`loommd-i18n = { workspace = true }`；单独构建 `cargo build -p loommd-i18n`。

## 测试

```bash
cargo test -p loommd-i18n
```

## 依赖边界

零 UI（供 `loommd-app` 查询文案）。fluent-bundle / unic-langid 随 Q-008 按 standards/02 附录 A 准入后再加。
