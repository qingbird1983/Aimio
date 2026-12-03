# loommd-translate

翻译域纯逻辑。Q-004 交付映射与缓存层，Q-007 交付 provider 与翻译闭环（当前为 Q-001 空壳）。

## 用途

- 块切分与内容哈希键；原文块 → 译文块映射；原文改动后的失效块判定。
- 可插拔 provider 抽象（首发 OpenAI 兼容 LLM）；译文缓存；重试与限流。

## 安装 / 用法

workspace 内依赖：`loommd-translate = { workspace = true }`；单独构建 `cargo build -p loommd-translate`。

## 测试

```bash
cargo test -p loommd-translate
```

> provider 测试一律用假实现（standards/01 §2 测试分层），**测试不发真实网络请求**。

## 依赖边界

依赖 `loommd-md`；零 UI；**网络只在此 crate**。HTTP 客户端选型（reqwest vs ureq，二选一）随 Q-002 定。
（空壳阶段 Cargo.toml 暂未挂依赖，随 Q-004 真正使用时挂入——空壳不挂未使用依赖。）
