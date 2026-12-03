# xtask

开发自动化（standards/01 §2）：样本文档生成 / 性能预算判定。**不进入发布产物。**

## 用途

- `cargo xtask samples`：生成验收样本文档到 `tmp/samples/`（gitignore 的临时产物）。
  - `sample.md`：中英混排、粗体 / 斜体 / 行内代码 / 链接 / 删除线、任务列表、表格（含对齐）、
    围栏代码块、引用、脚注、图片（SVG 以 data URL 内联，样本自包含）。
  - `long.md`：≥ 10 万字符的长文（重复的 GFM 块单元），用于滚动预算验收。
- `cargo xtask bench`：性能预算判定（滚动 / 按键响应）——Q-008 交付。

## 安装 / 用法

经 `.cargo/config.toml` 的 alias 调用：

```bash
cargo xtask samples
cargo xtask bench
```

## 测试

```bash
cargo test -p xtask            # 样本长度、覆盖块、base64 向量三项自检
```

## 依赖边界

零依赖（std 足够）；不依赖任何 `loommd-*` crate，避免自动化与产品代码耦合。
