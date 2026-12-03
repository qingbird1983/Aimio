# xtask

开发自动化（standards/01 §2）：样本文档生成 / 性能预算判定。**不进入发布产物。**

## 用途

- `cargo xtask samples`：生成验收样本文档（中英混排、表格、代码块、任务列表、删除线、脚注、10 万字长文）——Q-005 交付。
- `cargo xtask bench`：性能预算判定（滚动 / 按键响应）——Q-008 交付。

## 安装 / 用法

经 `.cargo/config.toml` 的 alias 调用：

```bash
cargo xtask samples
cargo xtask bench
```

## 测试

```bash
cargo test -p xtask            # 自动化工具本身零逻辑，随 workspace 全量测试跑通即可
```

## 依赖边界

零依赖（std 足够）；不依赖任何 `loommd-*` crate，避免自动化与产品代码耦合。
