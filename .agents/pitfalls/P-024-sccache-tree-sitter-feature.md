# P-024：sccache 在多个 tree-sitter feature 下无法 spawn rustc

- 状态：已确认
- 日期：2026-12-06
- 关联：Q-041（代码块语法高亮）

## 现象

`gpui-kit` 的 features 从 `tree-sitter-markdown` 扩到再加
`tree-sitter-javascript / -typescript / -python / -rust / -bash / -sql` 后，
`cargo build -p loommd` 失败，报错不是代码错误：

```text
sccache: encountered fatal error
sccache: error: failed to spawn Command { std: "...rustc.exe" ... } (exit code: 0xfffffffe)
```

## 原因

feature 一多，cargo 生成的 rustc 命令行（大量 `-L dependency=...`）超过 Windows
进程命令行的长度上限；sccache 作为 `RUSTC_WRAPPER` 转发这条命令时 spawn 失败。
不开 sccache 时同一个 rustc 命令由 cargo 直接执行（同样逼近上限），但能跑通。

## 处理

本次构建临时关闭 sccache：

```powershell
$env:RUSTC_WRAPPER=""
cargo build -p loommd
```

长期选项（按需）：

1. 减少同时启用的 tree-sitter 语言 feature（按文档实际语言取最小集合）。
2. 换用 `syntect` feature（纯 Rust 语法集，不增加 rustc `-L` 数量），但组件在
   同时开启 `tree-sitter` 时优先走 tree-sitter 分支，需评估。
3. 升级 sccache / 调整其配置，确认支持长命令行。

## 复发条件

再增加 tree-sitter 语言 feature、或 workspace 依赖数量继续增长时，会再次触发。
