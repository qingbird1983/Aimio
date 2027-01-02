# aimio-app

UI 层：cpui 0.5(CPU 渲染、immediate-mode)上的窗口 / 侧栏 / 宫格 / 预览编辑 / 译文 / 设置 /
菜单快捷键,以及 `aimio.exe` 的组装入口(`run()`)。cpui 接触面**全仓唯一**在本 crate。

## 用途

- 组装运行:加载配置(`aimio-config`)与文案(`aimio-i18n`),启动主窗口与事件循环。
- 文档工作区:打开 / 保存(原文仅由「保存」写回)、侧栏树、大纲、阅读呈现与统一基座滚动。
- 阅读/编辑呈现:Markdown 解析/排版/场景在核心 `aimio-markdown`;本层 `md_base/` 只做端口与 cpui 绘制适配、`preview/` 保留主题/字体/图片解码/公式与 Mermaid 引擎/lightbox 等共享支撑(旧预览回退路径已于 Phase-12 M4c-2 删除)。
- 翻译视图:翻译会话与译文对照展示(翻译逻辑在 `aimio-translate`,本层只做 UI 与会话编排)。
- 宫格:主页 / 资料库卡片、缩略图预取、转场、离开宫格后的空闲工作集回收（Q-166）。
- 设置:设置页、模型探测、配置写回(`%APPDATA%\Aimio`)。

## 用法

workspace 内依赖:`aimio-app = { workspace = true }`;唯一调用方是入口薄壳
[aimio-md](../../aimio-md/README.md)。

```bash
cargo run -p aimio-md            # 启动应用
cargo test -p aimio-app          # 单元 + Harness 离屏测试
cargo run -p aimio-app --example shot -- --page preview --path <文档> --out x.png
```

## 结构(领域分区,全貌见 architecture/02)

| 分区 | 职责 |
|---|---|
| `shell/` | 顶栏、菜单、快捷键、文件对话框、toast |
| `ui/` | token、通用控件、动效原语 |
| `workspace/` | 侧栏、文档（`Document::Viewer` 分派）、正文区、大纲、状态栏、只读查看器（`viewer/`：文本/代码只读页与图片只读页，Phase-28） |
| `preview/` | 共享支撑：阅读主题/排版门面/字体、图片解码与远程加载、公式/Mermaid 引擎适配、脚注索引、高亮与 lightbox（旧渲染外壳已删） |
| `md_base/` | Phase-12 统一 Markdown 基座门面：`LayoutCache` 端口适配、`PaintBackend`（`CpuiPaint`）绘制与媒体元素（`paint_ops`/`paint_media`）、类型重导出 |
| `richtext/` | 所见即所得编辑页最小编辑覆盖层（显示复用基座 `typeset`/`scene`/`md_base::paint_ops`/`paint_media`，与预览一比一；第一轮基础文本类 + 公式/Mermaid 源码框可编辑，属性块只读后期重设计） |
| `editor/` | 选区命令、查找替换 |
| `translate/` | 翻译会话、视图、导出 |
| `settings/` | 设置页、探测、配置写回 |
| `files/` | 文件动作、fs 辅助、保存 |
| `gallery/` | 宫格、卡片、转场 |

入口层:`lib.rs` / `app.rs` / `boot.rs` / `i18n.rs` / `single_instance.rs`。
状态平铺在 `app::App` 上,每帧 immediate-mode 重声明;后台工作 = `std::thread` + `mpsc` +
`ui.waker()`,禁 tokio。协作纪律(借用 / 体量 / 视觉)见 [AGENTS.md](AGENTS.md)。

## 依赖边界

- cpui / plinth(path 依赖)只允许出现在本 crate;逻辑层五 crate 零 UI 依赖(红线 1)。
- 网络(ureq)只在 `aimio-translate` / `aimio-update`;本 crate 不发请求。
- 离屏自测工具箱见 `tests/common` 与 standards/07 §6(行为 / UI 改动的自测义务)。
