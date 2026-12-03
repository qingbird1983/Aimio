# loommd-md

Markdown → AST（块 / 行内 / 样式段）+ 原文偏移对照。Q-003 交付（当前为 Q-001 空壳）。

## 用途

- 解析 CommonMark + GFM（表格 / 任务列表 / 删除线 / 脚注）为块级 AST。
- 保留每个块的原文偏移：AST 节点 ↔ 原文字节范围可双向定位（译文对照映射的键）。

## 安装 / 用法

workspace 内依赖：`loommd-md = { workspace = true }`；单独构建 `cargo build -p loommd-md`。

## 测试

```bash
cargo test -p loommd-md
```

## 依赖边界

只依赖 Markdown 解析库（选型随 Q-003 定，见 standards/02 附录 A 与方案 §6）；零 UI、零网络、零框架依赖。
