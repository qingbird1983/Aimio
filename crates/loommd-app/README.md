# loommd-app

应用层：窗口与 gpui-kit 组件组装——编辑器 / 预览 / 对照视图 / 翻译界面。Q-005 ~ Q-007 交付（当前为 Q-001 空壳）。

## 用途

- 三视图主窗口：源码编辑（gpui-kit `Editor`）/ 预览（`TextView`）/ 分屏；`h_resizable` 嵌套三栏。
- 逐段对照视图（本项目唯一重 UI 自研点）；翻译进度与错误反馈；设置页。

## 安装 / 用法

workspace 内依赖：`loommd-app = { workspace = true }`；可执行入口在 `loommd/`（`cargo run -p loommd`）。

## 测试

```bash
cargo test -p loommd-app
```

## 依赖边界

组合 `loommd-md` / `loommd-translate` / `loommd-config` / `loommd-i18n` + `gpui-kit`。
**gpui-kit 的接触面收在本 crate**——其余 crate 保持零框架依赖，升级 gpui-kit 时只核对本层（方案 §6）。
（空壳阶段 Cargo.toml 暂未挂依赖，随 Q-005 ~ Q-007 真正使用时挂入；gpui-kit 版本线登记在根 Cargo.toml。）
