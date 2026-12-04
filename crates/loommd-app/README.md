# loommd-app

应用层：窗口与 gpui-kit 组件组装。Q-005 交付只读预览、Q-006 交付编辑器、Q-007 交付翻译界面与对照视图。

## 用途

- **主窗口**（Q-005 + Q-006）：左栏源码编辑（gpui-kit `Editor`：等宽 / 行号 / tree-sitter-markdown 高亮 /
  内置撤销重做），右栏预览（gpui-kit `TextView`：CommonMark + GFM，可滚动、可选中），`h_resizable` 两栏可拖动。
  打开文档后焦点在编辑器；编辑内容在停止输入 200ms 后同步进预览（防抖，见 P-003 坑 1）。
- **翻译界面**（Q-007）：顶栏「翻译全文 / 中断翻译」与「导出译文」；状态栏显示进度、失败段与结论。
  翻译在 `background_executor` 里跑同步 provider，结果逐段回 UI 线程写缓存并刷新视图。
- **对照视图**（Q-007）：右栏可切换 预览 / 逐段对照 / 仅译文 / 仅原文；未译段落给「翻译此段」链接
  （`loommd://translate/<键>`，由 `TextView::on_link_click` 拦截），只译该段。
- **保存**（Q-009）：`Ctrl+S` 或顶栏「保存」把编辑器内容写回原文件；有未保存改动时窗口标题加 `*`、
  状态栏显示「未保存」；关闭窗口时弹出「保存 / 不保存 / 取消」确认。保存是唯一会写原文的路径
  （翻译与导出只产出派生文件）。
- 状态：空态（未打开文档）与错误态（读取失败）都给出"下一步做什么"的提示，不崩不白屏；
  未配置 provider 时翻译入口禁用并在状态栏给出配置指引。
- 后续：设置页（provider / 主题 / i18n）。
- 模块：`boot.rs`（命令行参数、配置读取、provider 构建、文档载入）、`app.rs`（窗口与渲染）、
  `save.rs`（保存、未保存判定、关闭前确认）、`translate.rs`（单元重建、对照视图刷新、后台翻译任务、导出）。

## 安装 / 用法

workspace 内依赖：`loommd-app = { workspace = true }`；可执行入口在 `loommd/`（薄壳，只调本 crate）：

```bash
cargo xtask samples                          # 没有现成文档时先生成样例
cargo run -p loommd -- tmp/samples/sample.md # 打开样例（GFM 全覆盖 + 内联图片）
cargo run -p loommd -- tmp/samples/long.md   # 10 万字长文（性能验收）
cargo run -p loommd                          # 不带参数：空态提示
cargo run -p loommd -- tmp/samples/sample.md --mock-translator  # 无 API key 时演示翻译闭环
```

翻译需要 `LOOMMD_API_KEY` / `LOOMMD_BASE_URL` / `LOOMMD_MODEL`（OpenAI 兼容接口）；不配置时翻译入口禁用。
派生文件与原文同目录：译文缓存 `<文档>.zh.cache.json`、导出译文 `<文档>.zh.md`；翻译与导出永不写原文，
只有「保存」（`Ctrl+S` / 顶栏按钮）会把你的编辑写回原文件。

快捷键（Windows）：保存 `Ctrl+S`、撤销 `Ctrl+Z`、重做 `Ctrl+Y`。顶栏的「性能 HUD」开关打开 `gpui-fps` 读数
（帧率 / 帧耗时 / GPU / 内存），用于滚动与按键预算验收（滚动 ≤ 16.7ms、按键到出帧 ≤ 33ms，Q-002 定案）。

## 测试

```bash
cargo test -p loommd-app
```

## 依赖边界

组合 `gpui-kit` + `gpui-fps`（性能 HUD，验收读数用）+ `loommd-md` / `loommd-translate`；
后续组合 `loommd-config` / `loommd-i18n`。**gpui-kit 的接触面收在本 crate**——其余 crate 保持零框架依赖，
升级 gpui-kit 时只核对本层（standards/01 §2）。翻译闭环的实测坑见
`.agents/pitfalls/P-004-翻译闭环实测与编辑器-observe-噪声.md`。
