# loommd-app

应用层：窗口与 gpui-kit 组件组装。Q-005 交付只读预览、Q-006 交付编辑器；Q-007 对照视图与翻译界面后续落地。

## 用途

- **主窗口**（Q-005 + Q-006）：左栏源码编辑（gpui-kit `Editor`：等宽 / 行号 / tree-sitter-markdown 高亮 /
  内置撤销重做），右栏预览（gpui-kit `TextView`：CommonMark + GFM，可滚动、可选中），`h_resizable` 两栏可拖动。
  打开文档后焦点在编辑器；编辑内容在停止输入 200ms 后同步进预览（防抖，见 P-003 坑 1）。
- 状态：空态（未打开文档）与错误态（读取失败）都给出"下一步做什么"的提示，不崩不白屏。
- 后续：逐段对照视图 / 翻译界面 / 设置页。

## 安装 / 用法

workspace 内依赖：`loommd-app = { workspace = true }`；可执行入口在 `loommd/`（薄壳，只调本 crate）：

```bash
cargo xtask samples                          # 没有现成文档时先生成样例
cargo run -p loommd -- tmp/samples/sample.md # 打开样例（GFM 全覆盖 + 内联图片）
cargo run -p loommd -- tmp/samples/long.md   # 10 万字长文（性能验收）
cargo run -p loommd                          # 不带参数：空态提示
```

快捷键（Windows）：撤销 `Ctrl+Z`、重做 `Ctrl+Y`。顶栏的「性能 HUD」开关打开 `gpui-fps` 读数
（帧率 / 帧耗时 / GPU / 内存），用于滚动与按键预算验收（滚动 ≤ 16.7ms、按键到出帧 ≤ 33ms，Q-002 定案）。

## 测试

```bash
cargo test -p loommd-app
```

## 依赖边界

组合 `gpui-kit` + `gpui-fps`（性能 HUD，验收读数用）；后续组合 `loommd-md` / `loommd-translate` /
`loommd-config` / `loommd-i18n`。**gpui-kit 的接触面收在本 crate**——其余 crate 保持零框架依赖，
升级 gpui-kit 时只核对本层（standards/01 §2）。
