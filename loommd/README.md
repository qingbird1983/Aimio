# loommd

LoomMD 可执行入口（薄壳，只调 `loommd-app`——standards/01 §2）。

## 用途

- 唯一 bin target：解析命令行参数后调用 `loommd_app::run()`。

## 安装 / 用法

```bash
cargo build -p loommd
cargo run -p loommd            # Q-005 起接受 <文档.md> / <目录> 参数
```

## 测试

```bash
cargo test -p loommd           # 薄壳无逻辑，随 workspace 全量测试跑通即可
```

## 依赖边界

只依赖 `loommd-app`；不放业务逻辑。
