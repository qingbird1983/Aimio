# loommd-config

配置与状态文件：provider / API key / 模型 / 主题等持久化。Q-008 交付（当前为 Q-001 空壳）。

## 用途

- 读写配置目录下的配置文件；API key 只存配置目录，**绝不入库**（方案 §2、验收 A7）。

## 安装 / 用法

workspace 内依赖：`loommd-config = { workspace = true }`；单独构建 `cargo build -p loommd-config`。

## 测试

```bash
cargo test -p loommd-config
```

## 依赖边界

零 UI、零网络。serde / serde_json 随 Q-004 按 standards/02 附录 A 准入后再加。
